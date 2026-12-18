use crate::amount::{
    Amount, AmountError, PARSE_APPLY_STYLE_TO_BARE, PARSE_NO_ANNOT, PARSE_NO_MIGRATE, PARSE_NO_REDUCE,
    PARSE_SOFT_FAIL, EXTEND_BY_DIGITS,
};
use crate::annotate::{Annotation, PRICE_NOT_PER_UNIT};
use crate::commodity::{
    self, NOMARKET, PRECISION_FROM_PRICE, STYLE_DECIMAL_COMMA, STYLE_DEFAULTS, STYLE_NO_MIGRATE, STYLE_SEPARATED,
    STYLE_SUFFIXED, STYLE_THOUSANDS, STYLE_THOUSANDS_APOSTROPHE,
};
use crate::cursor::{is_space, Cursor};
use crate::pool;
use crate::rational::Rational;

fn parse_quantity(cur: &mut Cursor) -> Vec<u8> {
    let mut value = Vec::new();
    match cur.peek_next_nonws() {
        Some(b'-') => {
            value.push(b'-');
            cur.get();
        }
        Some(b'+') => {
            cur.get();
        }
        _ => {}
    }
    while let Some(c) = cur.peek() {
        if c.is_ascii_digit() || c == b'.' || c == b',' || c == b'\'' {
            value.push(c);
            cur.get();
        } else {
            break;
        }
    }
    while value.last().is_some_and(|c| !c.is_ascii_digit()) {
        value.pop();
        cur.unget();
    }
    // A trailing `.` after the digits marks zero decimal places (`1,234.` is 1234).
    if value.last().is_some_and(|c| c.is_ascii_digit()) && cur.peek() == Some(b'.') {
        cur.get();
        value.push(b'.');
    }
    value
}

fn at_line_end(cur: &Cursor) -> bool {
    cur.eof() || cur.peek() == Some(b'\n')
}

