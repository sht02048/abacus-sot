use crate::amount::{Amount, AmountError};
use crate::annotate::{KeepDetails, SEMANTIC_FLAGS};
use crate::commodity::Commodity;
use crate::datetime::DateTime;
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Display order of amounts: base symbol, then unannotated before annotated, then lot
/// price (commodity, value), date, tag, valuation expression and fixation.
pub fn compare_by_commodity(left: &Amount, right: &Amount) -> Ordering {
    let lc = left.commodity_or_null();
    let rc = right.commodity_or_null();
    let cmp = lc.base_symbol().cmp(rc.base_symbol());
    if cmp != Ordering::Equal {
        return cmp;
    }
    let (la, ra) = match (lc.annotation(), rc.annotation()) {
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        (None, None) => return Ordering::Equal,
        (Some(a), Some(b)) => (a, b),
    };
    match (&la.price, &ra.price) {
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        (Some(lp), Some(rp)) => {
            if lp.commodity() != rp.commodity() {
                let c = compare_by_commodity(&lp.number(), &rp.number());
                if c != Ordering::Equal {
                    return c;
                }
                return compare_by_commodity(lp, rp);
            }
            match lp.quantity().cmp(rp.quantity()) {
                Ordering::Equal => {}
                o => return o,
            }
        }
        (None, None) => {}
    }
    match (la.date, ra.date) {
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        (Some(a), Some(b)) if a != b => return a.cmp(&b),
        _ => {}
    }
    match (&la.tag, &ra.tag) {
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        (Some(a), Some(b)) if a != b => return a.cmp(b),
        _ => {}
    }
    match (&la.value_expr, &ra.value_expr) {
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        // The original returns the boolean `left < right` here, so never "less".
        (Some(a), Some(b)) => return if a < b { Ordering::Greater } else { Ordering::Equal },
        _ => {}
    }
    (la.flags() & SEMANTIC_FLAGS).cmp(&(ra.flags() & SEMANTIC_FLAGS))
}

/// Sum of amounts in several commodities, one entry per (annotated) commodity.
/// Exactly-zero results are dropped on subtraction, never stored on addition.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Balance {
    amounts: BTreeMap<u32, Amount>,
}

fn key(a: &Amount) -> u32 {
    a.commodity().map(|c| c.id()).unwrap_or(0)
}

impl Balance {
    pub fn new() -> Balance {
        Balance::default()
    }

    pub fn from_amount(a: &Amount) -> Balance {
        let mut b = Balance::new();
        b.add_amount(a).expect("same commodity");
        b
    }

    pub fn add_amount(&mut self, a: &Amount) -> Result<(), AmountError> {
        if a.is_realzero() {
            return Ok(());
        }
        match self.amounts.get_mut(&key(a)) {
            Some(cur) => cur.add(a),
            None => {
                self.amounts.insert(key(a), a.clone());
                Ok(())
            }
        }
    }

    pub fn sub_amount(&mut self, a: &Amount) -> Result<(), AmountError> {
        if a.is_realzero() {
            return Ok(());
        }
        let k = key(a);
        match self.amounts.get_mut(&k) {
            Some(cur) => {
                cur.sub(a)?;
                if cur.is_realzero() {
                    self.amounts.remove(&k);
                }
                Ok(())
            }
            None => {
                self.amounts.insert(k, a.negated());
                Ok(())
            }
        }
    }

    pub fn add_balance(&mut self, b: &Balance) -> Result<(), AmountError> {
        for a in b.amounts.values() {
            self.add_amount(a)?;
        }
        Ok(())
    }

    pub fn sub_balance(&mut self, b: &Balance) -> Result<(), AmountError> {
        for a in b.amounts.values() {
            self.sub_amount(a)?;
        }
        Ok(())
    }

    /// Amounts in commodity creation order; use `sorted_amounts` for display order.
    pub fn amounts(&self) -> impl Iterator<Item = &Amount> {
        self.amounts.values()
    }

    pub fn sorted_amounts(&self) -> Vec<&Amount> {
        let mut v: Vec<&Amount> = self.amounts.values().collect();
        v.sort_by(|a, b| compare_by_commodity(a, b));
        v
    }

