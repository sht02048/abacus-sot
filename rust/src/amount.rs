use crate::annotate::{Annotation, KeepDetails, PRICE_FIXATED};
use crate::commodity::{self, Commodity};
use crate::datetime::DateTime;
use crate::history::PricePoint;
use crate::pool;
use crate::rational::Rational;
use std::cmp::Ordering;
use std::fmt;

/// Extra decimal places kept by division (and the cap applied after `*` and `/`).
pub const EXTEND_BY_DIGITS: u16 = 6;

pub const PARSE_DEFAULT: u16 = 0x0000;
pub const PARSE_PARTIAL: u16 = 0x0001;
pub const PARSE_SINGLE: u16 = 0x0002;
pub const PARSE_NO_MIGRATE: u16 = 0x0004;
pub const PARSE_NO_REDUCE: u16 = 0x0008;
pub const PARSE_NO_ASSIGN: u16 = 0x0010;
pub const PARSE_NO_ANNOT: u16 = 0x0020;
pub const PARSE_OP_CONTEXT: u16 = 0x0040;
pub const PARSE_SOFT_FAIL: u16 = 0x0080;
pub const PARSE_APPLY_STYLE_TO_BARE: u16 = 0x0100;

pub const PRINT_NO_FLAGS: u8 = 0x00;
pub const PRINT_RIGHT_JUSTIFY: u8 = 0x01;
pub const PRINT_COLORIZE: u8 = 0x02;
pub const PRINT_NO_COMPUTED_ANNOTATIONS: u8 = 0x04;
pub const PRINT_ELIDE_COMMODITY_QUOTES: u8 = 0x08;
pub const PRINT_PRESERVE_TOTAL_COST: u8 = 0x10;
pub const PRINT_SHOW_ZEROS: u8 = 0x20;
pub const PRINT_FIT_TO_WIDEST: u8 = 0x40;

/// Error raised by amount, commodity and price operations; `msg` is the exact text the
/// original prints after `Error: `.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmountError {
    pub msg: String,
}

impl AmountError {
    pub fn new(msg: &str) -> AmountError {
        AmountError { msg: msg.to_string() }
    }

    pub fn from_string(msg: String) -> AmountError {
        AmountError { msg }
    }
}

impl fmt::Display for AmountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl std::error::Error for AmountError {}

/// Exact quantity plus the decimal precision it was written or computed with.
/// `keep_precision` makes display use that precision instead of the commodity's.
#[derive(Clone)]
pub struct Amount {
    pub(crate) q: Rational,
    pub(crate) prec: u16,
    pub(crate) keep: bool,
    pub(crate) cost_prec: bool,
    pub(crate) comm: Option<Commodity>,
}

impl PartialEq for Amount {
    fn eq(&self, o: &Amount) -> bool {
        self.comm == o.comm && self.q == o.q
    }
}

impl fmt::Debug for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Amount({} = {:?} prec {}{})", self.print(0), self.q, self.prec, if self.keep { " keep" } else { "" })
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.print(PRINT_NO_FLAGS))
    }
}

fn comm_name(c: &Option<Commodity>) -> String {
    c.as_ref().map(|c| c.display_with_annotations()).unwrap_or_default()
}

impl Amount {
    pub fn from_i64(v: i64) -> Amount {
        Amount::from_rational(Rational::from_i64(v), 0)
    }

    pub fn zero() -> Amount {
        Amount::from_i64(0)
    }

    pub fn from_rational(q: Rational, prec: u16) -> Amount {
        Amount { q, prec, keep: false, cost_prec: false, comm: None }
    }

    /// Parses with `PARSE_NO_MIGRATE`, so the amount displays with its own precision.
    pub fn exact(s: &str) -> Result<Amount, AmountError> {
        Amount::parse_str(s, PARSE_NO_MIGRATE)
    }

    pub fn quantity(&self) -> &Rational {
        &self.q
    }

