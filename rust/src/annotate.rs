use crate::amount::{Amount, AmountError, PARSE_NO_MIGRATE, PRINT_PRESERVE_TOTAL_COST};
use crate::commodity::Commodity;
use crate::cursor::Cursor;
use crate::datetime::{parse_date, Date};
use crate::pool;
use std::cell::Cell;

pub const PRICE_CALCULATED: u8 = 0x01;
pub const PRICE_FIXATED: u8 = 0x02;
pub const PRICE_NOT_PER_UNIT: u8 = 0x04;
pub const DATE_CALCULATED: u8 = 0x08;
pub const TAG_CALCULATED: u8 = 0x10;
pub const VALUE_EXPR_CALCULATED: u8 = 0x20;
/// Only fixation distinguishes otherwise equal lots (`{=$5}` vs `{$5}`).
pub const SEMANTIC_FLAGS: u8 = PRICE_FIXATED;

#[derive(Clone, Default, Debug)]
pub struct Annotation {
    pub price: Option<Amount>,
    pub date: Option<Date>,
    pub tag: Option<String>,
    pub value_expr: Option<String>,
    flags: Cell<u8>,
}

impl PartialEq for Annotation {
    fn eq(&self, o: &Annotation) -> bool {
        self.price == o.price
            && self.date == o.date
            && self.tag == o.tag
            && self.value_expr == o.value_expr
            && self.flags() & SEMANTIC_FLAGS == o.flags() & SEMANTIC_FLAGS
    }
}

impl Annotation {
    pub fn new(price: Option<Amount>, date: Option<Date>, tag: Option<String>) -> Annotation {
        Annotation { price, date, tag, value_expr: None, flags: Cell::new(0) }
    }

    pub fn is_empty(&self) -> bool {
        self.price.is_none() && self.date.is_none() && self.tag.is_none() && self.value_expr.is_none()
    }

    pub fn flags(&self) -> u8 {
        self.flags.get()
    }

    pub fn has_flags(&self, f: u8) -> bool {
        self.flags.get() & f == f
    }

    pub fn add_flags(&self, f: u8) {
        self.flags.set(self.flags.get() | f)
    }

    pub fn drop_flags(&self, f: u8) {
        self.flags.set(self.flags.get() & !f)
    }

    /// Reads any run of annotation fields; stops (without consuming) at anything else,
    /// including `(@` which begins a cost.
    pub fn parse(&mut self, cur: &mut Cursor) -> Result<(), AmountError> {
        loop {
            let pos = cur.pos;
            let mut buf: Vec<u8> = Vec::new();
            let c = cur.peek_next_nonws();
            if c == Some(b'{') {
                if self.price.is_some() {
                    return Err(AmountError::new("Commodity specifies more than one price"));
                }
                cur.get();
                if cur.peek() == Some(b'{') {
                    cur.get();
                    self.add_flags(PRICE_NOT_PER_UNIT);
                }
                if cur.peek_next_nonws() == Some(b'=') {
                    cur.get();
                    self.add_flags(PRICE_FIXATED);
                }
                let last = cur.read_into(&mut buf, |c| c != b'}');
                if last == Some(b'}') {
                    cur.get();
                    if self.has_flags(PRICE_NOT_PER_UNIT) {
                        if cur.peek() != Some(b'}') {
                            return Err(AmountError::new("Commodity lot price lacks double closing brace"));
                        }
                        cur.get();
                    }
                } else {
                    return Err(AmountError::new("Commodity lot price lacks closing brace"));
                }
                let text = String::from_utf8_lossy(&buf).into_owned();
                self.price = Some(Amount::parse_str(&text, PARSE_NO_MIGRATE)?);
            } else if c == Some(b'[') {
                if self.date.is_some() {
                    return Err(AmountError::new("Commodity specifies more than one date"));
                }
                cur.get();
                let last = cur.read_into(&mut buf, |c| c != b']');
                if last == Some(b']') {
                    cur.get();
                } else {
                    return Err(AmountError::new("Commodity date lacks closing bracket"));
                }
                let text = String::from_utf8_lossy(&buf).into_owned();
                self.date = Some(parse_date(&text).map_err(AmountError::from_string)?);
            } else if c == Some(b'(') {
                cur.get();
                let c2 = cur.peek();
                if c2 == Some(b'@') {
                    cur.pos = pos;
                    break;
                } else if c2 == Some(b'(') {
                    cur.get();
                    if self.value_expr.is_some() {
                        return Err(AmountError::new("Commodity specifies more than one valuation expression"));
                    }
                    let mut depth = 0i32;
                    let mut last = cur.peek();
                    while let Some(ch) = last {
                        if ch == b'\n' || (ch == b')' && depth == 0) {
                            break;
                        }
                        cur.get();
                        if ch == b'(' {
                            depth += 1;
                        } else if ch == b')' {
                            depth -= 1;
                        }
                        buf.push(ch);
                        last = cur.peek();
                    }
                    if last == Some(b')') {
                        cur.get();
                        if cur.peek() == Some(b')') {
                            cur.get();
                        } else {
                            return Err(AmountError::new("Commodity valuation expression lacks closing parentheses"));
                        }
                    } else {
                        return Err(AmountError::new("Commodity valuation expression lacks closing parentheses"));
                    }
                    self.value_expr = Some(String::from_utf8_lossy(&buf).into_owned());
                } else {
                    if self.tag.is_some() {
                        return Err(AmountError::new("Commodity specifies more than one tag"));
                    }
                    let last = cur.read_into(&mut buf, |c| c != b')');
                    if last == Some(b')') {
                        cur.get();
                    } else {
                        return Err(AmountError::new("Commodity tag lacks closing parenthesis"));
                    }
                    self.tag = Some(String::from_utf8_lossy(&buf).into_owned());
                }
            } else {
                cur.pos = pos;
                break;
            }
        }
        Ok(())
    }

