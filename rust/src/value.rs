use std::cmp::Ordering;
use std::rc::Rc;

use crate::amount::{Amount, PRINT_COLORIZE, PRINT_RIGHT_JUSTIFY};
use crate::balance::Balance;
use crate::datetime::{Date, DateTime};
use crate::error::{add_error_context, Error, Result};
use crate::expr::op::Op;
use crate::journal::ObjRef;
use crate::mask::Mask;

/// Dynamically typed expression value (the original `value_t`).
#[derive(Clone, Debug, Default)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    DateTime(DateTime),
    Date(Date),
    Integer(i64),
    Amount(Amount),
    Balance(Balance),
    String(String),
    Mask(Mask),
    Sequence(Vec<Value>),
    Scope(Option<ObjRef>),
    Expr(Rc<Op>),
}

fn amt_err(e: crate::amount::AmountError) -> Error {
    Error::new(e.msg)
}

impl Value {
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// Zero as displayed (commodity precision), the test transaction balancing uses.
    pub fn is_zero(&self) -> bool {
        match self {
            Value::Null => true,
            Value::Bool(b) => !b,
            Value::Integer(i) => *i == 0,
            Value::Amount(a) => a.is_zero(),
            Value::Balance(b) => b.is_zero(),
            Value::String(s) => s.is_empty(),
            Value::Sequence(s) => s.is_empty(),
            _ => false,
        }
    }

    pub fn is_realzero(&self) -> bool {
        match self {
            Value::Integer(i) => *i == 0,
            Value::Amount(a) => a.is_realzero(),
            Value::Balance(b) => b.is_realzero(),
            other => other.is_zero(),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Value::Null => "an uninitialized value",
            Value::Bool(_) => "a boolean",
            Value::DateTime(_) => "a date/time",
            Value::Date(_) => "a date",
            Value::Integer(_) => "an integer",
            Value::Amount(_) => "an amount",
            Value::Balance(_) => "a balance",
            Value::String(_) => "a string",
            Value::Mask(_) => "a regexp",
            Value::Sequence(_) => "a sequence",
            Value::Scope(_) => "a scope",
            Value::Expr(_) => "an expr",
        }
    }