    pub fn set_quantity(&mut self, q: Rational) {
        self.q = q;
    }

    pub fn precision(&self) -> u16 {
        self.prec
    }

    pub fn set_precision(&mut self, p: u16) {
        self.prec = p;
    }

    pub fn keep_precision(&self) -> bool {
        self.keep
    }

    pub fn set_keep_precision(&mut self, keep: bool) {
        self.keep = keep;
    }

    pub fn has_cost_precision(&self) -> bool {
        self.cost_prec
    }

    pub fn commodity(&self) -> Option<&Commodity> {
        self.comm.as_ref()
    }

    /// The amount's commodity, or the pool's null commodity (which still carries the
    /// bare-number style set by a bare `D` directive).
    pub fn commodity_or_null(&self) -> Commodity {
        self.comm.clone().unwrap_or_else(pool::null_commodity)
    }

    pub fn has_commodity(&self) -> bool {
        self.comm.is_some()
    }

    pub fn set_commodity(&mut self, c: Option<Commodity>) {
        self.comm = c.filter(|c| !c.is_null());
    }

    pub fn with_commodity(&self, c: Option<Commodity>) -> Amount {
        let mut t = self.clone();
        t.set_commodity(c);
        t
    }

    pub fn clear_commodity(&mut self) {
        self.comm = None;
    }

    pub fn number(&self) -> Amount {
        let mut t = self.clone();
        t.comm = None;
        t
    }

    pub fn compare(&self, o: &Amount) -> Result<Ordering, AmountError> {
        if self.comm.is_some() && o.comm.is_some() && self.comm != o.comm {
            return Err(AmountError::from_string(format!(
                "Cannot compare amounts with different commodities: '{}' and '{}'",
                comm_name(&self.comm),
                comm_name(&o.comm)
            )));
        }
        Ok(self.q.cmp(&o.q))
    }

    pub fn add(&mut self, o: &Amount) -> Result<(), AmountError> {
        if self.comm.is_some() && o.comm.is_some() && self.comm != o.comm {
            return Err(AmountError::from_string(format!(
                "Adding amounts with different commodities: '{}' != '{}'",
                comm_name(&self.comm),
                comm_name(&o.comm)
            )));
        }
        self.q = self.q.add(&o.q);
        if self.comm.is_some() == o.comm.is_some() && self.prec < o.prec {
            self.prec = o.prec;
        }
        self.cost_prec = false;
        Ok(())
    }

    pub fn sub(&mut self, o: &Amount) -> Result<(), AmountError> {
        if self.comm.is_some() && o.comm.is_some() && self.comm != o.comm {
            return Err(AmountError::from_string(format!(
                "Subtracting amounts with different commodities: '{}' != '{}'",
                comm_name(&self.comm),
                comm_name(&o.comm)
            )));
        }
        self.q = self.q.sub(&o.q);
        if self.comm.is_some() == o.comm.is_some() && self.prec < o.prec {
            self.prec = o.prec;
        }
        self.cost_prec = false;
        Ok(())
    }

    fn is_percent(&self) -> bool {
        self.comm.as_ref().is_some_and(|c| c.symbol() == "%")
    }

    fn clamp_to_commodity(&mut self) {
        if let Some(c) = &self.comm {
            if !self.keep {
                let cap = c.precision().saturating_add(EXTEND_BY_DIGITS);
                if self.prec > cap {
                    self.prec = cap;
                }
            }
        }
    }

    /// Precision adds up; a `%` multiplier divides by 100. With `ignore_commodity` the
    /// result never adopts the multiplier's commodity.
    pub fn multiply(&mut self, o: &Amount, ignore_commodity: bool) {
        self.q = self.q.mul(&o.q);
        self.prec = self.prec.saturating_add(o.prec);
        if o.is_percent() {
            self.q = self.q.div(&Rational::from_i64(100));
            self.prec = self.prec.saturating_add(2);
        }
        if self.comm.is_none() && !ignore_commodity {
            self.comm = o.comm.clone();
        }
        self.clamp_to_commodity();
    }