    /// Text such as ` {$10} [2024/01/01] (tag)`. `qty` and `print_flags` matter only for
    /// reconstructing a `{{total}}` price under `PRINT_PRESERVE_TOTAL_COST`.
    pub fn print(&self, keep_base: bool, no_computed: bool, qty: Option<&Amount>, print_flags: u8) -> String {
        let mut out = String::new();
        if let Some(price) = &self.price {
            if !no_computed || !self.has_flags(PRICE_CALCULATED) {
                let eq = if self.has_flags(PRICE_FIXATED) { "=" } else { "" };
                match qty {
                    Some(q) if self.has_flags(PRICE_NOT_PER_UNIT) && print_flags & PRINT_PRESERVE_TOTAL_COST != 0 => {
                        let mut total = price.clone();
                        total.multiply(&q.abs(), false);
                        let shown = if keep_base { total } else { total.unreduced() };
                        out.push_str(&format!(" {{{{{}{}}}}}", eq, shown));
                    }
                    _ => {
                        let shown = if keep_base { price.clone() } else { price.unreduced() };
                        out.push_str(&format!(" {{{}{}}}", eq, shown));
                    }
                }
            }
        }
        if let Some(d) = self.date {
            if !no_computed || !self.has_flags(DATE_CALCULATED) {
                out.push_str(&format!(" [{}]", d.written()));
            }
        }
        if let Some(t) = &self.tag {
            if !no_computed || !self.has_flags(TAG_CALCULATED) {
                out.push_str(&format!(" ({})", t));
            }
        }
        if let Some(e) = &self.value_expr {
            if !self.has_flags(VALUE_EXPR_CALCULATED) {
                out.push_str(&format!(" (({}))", e));
            }
        }
        out
    }
}

/// Which annotation fields survive `strip_annotations` (`--lots`, `--lot-prices`, ...).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct KeepDetails {
    pub keep_price: bool,
    pub keep_date: bool,
    pub keep_tag: bool,
    pub only_actuals: bool,
}

impl KeepDetails {
    pub fn new(keep_price: bool, keep_date: bool, keep_tag: bool, only_actuals: bool) -> KeepDetails {
        KeepDetails { keep_price, keep_date, keep_tag, only_actuals }
    }

    pub fn keep_all(&self) -> bool {
        self.keep_price && self.keep_date && self.keep_tag && !self.only_actuals
    }

    pub fn keep_all_for(&self, comm: &Commodity) -> bool {
        !comm.has_annotation() || self.keep_all()
    }

    pub fn keep_any(&self) -> bool {
        self.keep_price || self.keep_date || self.keep_tag
    }

    pub fn keep_any_for(&self, comm: &Commodity) -> bool {
        comm.has_annotation() && self.keep_any()
    }
}

impl Commodity {
    pub fn strip_annotations(&self, keep: &KeepDetails) -> Commodity {
        let Some(d) = self.annotation() else {
            return self.clone();
        };
        let keep_price = keep.keep_price && (!keep.only_actuals || !d.has_flags(PRICE_CALCULATED));
        let keep_date = keep.keep_date && (!keep.only_actuals || !d.has_flags(DATE_CALCULATED));
        let keep_tag = keep.keep_tag && (!keep.only_actuals || !d.has_flags(TAG_CALCULATED));
        if (keep_price && d.price.is_some()) || (keep_date && d.date.is_some()) || (keep_tag && d.tag.is_some()) {
            let ann = Annotation::new(
                if keep_price { d.price.clone() } else { None },
                if keep_date { d.date } else { None },
                if keep_tag { d.tag.clone() } else { None },
            );
            let new_comm = pool::find_or_create_annotated(&self.referent(), &ann);
            if let Some(nd) = new_comm.annotation() {
                if keep_price {
                    nd.add_flags(d.flags() & (PRICE_CALCULATED | PRICE_FIXATED));
                }
                if keep_date {
                    nd.add_flags(d.flags() & DATE_CALCULATED);
                }
                if keep_tag {
                    nd.add_flags(d.flags() & TAG_CALCULATED);
                }
            }
            return new_comm;
        }
        self.referent()
    }
}
