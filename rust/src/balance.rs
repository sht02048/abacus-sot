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
#[derive(Clone, Default, Debug)]
pub struct Balance {
    amounts: BTreeMap<u32, Amount>,
    /// `--lots-fifo`/`--lots-lifo` display order of a commodity's lots.
    pub lot_order: LotOrder,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum LotOrder {
    #[default]
    ByCommodity,
    Fifo,
    Lifo,
}

impl PartialEq for Balance {
    fn eq(&self, o: &Balance) -> bool {
        self.amounts == o.amounts
    }
}

/// `sorted_amounts` under `--lots-fifo`/`--lots-lifo`: by base symbol, plain before
/// annotated, then lot date ascending (FIFO) or descending (LIFO), dateless lots first
/// for FIFO and last for LIFO.
fn compare_by_lot_date(left: &Amount, right: &Amount, ascending: bool) -> Ordering {
    let (lc, rc) = (left.commodity_or_null(), right.commodity_or_null());
    let by_symbol = lc.base_symbol().as_bytes().cmp(rc.base_symbol().as_bytes());
    if by_symbol != Ordering::Equal {
        return by_symbol;
    }
    let (la, ra) = (lc.annotation(), rc.annotation());
    let (la, ra) = match (la, ra) {
        (None, Some(_)) => return Ordering::Less,
        (Some(_), None) => return Ordering::Greater,
        (None, None) => return Ordering::Equal,
        (Some(l), Some(r)) => (l, r),
    };
    let first = if ascending { Ordering::Less } else { Ordering::Greater };
    match (la.date, ra.date) {
        (None, Some(_)) => return first,
        (Some(_), None) => return first.reverse(),
        (Some(l), Some(r)) if l != r => return if ascending { l.cmp(&r) } else { r.cmp(&l) },
        _ => {}
    }
    compare_by_commodity(left, right)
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

    /// Adds a zero entry for the commodity of `a` unless one is already present.
    pub fn insert_zero_for(&mut self, a: &Amount) {
        self.amounts.entry(key(a)).or_insert_with(|| Amount::from_i64(0).with_commodity(a.commodity().cloned()));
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

    pub fn to_amount(&self) -> Result<Amount, AmountError> {
        match self.amounts.len() {
            0 => Err(AmountError::new("Cannot convert an empty balance to an amount")),
            1 => Ok(self.amounts.values().next().unwrap().clone()),
            _ => Err(AmountError::new("Cannot convert a balance with multiple commodities to an amount")),
        }
    }

    /// Equality against one amount: a zero amount equals the empty balance.
    pub fn equals_amount(&self, a: &Amount) -> bool {
        if a.is_realzero() {
            self.amounts.is_empty()
        } else {
            self.amounts.len() == 1 && self.amounts.values().next() == Some(a)
        }
    }

    /// One amount per line in display order, the first padded to `first_width` and the
    /// rest to `latter_width`; an all-zero balance prints a padded `0`.
    pub fn print_columns(&self, first_width: i32, latter_width: i32, flags: u8) -> String {
        use crate::amount::{PRINT_COLORIZE, PRINT_FIT_TO_WIDEST, PRINT_RIGHT_JUSTIFY, PRINT_SHOW_ZEROS};
        let right = flags & PRINT_RIGHT_JUSTIFY != 0;
        let mut fw = first_width;
        let mut lw = if latter_width < 0 { first_width } else { latter_width };
        let shown: Vec<&Amount> = self
            .sorted_amounts()
            .into_iter()
            .filter(|a| !a.is_zero() || flags & PRINT_SHOW_ZEROS != 0)
            .collect();
        if first_width > 0 && right && flags & PRINT_FIT_TO_WIDEST != 0 {
            let widest = shown.iter().map(|a| crate::unistring::width(&a.print(flags)) as i32).max().unwrap_or(0);
            let extra = (widest - first_width).max(0);
            fw += extra;
            lw += extra;
        }
        let mut out = String::new();
        for (i, a) in shown.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            let w = if i == 0 { fw } else { lw };
            out.push_str(&crate::unistring::justify(
                &a.print(flags),
                w,
                right,
                flags & PRINT_COLORIZE != 0 && a.sign() < 0,
            ));
        }
        if shown.is_empty() {
            let pad = (fw - 1).max(0) as usize;
            if right {
                out.push_str(&" ".repeat(pad));
                out.push('0');
            } else {
                out.push('0');
                out.push_str(&" ".repeat(pad));
            }
        }
        out
    }

    /// Amounts in commodity creation order; use `sorted_amounts` for display order.
    pub fn amounts(&self) -> impl Iterator<Item = &Amount> {
        self.amounts.values()
    }

    pub fn sorted_amounts(&self) -> Vec<&Amount> {
        let mut v: Vec<&Amount> = self.amounts.values().collect();
        match self.lot_order {
            LotOrder::ByCommodity => v.sort_by(|a, b| compare_by_commodity(a, b)),
            LotOrder::Fifo => v.sort_by(|a, b| compare_by_lot_date(a, b, true)),
            LotOrder::Lifo => v.sort_by(|a, b| compare_by_lot_date(a, b, false)),
        }
        v
    }

    /// `average_lot_prices` (`--average-lot-prices`): one lot per commodity symbol at the
    /// quantity-weighted average price and the earliest lot date.
    pub fn average_lot_prices(&self) -> Result<Balance, AmountError> {
        let mut bycomm: BTreeMap<String, (Amount, Option<Amount>, Option<crate::datetime::Date>)> = BTreeMap::new();
        for a in self.amounts.values() {
            let comm = a.commodity_or_null();
            let quant = a.strip_annotations(&KeepDetails::default());
            let entry = match bycomm.entry(comm.symbol().to_string()) {
                std::collections::btree_map::Entry::Vacant(v) => v.insert((quant.clone(), None, None)),
                std::collections::btree_map::Entry::Occupied(o) => {
                    let e = o.into_mut();
                    e.0.add(&quant)?;
                    e
                }
            };
            if let Some(ann) = comm.annotation() {
                if let Some(price) = &ann.price {
                    let part = price.times(&quant);
                    entry.1 = Some(match entry.1.take() {
                        Some(sum) => sum.plus(&part)?,
                        None => part,
                    });
                }
                if let Some(d) = ann.date {
                    if entry.2.is_none_or(|e| d < e) {
                        entry.2 = Some(d);
                    }
                }
            }
        }
        let mut result = Balance::new();
        for (_, (mut amt, price, date)) in bycomm {
            if amt.is_realzero() {
                continue;
            }
            let price = price.map(|p| p.divided_by(&amt)).transpose()?;
            let details = crate::annotate::Annotation::new(price, date, None);
            let base = amt.commodity_or_null();
            amt.set_commodity(Some(crate::pool::find_or_create_annotated(&base, &details)));
            result.add_amount(&amt)?;
        }
        Ok(result)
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
        let mut t = Balance { lot_order: self.lot_order, ..Balance::new() };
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
        Balance { amounts: self.amounts.iter().map(|(k, a)| (*k, f(a))).collect(), lot_order: self.lot_order }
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

impl std::fmt::Display for Balance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.print_columns(-1, -1, 0))
    }
}