    pub fn mul(&mut self, o: &Amount) {
        self.multiply(o, false)
    }

    /// Divide-by-zero is judged on the exact value, not the displayed one.
    pub fn div(&mut self, o: &Amount) -> Result<(), AmountError> {
        if o.q.is_zero() {
            return Err(AmountError::new("Divide by zero"));
        }
        self.q = self.q.div(&o.q);
        if o.is_percent() {
            self.q = self.q.mul(&Rational::from_i64(100));
        } else if self.comm.is_none() {
            self.comm = o.comm.clone();
        }
        self.prec = self.prec.saturating_add(o.prec).saturating_add(EXTEND_BY_DIGITS);
        self.clamp_to_commodity();
        Ok(())
    }

    pub fn times(&self, o: &Amount) -> Amount {
        let mut t = self.clone();
        t.mul(o);
        t
    }

    pub fn divided_by(&self, o: &Amount) -> Result<Amount, AmountError> {
        let mut t = self.clone();
        t.div(o)?;
        Ok(t)
    }

    pub fn plus(&self, o: &Amount) -> Result<Amount, AmountError> {
        let mut t = self.clone();
        t.add(o)?;
        Ok(t)
    }

    pub fn minus(&self, o: &Amount) -> Result<Amount, AmountError> {
        let mut t = self.clone();
        t.sub(o)?;
        Ok(t)
    }

    pub fn negate(&mut self) {
        self.q = self.q.neg();
    }

    pub fn negated(&self) -> Amount {
        let mut t = self.clone();
        t.negate();
        t
    }

    pub fn abs(&self) -> Amount {
        if self.sign() < 0 {
            self.negated()
        } else {
            self.clone()
        }
    }

    pub fn invert(&mut self) {
        self.q = self.q.inv();
    }

    pub fn inverted(&self) -> Amount {
        let mut t = self.clone();
        t.invert();
        t
    }

    pub fn sign(&self) -> i32 {
        self.q.signum()
    }

    pub fn is_realzero(&self) -> bool {
        self.q.is_zero()
    }

    pub fn is_nonzero(&self) -> bool {
        !self.is_zero()
    }

    /// Zero as displayed at the commodity's precision (`$0.001` is zero for a 2-place `$`).
    pub fn is_zero(&self) -> bool {
        let Some(c) = &self.comm else {
            return self.is_realzero();
        };
        let mut check_prec = c.precision();
        if self.cost_prec && self.prec > check_prec {
            if check_prec == 0 || self.q.roundto(check_prec as i32).is_zero() {
                check_prec = self.prec;
            }
        }
        if self.keep || self.prec <= check_prec || self.is_realzero() {
            return self.is_realzero();
        }
        if self.q.numer().cmp_abs(self.q.denom()) == Ordering::Greater {
            return false;
        }
        self.q.to_fixed(check_prec).bytes().all(|b| b == b'0' || b == b'.' || b == b'-')
    }

    pub fn display_precision(&self) -> u16 {
        match &self.comm {
            Some(c) if !self.keep => c.precision(),
            Some(c) => self.prec.max(c.precision()),
            None => self.prec,
        }
    }

    /// Back to commodity display precision; the stored value is unchanged.
    pub fn in_place_round(&mut self) {
        self.keep = false;
    }

    pub fn rounded(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_round();
        t
    }

    pub fn in_place_unround(&mut self) {
        self.keep = true;
    }

    pub fn unrounded(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_unround();
        t
    }

    /// Decimal half away from zero; precision metadata is unchanged.
    pub fn in_place_roundto(&mut self, places: i32) {
        self.q = self.q.roundto(places);
    }