impl Amount {
    /// Parses `[-]NUM[ ]SYM [annotation]` or `SYM[ ][-]NUM [annotation]`, learning the
    /// commodity's style and precision unless `PARSE_NO_MIGRATE`. Returns `Ok(None)` only
    /// under `PARSE_SOFT_FAIL` when no quantity is present.
    pub fn parse(cur: &mut Cursor, flags: u16) -> Result<Option<Amount>, AmountError> {
        let mut symbol = String::new();
        let mut quant: Vec<u8> = Vec::new();
        let mut details = Annotation::default();
        let mut negative = false;
        let mut comm_flags = STYLE_DEFAULTS;

        let mut c = cur.peek_next_nonws();
        if c == Some(b'-') {
            negative = true;
            cur.get();
            c = cur.peek_next_nonws();
        } else if c == Some(b'+') {
            cur.get();
            c = cur.peek_next_nonws();
        }

        if c.is_some_and(|c| c.is_ascii_digit() || c == b'.') {
            quant = parse_quantity(cur);
            if !at_line_end(cur) {
                if cur.peek().is_some_and(is_space) {
                    comm_flags |= STYLE_SEPARATED;
                }
                symbol = commodity::parse_symbol(cur)?;
                if !symbol.is_empty() {
                    comm_flags |= STYLE_SUFFIXED;
                }
                if flags & PARSE_NO_ANNOT == 0 && !at_line_end(cur) {
                    details.parse(cur)?;
                }
            }
        } else {
            symbol = commodity::parse_symbol(cur)?;
            if !at_line_end(cur) {
                if cur.peek().is_some_and(is_space) {
                    comm_flags |= STYLE_SEPARATED;
                }
                quant = parse_quantity(cur);
                if flags & PARSE_NO_ANNOT == 0 && !quant.is_empty() && !at_line_end(cur) {
                    details.parse(cur)?;
                }
            }
        }

        if quant.is_empty() {
            if flags & PARSE_SOFT_FAIL != 0 {
                return Ok(None);
            }
            return Err(AmountError::new("No quantity specified for amount"));
        }

        let comm = if symbol.is_empty() { None } else { Some(pool::find_or_create(&symbol)) };
        let style_comm = comm.clone().unwrap_or_else(pool::null_commodity);

        let mut prec: u16 = 0;
        let mut decimal_offset: u16 = 0;
        let mut last_comma: Option<usize> = None;
        let mut last_period: Option<usize> = None;
        let mut last_apostrophe: Option<usize> = None;
        let mut no_more_commas = false;
        let mut no_more_periods = false;
        let no_migrate_style = style_comm.has_flags(STYLE_NO_MIGRATE);
        let mut decimal_comma_style =
            commodity::decimal_comma_by_default() || style_comm.has_flags(STYLE_DECIMAL_COMMA);

        for idx in (0..quant.len()).rev() {
            let ch = quant[idx];
            if ch == b'.' {
                if no_more_periods {
                    return Err(AmountError::new("Too many periods in amount"));
                }
                if decimal_comma_style {
                    if decimal_offset % 3 != 0 {
                        return Err(AmountError::new("Incorrect use of thousand-mark period"));
                    }
                    comm_flags |= STYLE_THOUSANDS;
                    no_more_commas = true;
                } else if let Some(lc) = last_comma {
                    // A period left of a comma: the comma was the decimal mark after all.
                    decimal_comma_style = true;
                    prec = (quant.len() - 1 - lc) as u16;
                    if decimal_offset % 3 != 0 {
                        return Err(AmountError::new("Incorrect use of thousand-mark period"));
                    }
                    comm_flags |= STYLE_THOUSANDS;
                    no_more_commas = true;
                } else {
                    no_more_periods = true;
                    prec = decimal_offset;
                    decimal_offset = 0;
                }
                if last_period.is_none() {
                    last_period = Some(idx);
                }
            } else if ch == b',' {
                if no_more_commas {
                    return Err(AmountError::new("Too many commas in amount"));
                }
                if decimal_comma_style {
                    if last_period.is_some() {
                        return Err(AmountError::new("Incorrect use of decimal comma"));
                    }
                    no_more_commas = true;
                    prec = decimal_offset;
                    decimal_offset = 0;
                } else {
                    let integer_part_is_zero = last_comma.is_none()
                        && idx > 0
                        && quant[..idx].iter().enumerate().all(|(i, &b)| b == b'0' || (i == 0 && b == b'-'));
                    if decimal_offset % 3 != 0
                        || (last_comma.is_none() && decimal_offset > 3)
                        || integer_part_is_zero
                    {
                        if last_comma.is_some() || last_period.is_some() {
                            return Err(AmountError::new("Incorrect use of thousand-mark comma"));
                        }
                        decimal_comma_style = true;
                        no_more_commas = true;
                        prec = decimal_offset;
                        decimal_offset = 0;
                    } else {
                        comm_flags |= STYLE_THOUSANDS;
                        if last_comma.is_some() {
                            no_more_periods = true;
                        }
                    }
                }
                if last_comma.is_none() {
                    last_comma = Some(idx);
                }
            } else if ch == b'\'' {
                if decimal_offset % 3 != 0 {
                    return Err(AmountError::new("Incorrect use of thousand-mark apostrophe"));
                }
                comm_flags |= STYLE_THOUSANDS | STYLE_THOUSANDS_APOSTROPHE;
                if last_apostrophe.is_none() {
                    last_apostrophe = Some(idx);
                }
            } else {
                decimal_offset += 1;
            }
        }

        if decimal_comma_style {
            comm_flags |= STYLE_DECIMAL_COMMA;
        }

        let mut keep = false;
        if flags & PARSE_NO_MIGRATE != 0 {
            keep = true;
        } else if let Some(c) = comm.as_ref().filter(|_| !no_migrate_style) {
            c.add_flags(comm_flags);
            if c.has_flags(PRECISION_FROM_PRICE) && prec > 0 {
                c.set_precision(prec);
                c.drop_flags(PRECISION_FROM_PRICE);
            } else if prec > c.precision() {
                c.set_precision(prec);
            }
        } else if comm.is_none() && !no_migrate_style && flags & PARSE_APPLY_STYLE_TO_BARE != 0 {
            style_comm.add_flags(comm_flags & (STYLE_THOUSANDS | STYLE_DECIMAL_COMMA | STYLE_THOUSANDS_APOSTROPHE));
            if prec > style_comm.precision() {
                style_comm.set_precision(prec);
            }
        }

        let digits: String =
            quant.iter().filter(|&&b| b != b',' && b != b'.' && b != b'\'').map(|&b| b as char).collect();
        let mut q = Rational::from_decimal(&digits, prec as u32)
            .ok_or_else(|| AmountError::new("No quantity specified for amount"))?;
        if negative {
            q = q.neg();
        }
        let mut amt = Amount { q, prec, keep, cost_prec: false, comm };

        if flags & PARSE_NO_REDUCE == 0 {
            amt.in_place_reduce();
        }

        if amt.comm.is_some() && !details.is_empty() {
            if details.has_flags(PRICE_NOT_PER_UNIT) {
                if let Some(p) = details.price.as_mut() {
                    p.div(&amt.abs())?;
                    if p.has_commodity() && p.keep_precision() {
                        let pc = p.commodity_or_null().precision();
                        let round_prec = amt.prec as i32 + pc as i32 + EXTEND_BY_DIGITS as i32;
                        p.in_place_roundto(round_prec);
                    }
                }
            }
            let base = amt.comm.clone().unwrap();
            amt.comm = Some(pool::find_or_create_annotated(&base, &details));
        }
        Ok(Some(amt))
    }

