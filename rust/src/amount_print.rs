use crate::amount::{Amount, PRINT_ELIDE_COMMODITY_QUOTES, PRINT_NO_COMPUTED_ANNOTATIONS};
use crate::commodity::{
    self, Commodity, STYLE_DECIMAL_COMMA, STYLE_SEPARATED, STYLE_SUFFIXED, STYLE_THOUSANDS,
    STYLE_THOUSANDS_APOSTROPHE, STYLE_TIME_COLON,
};
use crate::pool;
use crate::rational::Rational;

/// Decimal text of `q` at `precision` places (binary half-even, see `Rational::to_fixed`).
/// With `zeros_prec >= 0`, trailing zeros past that many places are dropped (and the point
/// when nothing remains). `style` applies a commodity's separators, decimal comma and the
/// `h`/`m` time-colon form.
pub fn format_quantity(q: &Rational, precision: u16, zeros_prec: i32, style: Option<&Commodity>) -> String {
    let mut buf = q.to_fixed(precision).into_bytes();
    if zeros_prec >= 0 {
        if let Some(point) = buf.iter().position(|&b| b == b'.').filter(|&p| p > 0) {
            let point = point as i64;
            let zp = zeros_prec as i64;
            let mut index = buf.len() as i64;
            loop {
                index -= 1;
                if index >= point + 1 + zp && buf[index as usize] == b'0' {
                    continue;
                }
                break;
            }
            buf.truncate((index + 1) as usize);
            if index >= point + zp && buf[index as usize] == b'.' {
                buf.truncate(index as usize);
            }
        }
    }
    let Some(comm) = style else {
        return String::from_utf8(buf).unwrap();
    };

    let mut integer_digits = 0i32;
    if comm.has_flags(STYLE_THOUSANDS) {
        for &b in &buf {
            if b == b'.' {
                break;
            } else if b != b'-' {
                integer_digits += 1;
            }
        }
    }
    let time_colon = (comm.symbol() == "h" || comm.symbol() == "m")
        && (commodity::time_colon_by_default() || comm.has_flags(STYLE_TIME_COLON));
    let decimal_comma = commodity::decimal_comma_by_default() || comm.has_flags(STYLE_DECIMAL_COMMA);

    let mut out = String::new();
    for (i, &b) in buf.iter().enumerate() {
        if b == b'.' {
            if time_colon {
                out.push(':');
                let frac: Vec<u8> = buf[i + 1..].iter().copied().take_while(|c| c.is_ascii_digit()).collect();
                let mut frac_val: i64 = 0;
                let mut divisor: i64 = 1;
                for &d in &frac {
                    frac_val = frac_val.wrapping_mul(10).wrapping_add((d - b'0') as i64);
                    divisor = divisor.wrapping_mul(10);
                }
                let minutes = (frac_val * 60 + divisor / 2) / divisor;
                let min_width = if minutes >= 10 { 2 } else { 1 };
                let width = frac.len().max(min_width);
                out.push_str(&format!("{:0width$}", minutes, width = width));
                break;
            } else if decimal_comma {
                out.push(',');
            } else {
                out.push('.');
            }
        } else if b == b'-' {
            out.push('-');
        } else {
            out.push(b as char);
            if integer_digits > 3 {
                integer_digits -= 1;
                if integer_digits % 3 == 0 {
                    if time_colon {
                        out.push(':');
                    } else if comm.has_flags(STYLE_THOUSANDS_APOSTROPHE) {
                        out.push('\'');
                    } else if decimal_comma {
                        out.push('.');
                    } else {
                        out.push(',');
                    }
                }
            }
        }
    }
    out
}

impl Amount {
    pub fn print(&self, flags: u8) -> String {
        let comm = self.commodity_or_null();
        let elide = flags & PRINT_ELIDE_COMMODITY_QUOTES != 0;
        let mut out = String::new();
        if !comm.has_flags(STYLE_SUFFIXED) {
            out.push_str(&comm.print(elide));
            if comm.has_flags(STYLE_SEPARATED) {
                out.push(' ');
            }
        }
        let mut disp_prec = self.display_precision();
        let mut zeros_prec: i32 = if self.has_commodity() { comm.precision() as i32 } else { 0 };
        if self.has_commodity() && self.cost_prec && self.prec > comm.precision() {
            let cp = comm.precision();
            let widen = cp == 0 || self.q.roundto(cp as i32).is_zero();
            if widen {
                disp_prec = self.prec;
                zeros_prec = self.prec as i32;
            }
        }
        out.push_str(&format_quantity(&self.q, disp_prec, zeros_prec, Some(&comm)));
        if comm.has_flags(STYLE_SUFFIXED) {
            if comm.has_flags(STYLE_SEPARATED) {
                out.push(' ');
            }
            out.push_str(&comm.print(elide));
        }
        if let Some(ann) = comm.annotation() {
            out.push_str(&ann.print(pool::keep_base(), flags & PRINT_NO_COMPUTED_ANNOTATIONS != 0, Some(self), flags));
        }
        out
    }
}