    pub fn roundto(&self, places: i32) -> Amount {
        let mut t = self.clone();
        t.in_place_roundto(places);
        t
    }

    /// `roundto` at the display precision, used for `<Adjustment>` postings.
    pub fn display_rounded(&self) -> Amount {
        self.roundto(self.display_precision() as i32)
    }

    /// Like `rounded()` but also rounds the stored value (half away) to the commodity
    /// precision, so later precision growth cannot reveal residue (`rounded(cost)` in `-B`).
    pub fn in_place_round_to_commodity_precision(&mut self) {
        if let Some(c) = &self.comm {
            let cp = c.precision();
            if cp > 0 && self.prec > cp {
                self.in_place_roundto(cp as i32);
                self.keep = false;
                return;
            }
            if cp == 0 && self.keep && self.prec > 0 {
                return;
            }
        }
        self.keep = false;
    }

    pub fn rounded_to_commodity_precision(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_round_to_commodity_precision();
        t
    }

    /// Toward zero at the display precision.
    pub fn in_place_truncate(&mut self) {
        self.q = self.q.truncate(self.display_precision() as i32);
    }

    pub fn truncated(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_truncate();
        t
    }

    pub fn in_place_floor(&mut self) {
        self.q = self.q.floor();
    }

    pub fn floored(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_floor();
        t
    }

    pub fn in_place_ceiling(&mut self) {
        self.q = self.q.ceil();
    }

    pub fn ceilinged(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_ceiling();
        t
    }

    pub fn set_cost_precision(&mut self, prec: u16) {
        self.in_place_roundto(prec as i32);
        self.prec = prec;
        self.cost_prec = true;
    }

    /// Converts to the smallest unit of a `C` conversion chain (`1h` → `3600s`), dividing
    /// a lot price by the same factor.
    pub fn in_place_reduce(&mut self) {
        let original = self.comm.clone();
        let mut scale = Amount::from_i64(1);
        let mut scaled = false;
        let mut depth = 0;
        while let Some(smaller) = self.comm.as_ref().and_then(|c| c.smaller()) {
            depth += 1;
            if depth > 100 {
                break;
            }
            let step = smaller.number();
            self.mul(&step);
            scale.mul(&step);
            scaled = true;
            self.comm = smaller.comm.clone();
        }
        if let (Some(orig), Some(cur)) = (&original, &self.comm) {
            if orig != cur {
                if let Some(d) = orig.annotation() {
                    let mut details = d.clone();
                    if scaled {
                        if let Some(p) = &mut details.price {
                            let _ = p.div(&scale);
                        }
                    }
                    self.comm = Some(pool::find_or_create_annotated(cur, &details));
                }
            }
        }
    }

    pub fn reduced(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_reduce();
        t
    }

    /// The largest unit of the chain in which the magnitude stays at least 1.
    pub fn in_place_unreduce(&mut self) {
        let mut tmp = self.clone();
        let mut comm = self.comm.clone();
        let mut shifted = false;
        let mut scale = Amount::from_i64(1);
        let mut depth = 0;
        while let Some(larger) = comm.as_ref().and_then(|c| c.larger()) {
            depth += 1;
            if depth > 100 {
                break;
            }
            let step = larger.number();
            let Ok(next) = tmp.divided_by(&step) else { break };
            if next.abs().q < Rational::from_i64(1) {
                break;
            }
            tmp = next;
            scale.mul(&step);
            comm = larger.comm.clone();
            shifted = true;
        }
        if shifted {
            let ann = self.comm.as_ref().and_then(|c| c.annotation().cloned());
            *self = tmp;
            match (ann, &comm) {
                (Some(mut details), Some(target)) => {
                    if let Some(p) = &mut details.price {
                        p.mul(&scale);
                    }
                    self.comm = Some(pool::find_or_create_annotated(target, &details));
                }
                _ => self.comm = comm,
            }
        }
    }