    pub fn parse_str(s: &str, flags: u16) -> Result<Amount, AmountError> {
        Amount::parse(&mut Cursor::new(s), flags & !PARSE_SOFT_FAIL)
            .map(|a| a.expect("parse without soft fail yields an amount"))
    }

    /// Links two units of a `C` conversion (`larger` = `smaller`), normalized to one unit
    /// of the larger commodity.
    pub fn parse_conversion(larger_str: &str, smaller_str: &str) -> Result<(), AmountError> {
        let mut larger = Amount::parse_str(larger_str, PARSE_NO_REDUCE)?;
        let mut smaller = Amount::parse_str(smaller_str, PARSE_NO_REDUCE)?;
        if !larger.number().is_realzero() {
            let n = larger.number();
            smaller.div(&n)?;
            larger.div(&n)?;
        }
        larger.mul(&smaller.number());

        if let (Some(lc), Some(sc)) = (larger.comm.clone(), smaller.comm.clone()) {
            let cycle = || AmountError::new("Commodity conversion would create a cycle");
            let mut c = Some(sc.clone());
            while let Some(s) = c.as_ref().and_then(|c| c.smaller()) {
                if s.comm.as_ref() == Some(&lc) {
                    return Err(cycle());
                }
                c = s.comm.clone();
            }
            let mut c = Some(lc.clone());
            while let Some(l) = c.as_ref().and_then(|c| c.larger()) {
                if l.comm.as_ref() == Some(&sc) {
                    return Err(cycle());
                }
                c = l.comm.clone();
            }
        }

        if let Some(lc) = larger.comm.clone() {
            lc.set_smaller(Some(smaller.clone()));
            lc.add_flags(smaller.commodity_or_null().flags() | NOMARKET);
        }
        if let Some(sc) = smaller.comm.clone() {
            sc.set_larger(Some(larger));
        }
        Ok(())
    }
}