    pub fn len(&self) -> usize {
        self.amounts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.amounts.is_empty()
    }

    pub fn is_nonzero(&self) -> bool {
        self.amounts.values().any(|a| a.is_nonzero())
    }

    pub fn is_zero(&self) -> bool {
        !self.is_nonzero()
    }

    pub fn is_realzero(&self) -> bool {
        self.amounts.values().all(|a| a.is_realzero())
    }

    /// The single amount, or the amount for `comm`; several commodities are an error
    /// unless stripping lot annotations leaves one.
    pub fn commodity_amount(&self, comm: Option<&Commodity>) -> Result<Option<Amount>, AmountError> {
        match comm {
            None if self.amounts.len() == 1 => Ok(self.amounts.values().next().cloned()),
            None if self.amounts.len() > 1 => {
                let t = self.strip_annotations(&KeepDetails::default());
                if t.amounts.len() == 1 {
                    return t.commodity_amount(None);
                }
                let shown: Vec<String> = t.sorted_amounts().iter().map(|a| a.to_string()).collect();
                Err(AmountError::from_string(format!(
                    "Requested amount of a balance with multiple commodities: {}",
                    shown.join(" ")
                )))
            }
            None => Ok(None),
            Some(c) => Ok(self.amounts.get(&c.id()).cloned()),
        }
    }

    pub fn strip_annotations(&self, keep: &KeepDetails) -> Balance {
        if self.amounts.values().all(|a| keep.keep_all_for(&a.commodity_or_null())) {
            return self.clone();
        }
        let mut t = Balance::new();
        for a in self.amounts.values() {
            t.add_amount(&a.strip_annotations(keep)).expect("same commodity");
        }
        t
    }

    /// Market value of each component; `None` when nothing could be priced.
    pub fn value(&self, moment: Option<DateTime>, in_terms_of: Option<&Commodity>) -> Option<Balance> {
        let mut t = Balance::new();
        let mut resolved = false;
        for a in self.amounts.values() {
            match a.value(moment, in_terms_of) {
                Some(v) => {
                    t.add_amount(&v).ok()?;
                    resolved = true;
                }
                None => t.add_amount(a).ok()?,
            }
        }
        resolved.then_some(t)
    }

    pub fn negated(&self) -> Balance {
        self.map(|a| a.negated())
    }

    pub fn map(&self, f: impl Fn(&Amount) -> Amount) -> Balance {
        Balance { amounts: self.amounts.iter().map(|(k, a)| (*k, f(a))).collect() }
    }

    pub fn multiply(&mut self, by: &Amount) -> Result<(), AmountError> {
        if self.is_realzero() {
            return Ok(());
        }
        if by.is_realzero() {
            *self = Balance::from_amount(by);
            return Ok(());
        }
        if !by.has_commodity() {
            for a in self.amounts.values_mut() {
                a.mul(by);
            }
            return Ok(());
        }
        if self.amounts.len() == 1 {
            let a = self.amounts.values_mut().next().unwrap();
            if a.commodity() == by.commodity() {
                a.mul(by);
                return Ok(());
            }
            return Err(AmountError::new(
                "Cannot multiply a balance with annotated commodities by a commoditized amount",
            ));
        }
        Err(AmountError::new("Cannot multiply a multi-commodity balance by a commoditized amount"))
    }

    pub fn divide(&mut self, by: &Amount) -> Result<(), AmountError> {
        if self.is_realzero() {
            return Ok(());
        }
        if by.is_realzero() {
            return Err(AmountError::new("Divide by zero"));
        }
        if !by.has_commodity() {
            for a in self.amounts.values_mut() {
                a.div(by)?;
            }
            return Ok(());
        }
        if self.amounts.len() == 1 {
            let a = self.amounts.values_mut().next().unwrap();
            if a.commodity() == by.commodity() {
                return a.div(by);
            }
            return Err(AmountError::new(
                "Cannot divide a balance with annotated commodities by a commoditized amount",
            ));
        }
        Err(AmountError::new("Cannot divide a multi-commodity balance by a commoditized amount"))
    }
}