    pub fn unreduced(&self) -> Amount {
        let mut t = self.clone();
        t.in_place_unreduce();
        t
    }

    pub fn has_annotation(&self) -> bool {
        self.comm.as_ref().is_some_and(|c| c.has_annotation())
    }

    pub fn annotation(&self) -> Option<&Annotation> {
        self.comm.as_ref().and_then(|c| c.annotation())
    }

    pub fn annotate(&mut self, details: &Annotation) {
        if let Some(c) = &self.comm {
            self.comm = Some(pool::find_or_create_annotated(&c.referent(), details));
        }
    }

    pub fn annotated(&self, details: &Annotation) -> Amount {
        let mut t = self.clone();
        t.annotate(details);
        t
    }

    pub fn strip_annotations(&self, keep: &KeepDetails) -> Amount {
        match &self.comm {
            Some(c) if !keep.keep_all_for(c) => self.with_commodity(Some(c.strip_annotations(keep))),
            _ => self.clone(),
        }
    }

    pub fn price(&self) -> Option<Amount> {
        let p = self.annotation()?.price.as_ref()?;
        Some(p.times(self))
    }

    /// Market value at `moment` (default: `--now`). Without `in_terms_of`, commodities
    /// marked PRIMARY (price targets) or NOMARKET are left unvalued.
    pub fn value(&self, moment: Option<DateTime>, in_terms_of: Option<&Commodity>) -> Option<Amount> {
        let comm = self.comm.as_ref()?;
        let eligible = in_terms_of.is_some()
            || (!comm.has_flags(commodity::PRIMARY)
                && !(comm.has_flags(commodity::NOMARKET) && !comm.has_flags(commodity::BUILTIN)));
        if !eligible {
            return None;
        }
        let mut point: Option<PricePoint> = None;
        let mut target: Option<Commodity> = in_terms_of.cloned();
        if let Some(ann) = comm.annotation() {
            if let Some(p) = &ann.price {
                if ann.has_flags(PRICE_FIXATED) {
                    point = Some(PricePoint { when: moment.unwrap_or_else(crate::datetime::current_time), price: p.clone() });
                } else if target.is_none() {
                    target = Some(p.commodity_or_null());
                }
            }
        }
        if let Some(t) = &target {
            if comm.referent() == t.referent() {
                return Some(self.with_commodity(Some(t.referent())));
            }
        }
        if point.is_none() {
            point = comm.find_price(target.as_ref(), moment, None);
            if point.is_none() && comm.larger().is_some() {
                let mut scaled = self.clone();
                let mut depth = 0;
                while point.is_none() {
                    let Some(larger) = scaled.comm.as_ref().and_then(|c| c.larger()) else { break };
                    depth += 1;
                    if depth > 100 {
                        break;
                    }
                    let _ = scaled.div(&larger.number());
                    scaled.comm = larger.comm.clone();
                    let sc = scaled.commodity_or_null();
                    if let Some(t) = &target {
                        if sc.referent() == t.referent() {
                            return Some(scaled);
                        }
                    }
                    point = sc.find_price(target.as_ref(), moment, None);
                }
                if let Some(p) = point {
                    let mut price = p.price;
                    price.multiply(&scaled, true);
                    price.in_place_round();
                    return Some(price);
                }
            }
        }
        point.map(|p| {
            let mut price = p.price;
            price.multiply(self, true);
            price.in_place_round();
            price
        })
    }

    pub fn to_fullstring(&self) -> String {
        self.unrounded().print(PRINT_NO_FLAGS)
    }

    pub fn quantity_string(&self) -> String {
        self.number().print(PRINT_NO_FLAGS)
    }

    /// Nearest integer (ties to even), as the original's `to_long`.
    pub fn to_long(&self) -> i64 {
        let s = self.q.to_fixed(0);
        s.parse::<i64>().unwrap_or(if self.sign() < 0 { i64::MIN } else { i64::MAX })
    }
}