/// The journal `C LARGER = SMALLER` directive (text after `C`): also records the per-unit
/// rate as a 1970-01-01 price so `-X` can use it.
pub fn conversion_directive(text: &str) -> Result<(), AmountError> {
    let Some((l, s)) = text.split_once('=') else { return Ok(()) };
    let larger = Amount::parse_str(l, PARSE_NO_REDUCE)?;
    let smaller = Amount::parse_str(s, PARSE_NO_REDUCE)?;
    if let (Some(lc), true) = (larger.commodity(), smaller.has_commodity()) {
        let per_unit = smaller.divided_by(&larger.number())?;
        let when = crate::datetime::DateTime::from_date(crate::datetime::Date::from_ymd(1970, 1, 1).unwrap());
        lc.add_price(when, &per_unit, true);
    }
    Amount::parse_conversion(l, s)
}

/// The journal `D AMOUNT` directive (text after `D`): sets the default commodity and
/// locks its style; a bare amount styles plain numbers instead.
pub fn default_commodity_directive(text: &str) -> Result<(), AmountError> {
    let amt = Amount::parse(&mut Cursor::new(text.trim_start()), PARSE_APPLY_STYLE_TO_BARE)?
        .expect("no soft fail");
    let c = amt.commodity_or_null();
    pool::set_default_commodity(Some(c.clone()));
    c.add_flags(commodity::KNOWN | STYLE_NO_MIGRATE);
    Ok(())
}

/// `format AMOUNT` inside a `commodity` block: fixes the precision and stops further
/// style learning.
pub fn commodity_format_directive(comm: &commodity::Commodity, format: &str) -> Result<(), AmountError> {
    let mut cur = Cursor::new(format.trim());
    let amt = Amount::parse(&mut cur, PARSE_NO_REDUCE)?.expect("no soft fail");
    let rest = String::from_utf8_lossy(cur.rest()).into_owned();
    if let Some(trailing) = rest.split_whitespace().next() {
        return Err(AmountError::from_string(format!(
            "unexpected characters '{}' after commodity symbol in format directive",
            trailing
        )));
    }
    let ac = amt.commodity_or_null();
    if ac != *comm {
        return Err(AmountError::from_string(format!(
            "commodity directive symbol {} and format directive symbol {} should be the same",
            comm.symbol(),
            ac.symbol()
        )));
    }
    ac.set_precision(amt.precision());
    ac.add_flags(STYLE_NO_MIGRATE);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(s: &str) -> String {
        pool::reset();
        Amount::parse_str(s, 0).unwrap_err().msg
    }

    #[test]
    fn punctuation_errors() {
        assert_eq!(err("1.2.3 X"), "Too many periods in amount");
        assert_eq!(err("1,2,3 X"), "Too many commas in amount");
        assert_eq!(err("1,23,456 X"), "Incorrect use of thousand-mark comma");
        assert_eq!(err("1'23 X"), "Incorrect use of thousand-mark apostrophe");
        assert_eq!(err("X"), "No quantity specified for amount");
        pool::reset();
        let eur = pool::find_or_create("EUR");
        eur.add_flags(STYLE_DECIMAL_COMMA);
        assert_eq!(Amount::parse_str("1234.5 EUR", 0).unwrap_err().msg, "Incorrect use of thousand-mark period");
        assert_eq!(Amount::parse_str("1.000,5,0 EUR", 0).unwrap_err().msg, "Too many commas in amount");
    }

    #[test]
    fn punctuation_ambiguity() {
        pool::reset();
        let a = Amount::parse_str("1.234,56 EUR", 0).unwrap();
        assert_eq!(a.to_string(), "1.234,56 EUR");
        let g = Amount::parse_str("0,075 GBP", 0).unwrap();
        assert_eq!(g.to_string(), "0,075 GBP");
        let j = Amount::parse_str("1,0000 JPY", 0).unwrap();
        let j2 = Amount::parse_str("1,000 JPY", 0).unwrap();
        assert_eq!(j.plus(&j2).unwrap().to_string(), "2,0000 JPY");
        let k = Amount::parse_str("1,000. KRW", 0).unwrap();
        assert_eq!(k.to_string(), "1,000 KRW");
    }
}