    pub fn to_boolean(&self) -> Result<bool> {
        Ok(match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::DateTime(_) | Value::Date(_) => true,
            Value::Integer(i) => *i != 0,
            Value::Amount(a) => a.is_nonzero(),
            Value::Balance(b) => b.is_nonzero(),
            Value::String(s) => !s.is_empty(),
            Value::Mask(_) => {
                return Err(Error::new(format!(
                    "Cannot determine truth of {} (did you mean 'account =~ {}'?)",
                    self.label(),
                    self.dump(false)
                )))
            }
            Value::Sequence(s) => {
                for v in s {
                    if v.to_boolean()? {
                        return Ok(true);
                    }
                }
                false
            }
            Value::Scope(s) => s.is_some(),
            Value::Expr(_) => true,
        })
    }

    pub fn to_amount(&self) -> Result<Amount> {
        match self {
            Value::Integer(i) => Ok(Amount::from_i64(*i)),
            Value::Amount(a) => Ok(a.clone()),
            Value::Balance(b) => b.to_amount().map_err(|e| {
                add_error_context(&format!("While converting {} to an amount:", self.print(-1, -1, 0)));
                amt_err(e)
            }),
            Value::Null => Ok(Amount::zero()),
            Value::Bool(b) => Ok(Amount::from_i64(*b as i64)),
            Value::String(s) => Amount::parse_str(s, 0).map_err(amt_err),
            _ => Err(Error::new(format!("Cannot convert {} to an amount", self.label()))),
        }
    }

    pub fn to_long(&self) -> Result<i64> {
        match self {
            Value::Integer(i) => Ok(*i),
            Value::Bool(b) => Ok(*b as i64),
            Value::String(s) => {
                if s.bytes().all(|c| c == b'-' || c.is_ascii_digit()) {
                    crate::session::lexical_cast_long(s)
                } else {
                    add_error_context(&format!("While converting {}:", self.print(-1, -1, 0)));
                    Err(Error::new(format!("Cannot convert {} to an integer", self.label())))
                }
            }
            _ => Ok(self.to_amount()?.to_long()),
        }
    }

    pub fn to_balance(&self) -> Result<Balance> {
        match self {
            Value::Null => Ok(Balance::new()),
            Value::Balance(b) => Ok(b.clone()),
            other => Ok(Balance::from_amount(&other.to_amount()?)),
        }
    }

    /// The string form used by `to_string()` casts and `%` formatting.
    pub fn to_string(&self) -> String {
        match self {
            Value::Null => String::new(),
            Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
            Value::DateTime(d) => {
                if crate::datetime::datetime_format().is_some() {
                    crate::datetime::printed_datetime(*d)
                } else {
                    d.written()
                }
            }
            Value::Date(d) => {
                if crate::datetime::date_format().is_some() {
                    crate::datetime::printed_date(*d)
                } else {
                    d.written()
                }
            }
            Value::Integer(i) => i.to_string(),
            Value::Amount(a) => a.to_string(),
            Value::Balance(b) => b.to_string(),
            Value::String(s) => s.clone(),
            Value::Mask(m) => m.str().to_string(),
            Value::Sequence(_) => self.print(-1, -1, 0),
            Value::Scope(_) | Value::Expr(_) => String::new(),
        }
    }

    /// The `dump` form used when printing expression trees.
    pub fn dump(&self, relaxed: bool) -> String {
        match self {
            Value::Null => "null".to_string(),
            Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
            Value::DateTime(d) => format!("[{}]", d.written()),
            Value::Date(d) => format!("[{}]", d.written()),
            Value::Integer(i) => i.to_string(),
            Value::Amount(a) => {
                if relaxed {
                    a.to_string()
                } else {
                    format!("{{{}}}", a)
                }
            }
            Value::Balance(b) => b.print_columns(12, 12, 0),
            Value::String(s) => {
                let mut out = String::from("\"");
                for ch in s.chars() {
                    match ch {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        c => out.push(c),
                    }
                }
                out.push('"');
                out
            }
            Value::Mask(m) => {
                let mut out = String::from("/");
                for ch in m.str().chars() {
                    match ch {
                        '/' => out.push_str("\\/"),
                        '\\' => out.push_str("\\\\"),
                        c => out.push(c),
                    }
                }
                out.push('/');
                out
            }
            Value::Sequence(s) => {
                let parts: Vec<String> = s.iter().map(|v| v.dump(relaxed)).collect();
                format!("({})", parts.join(", "))
            }
            Value::Scope(_) => "<SCOPE>".to_string(),
            Value::Expr(_) => "<EXPR>".to_string(),
        }
    }

    /// Column print used by error contexts and reports (`value_t::print`).
    pub fn print(&self, first_width: i32, latter_width: i32, flags: u8) -> String {
        let right = flags & PRINT_RIGHT_JUSTIFY != 0;
        let pad = |s: String| crate::unistring::justify(&s, first_width, right, false);
        match self {
            Value::Amount(a) => {
                if a.is_zero() {
                    pad("0".to_string())
                } else {
                    crate::unistring::justify(&a.print(flags), first_width, right, flags & PRINT_COLORIZE != 0 && a.sign() < 0)
                }
            }
            Value::Balance(b) => b.print_columns(first_width, latter_width, flags),
            Value::String(s) => crate::unistring::justify(s, first_width, right, false),
            Value::Bool(b) => pad(if *b { "1" } else { "0" }.to_string()),
            Value::Null => pad(String::new()),
            Value::Integer(i) if flags & PRINT_COLORIZE != 0 && *i < 0 => {
                crate::unistring::justify(&i.to_string(), first_width, right, true)
            }
            Value::Sequence(items) => {
                let parts: Vec<String> = items.iter().map(|v| v.print(first_width, latter_width, flags)).collect();
                pad(format!("({})", parts.join(", ")))
            }
            Value::Mask(m) => pad(format!("/{}/", m.str())),
            Value::Scope(_) => pad("<#SCOPE>".to_string()),
            Value::Expr(op) => pad(format!("<#EXPR {}>", op.to_text())),
            other => pad(other.to_string()),
        }
    }

    pub fn negated(&self) -> Result<Value> {
        Ok(match self {
            Value::Bool(b) => Value::Bool(!b),
            Value::Integer(i) => Value::Integer(-i),
            Value::Amount(a) => Value::Amount(a.negated()),
            Value::Balance(b) => Value::Balance(b.negated()),
            Value::Null => Value::Null,
            Value::Sequence(s) => Value::Sequence(s.iter().map(|v| v.negated()).collect::<Result<_>>()?),
            other => return Err(Error::new(format!("Cannot negate {}", other.label()))),
        })
    }

    pub fn not(&self) -> Result<Value> {
        Ok(Value::Bool(!self.to_boolean()?))
    }

    pub fn add(&self, o: &Value) -> Result<Value> {
        self.arith(o, '+')
    }

    pub fn sub(&self, o: &Value) -> Result<Value> {
        let r = self.arith(o, '-')?;
        let numeric = |v: &Value| matches!(v, Value::Integer(_) | Value::Amount(_) | Value::Balance(_));
        if numeric(self) && numeric(o) && !matches!((self, o), (Value::Integer(_), Value::Integer(_))) {
            return Ok(r.simplified());
        }
        Ok(r)
    }

    /// `value_t::in_place_simplify`: a real zero becomes the integer 0, a one-commodity
    /// balance its amount.
    pub fn simplified(self) -> Value {
        if self.is_null() {
            return self;
        }
        if self.is_realzero() {
            return Value::Integer(0);
        }
        match self {
            Value::Balance(b) if b.len() == 1 => Value::Amount(b.amounts().next().unwrap().clone()),
            other => other,
        }
    }

    fn arith(&self, o: &Value, op: char) -> Result<Value> {
        if o.is_null() {
            return Ok(self.clone());
        }
        let name = if op == '+' { "add" } else { "subtract" };
        let fail = || {
            add_error_context(&format!(
                "While {} {} {} {}:",
                if op == '+' { "adding" } else { "subtracting" },
                o.dump(false),
                if op == '+' { "to" } else { "from" },
                self.dump(false)
            ));
            Err(Error::new(format!("Cannot {} {} {} {}", name, o.label(), if op == '+' { "to" } else { "from" }, self.label())))
        };
        let signed = |a: &Amount| if op == '+' { a.clone() } else { a.negated() };
        match (self, o) {
            (Value::Null, _) => {
                if op == '+' {
                    Ok(o.clone())
                } else {
                    o.negated()
                }
            }
            (Value::String(s), _) if op == '+' => Ok(Value::String(format!("{}{}", s, o.to_string()))),
            (Value::DateTime(d), Value::Integer(_) | Value::Amount(_)) => {
                let n = o.to_long()?;
                Ok(Value::DateTime(DateTime::from_unix(d.unix() + if op == '+' { n } else { -n })))
            }
            (Value::Date(d), Value::Integer(_) | Value::Amount(_)) => {
                let n = o.to_long()? as i32;
                Ok(Value::Date(d.add_days(if op == '+' { n } else { -n })))
            }
            (Value::Date(a), Value::Date(b)) if op == '-' => Ok(Value::Integer((a.days_since_epoch() - b.days_since_epoch()) as i64)),
            (Value::DateTime(a), Value::DateTime(b)) if op == '-' => Ok(Value::Integer(a.unix() - b.unix())),
            (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(if op == '+' { a + b } else { a - b })),
            (Value::Integer(_) | Value::Amount(_), Value::Integer(_) | Value::Amount(_)) => {
                let l = self.to_amount()?;
                let r = o.to_amount()?;
                // The original subtracts an amount from an integer as plain amounts, so
                // the result keeps the integer's lack of commodity.
                if l.commodity() == r.commodity() || (op == '-' && matches!(self, Value::Integer(_))) {
                    let mut x = l;
                    if op == '+' {
                        x.add(&r).map_err(amt_err)?;
                    } else {
                        x.sub(&r).map_err(amt_err)?;
                    }
                    Ok(Value::Amount(x))
                } else {
                    let mut b = Balance::from_amount(&l);
                    b.add_amount(&signed(&r)).map_err(amt_err)?;
                    Ok(Value::Balance(b))
                }
            }
            (Value::Integer(_) | Value::Amount(_) | Value::Balance(_), Value::Balance(r)) => {
                let mut b = self.to_balance()?;
                if op == '+' {
                    b.add_balance(r).map_err(amt_err)?;
                } else {
                    b.sub_balance(r).map_err(amt_err)?;
                }
                Ok(Value::Balance(b))
            }
            (Value::Balance(l), Value::Integer(_) | Value::Amount(_)) => {
                let mut b = l.clone();
                let r = o.to_amount()?;
                if op == '+' {
                    b.add_amount(&r).map_err(amt_err)?;
                } else {
                    b.sub_amount(&r).map_err(amt_err)?;
                }
                Ok(Value::Balance(b))
            }
            (Value::Sequence(a), Value::Sequence(b)) => {
                if a.len() != b.len() {
                    return Err(Error::new("Cannot add sequences of different lengths"));
                }
                Ok(Value::Sequence(a.iter().zip(b).map(|(x, y)| x.arith(y, op)).collect::<Result<_>>()?))
            }
            (Value::Sequence(a), _) if op == '+' => {
                let mut s = a.clone();
                s.push(o.clone());
                Ok(Value::Sequence(s))
            }
            _ => fail(),
        }
    }

    pub fn mul(&self, o: &Value) -> Result<Value> {
        match (self, o) {
            (Value::Null, _) => Ok(Value::Null),
            (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(a * b)),
            (Value::Integer(_) | Value::Amount(_), Value::Integer(_) | Value::Amount(_)) => {
                let mut l = self.to_amount()?;
                l.mul(&o.to_amount()?);
                Ok(Value::Amount(l))
            }
            (Value::Balance(b), Value::Integer(_) | Value::Amount(_)) => {
                let mut b = b.clone();
                b.multiply(&o.to_amount()?).map_err(amt_err)?;
                Ok(Value::Balance(b))
            }
            (Value::String(s), n) => Ok(Value::String(s.repeat(n.to_long()?.max(0) as usize))),
            (Value::Sequence(items), n) => {
                let count = n.to_long()?.max(0) as usize;
                Ok(Value::Sequence(items.iter().cloned().cycle().take(items.len() * count).collect()))
            }
            _ => Err(Error::new(format!("Cannot multiply {} with {}", self.label(), o.label()))),
        }
    }

    pub fn div(&self, o: &Value) -> Result<Value> {
        match (self, o) {
            (Value::Null, _) => Ok(Value::Null),
            (Value::Integer(_) | Value::Amount(_), Value::Integer(_) | Value::Amount(_)) => {
                let mut l = self.to_amount()?;
                l.div(&o.to_amount()?).map_err(amt_err)?;
                Ok(Value::Amount(l))
            }
            (Value::Balance(b), Value::Integer(_) | Value::Amount(_)) => {
                let mut b = b.clone();
                b.divide(&o.to_amount()?).map_err(amt_err)?;
                Ok(Value::Balance(b))
            }
            _ => Err(Error::new(format!("Cannot divide {} by {}", self.label(), o.label()))),
        }
    }

    pub fn is_equal_to(&self, o: &Value) -> Result<bool> {
        let r = match (self, o) {
            (Value::Null, _) => Some(o.is_null()),
            (Value::Bool(a), Value::Bool(b)) => Some(a == b),
            (Value::DateTime(a), Value::DateTime(b)) => Some(a == b),
            (Value::Date(a), Value::Date(b)) => Some(a == b),
            (Value::Integer(a), Value::Integer(b)) => Some(a == b),
            (Value::Integer(_) | Value::Amount(_), Value::Integer(_) | Value::Amount(_)) => {
                Some(self.to_amount()? == o.to_amount()?)
            }
            (Value::Balance(b), Value::Integer(_) | Value::Amount(_)) => Some(b.equals_amount(&o.to_amount()?)),
            (Value::Integer(_) | Value::Amount(_), Value::Balance(b)) => Some(b.equals_amount(&self.to_amount()?)),
            (Value::Balance(a), Value::Balance(b)) => Some(a == b),
            (Value::String(a), Value::String(b)) => Some(a == b),
            (Value::Mask(a), Value::Mask(b)) => Some(a.str() == b.str()),
            (Value::Sequence(a), Value::Sequence(b)) => {
                if a.len() != b.len() {
                    Some(false)
                } else {
                    let mut eq = true;
                    for (x, y) in a.iter().zip(b) {
                        if !x.is_equal_to(y)? {
                            eq = false;
                            break;
                        }
                    }
                    Some(eq)
                }
            }
            _ => None,
        };
        match r {
            Some(b) => Ok(b),
            None => {
                add_error_context(&format!("While comparing equality of {} and {}:", self.dump(false), o.dump(false)));
                Err(Error::new(format!("Cannot compare {} to {}", self.label(), o.label())))
            }
        }
    }

    fn amount_cmp(a: &Amount, b: &Amount) -> Result<Ordering> {
        if a.commodity() == b.commodity() || !a.has_commodity() || !b.has_commodity() {
            a.compare(b).map_err(amt_err)
        } else {
            Ok(crate::balance::compare_by_commodity(a, b))
        }
    }

    pub fn is_less_than(&self, o: &Value) -> Result<bool> {
        if o.is_null() {
            return Ok(false);
        }
        let r = match (self, o) {
            (Value::Null, _) => Some(true),
            (Value::Bool(a), Value::Bool(b)) => Some(!a && *b),
            (Value::DateTime(a), Value::DateTime(b)) => Some(a < b),
            (Value::Date(a), Value::Date(b)) => Some(a < b),
            (Value::Integer(a), Value::Integer(b)) => Some(a < b),
            (Value::Integer(_) | Value::Amount(_), Value::Integer(_) | Value::Amount(_)) => {
                Some(Self::amount_cmp(&self.to_amount()?, &o.to_amount()?)? == Ordering::Less)
            }
            (Value::Integer(_) | Value::Amount(_), Value::Balance(_)) => {
                Some(Self::amount_cmp(&self.to_amount()?, &o.to_amount()?)? == Ordering::Less)
            }
            (Value::Balance(b), Value::Integer(_) | Value::Amount(_)) => {
                let mut none = true;
                let mut res = true;
                for a in b.amounts() {
                    none = false;
                    if !Value::Amount(a.clone()).is_less_than(o)? {
                        res = false;
                        break;
                    }
                }
                Some(res && !none)
            }
            (Value::Balance(_), Value::Balance(_)) => {
                Some(Self::amount_cmp(&self.to_amount()?, &o.to_amount()?)? == Ordering::Less)
            }
            (Value::Sequence(items), Value::Integer(_) | Value::Amount(_)) => {
                let mut res = !items.is_empty();
                for x in items {
                    if !x.is_less_than(o)? {
                        res = false;
                        break;
                    }
                }
                Some(res)
            }
            (Value::String(a), Value::String(b)) => Some(a < b),
            (Value::Sequence(a), Value::Sequence(b)) => {
                let mut res = None;
                for (x, y) in a.iter().zip(b) {
                    if x.is_less_than(y)? {
                        res = Some(true);
                        break;
                    }
                    if y.is_less_than(x)? {
                        res = Some(false);
                        break;
                    }
                }
                Some(res.unwrap_or(a.len() < b.len()))
            }
            _ => None,
        };
        match r {
            Some(b) => Ok(b),
            None => {
                add_error_context(&format!("While comparing if {} is less than {}:", self.dump(false), o.dump(false)));
                Err(Error::new(format!("Cannot compare {} to {}", self.label(), o.label())))
            }
        }
    }

    pub fn is_greater_than(&self, o: &Value) -> Result<bool> {
        if self.is_null() {
            return Ok(false);
        }
        if o.is_null() {
            return Ok(true);
        }
        match (self, o) {
            (Value::Balance(b), Value::Integer(_) | Value::Amount(_)) => {
                let mut none = true;
                for a in b.amounts() {
                    none = false;
                    if !Value::Amount(a.clone()).is_greater_than(o)? {
                        return Ok(false);
                    }
                }
                Ok(!none)
            }
            (Value::Sequence(items), Value::Integer(_) | Value::Amount(_)) => {
                for x in items {
                    if !x.is_greater_than(o)? {
                        return Ok(false);
                    }
                }
                Ok(!items.is_empty())
            }
            _ => match o.is_less_than(self) {
                Ok(v) => Ok(v),
                Err(_) => {
                    error_take();
                    add_error_context(&format!("While comparing if {} is greater than {}:", self.dump(false), o.dump(false)));
                    Err(Error::new(format!("Cannot compare {} to {}", self.label(), o.label())))
                }
            },
        }
    }

    pub fn strip_annotations(&self) -> Value {
        self.strip_annotations_keeping(&crate::annotate::KeepDetails::default())
    }

    pub fn strip_annotations_keeping(&self, keep: &crate::annotate::KeepDetails) -> Value {
        match self {
            Value::Amount(a) => Value::Amount(a.strip_annotations(keep)),
            Value::Balance(b) => Value::Balance(b.strip_annotations(keep)),
            Value::Sequence(s) => Value::Sequence(s.iter().map(|v| v.strip_annotations_keeping(keep)).collect()),
            other => other.clone(),
        }
    }

    /// `value_t::value`: market value at `moment`, `Null` when nothing could be priced.
    pub fn market_value(&self, moment: Option<DateTime>, in_terms_of: Option<&crate::commodity::Commodity>) -> Result<Value> {
        Ok(match self {
            Value::Null | Value::Integer(_) => Value::Null,
            Value::Amount(a) => a.value(moment, in_terms_of).map(Value::Amount).unwrap_or(Value::Null),
            Value::Balance(b) if b.is_empty() => self.clone(),
            Value::Balance(b) => b.value(moment, in_terms_of).map(Value::Balance).unwrap_or(Value::Null),
            Value::Sequence(s) => {
                Value::Sequence(s.iter().map(|v| v.market_value(moment, in_terms_of)).collect::<Result<_>>()?)
            }
            _ => {
                add_error_context(&format!("While finding valuation of {}:", self.dump(false)));
                return Err(Error::new(format!("Cannot find the value of {}", self.label())));
            }
        })
    }

    /// `value_t::exchange_commodities`: `-X` targets `A,B`, `A:B` (only A into B), `A!`
    /// (convert even amounts already in a target) and `A=PRICE`.
    pub fn exchange_commodities(&self, spec: &str, add_prices: bool, moment: Option<DateTime>) -> Result<Value> {
        use crate::commodity::Commodity;
        if let Value::Sequence(s) = self {
            return Ok(Value::Sequence(
                s.iter().map(|v| v.exchange_commodities(spec, add_prices, moment)).collect::<Result<_>>()?,
            ));
        }
        if !spec.contains([',', '=', ':']) {
            return self.market_value(moment, Some(&crate::pool::find_or_create(spec)));
        }
        let mut comms: Vec<Commodity> = Vec::new();
        let mut sources: Vec<Option<Commodity>> = Vec::new();
        let mut force: Vec<bool> = Vec::new();
        for name in spec.split(',') {
            let (source_name, target_name) = match name.find(':') {
                Some(i) => (&name[..i], &name[i + 1..]),
                None => ("", name),
            };
            let forced = target_name.ends_with('!');
            let expr_name = if forced { &target_name[..target_name.len() - 1] } else { target_name };
            let comm = crate::pool::parse_price_expression(expr_name, add_prices, moment).map_err(amt_err)?;
            comms.push(comm.referent());
            force.push(forced);
            sources.push(if source_name.is_empty() {
                None
            } else {
                crate::pool::find(source_name).map(|c| c.referent())
            });
        }
        let should_convert = |index: usize, comm: &Commodity| match &sources[index] {
            Some(src) => comm.referent() == *src,
            None => force[index] || !comms.contains(&comm.referent()),
        };
        for (index, target) in comms.iter().enumerate() {
            match self {
                Value::Amount(a) => {
                    if should_convert(index, &a.commodity_or_null()) {
                        if let Some(v) = a.value(moment, Some(target)) {
                            return Ok(Value::Amount(v));
                        }
                    }
                }
                Value::Balance(b) => {
                    let mut temp = Balance::new();
                    let mut repriced = false;
                    for a in b.amounts() {
                        if !should_convert(index, &a.commodity_or_null()) {
                            temp.add_amount(a).map_err(amt_err)?;
                        } else if let Some(v) = a.value(moment, Some(target)) {
                            temp.add_amount(&v).map_err(amt_err)?;
                            repriced = true;
                        } else {
                            temp.add_amount(a).map_err(amt_err)?;
                        }
                    }
                    if repriced {
                        return Ok(Value::Balance(temp));
                    }
                }
                _ => {}
            }
        }
        Ok(self.clone())
    }

    /// `value_t::display_rounded`: every amount rounded to its display precision; zero
    /// entries stay in a balance.
    pub fn display_rounded(&self) -> Result<Value> {
        Ok(match self {
            Value::Integer(_) => self.clone(),
            Value::Amount(a) => Value::Amount(a.display_rounded()),
            Value::Balance(b) => Value::Balance(b.map(|a| a.display_rounded())),
            Value::Sequence(s) => Value::Sequence(s.iter().map(|v| v.display_rounded()).collect::<Result<_>>()?),
            _ => {
                add_error_context(&format!("While display-rounding {}:", self.dump(false)));
                return Err(Error::new(format!("Cannot display-round {}", self.label())));
            }
        })
    }
}

fn error_take() {
    let _ = crate::error::error_context();
}

/// `add_or_set_value`: accumulates into `lhs`, adopting `rhs` when `lhs` is null.
pub fn add_or_set(lhs: &mut Value, rhs: &Amount) -> Result<()> {
    if lhs.is_null() {
        *lhs = Value::Amount(rhs.clone());
    } else {
        *lhs = lhs.add(&Value::Amount(rhs.clone()))?;
    }
    Ok(())
}
