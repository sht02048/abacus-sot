//! `format_t::truncate`: shortening text to a display width, including the account-name
//! abbreviation used by register reports.

use std::cell::Cell;

use crate::unistring::{extract_by_width, raw_width};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elision {
    Trailing,
    Middle,
    Leading,
    Abbreviate,
}

thread_local! {
    static DEFAULT_STYLE: Cell<Elision> = const { Cell::new(Elision::Trailing) };
    static STYLE_CHANGED: Cell<bool> = const { Cell::new(false) };
}

/// `--truncate STYLE`: the style every later truncation uses, which also turns off
/// automatic account abbreviation.
pub fn set_default_style(style: Elision) {
    DEFAULT_STYLE.with(|s| s.set(style));
    STYLE_CHANGED.with(|c| c.set(true));
}

pub fn reset_default_style() {
    DEFAULT_STYLE.with(|s| s.set(Elision::Trailing));
    STYLE_CHANGED.with(|c| c.set(false));
}

/// Shortens `s` to `width` columns; `abbrev_len > 0` selects account abbreviation unless a
/// style was chosen with `--truncate`.
pub fn truncate(s: &str, width: usize, abbrev_len: usize) -> String {
    let len = raw_width(s);
    if width == 0 || len <= width {
        return s.to_string();
    }
    if width < 3 {
        return extract_by_width(s, 0, width);
    }
    let mut style = DEFAULT_STYLE.with(|d| d.get());
    if abbrev_len > 0 && !STYLE_CHANGED.with(|c| c.get()) {
        style = Elision::Abbreviate;
    }
    match style {
        Elision::Leading => format!("..{}", extract_by_width(s, len - (width - 2), width - 2)),
        Elision::Middle => {
            let half = (width - 2) / 2;
            let rest = half + (width - 2) % 2;
            format!("{}..{}", extract_by_width(s, 0, half), extract_by_width(s, len - rest, rest))
        }
        Elision::Abbreviate if abbrev_len > 0 => abbreviate(s, len, width, abbrev_len),
        Elision::Abbreviate | Elision::Trailing => format!("{}..", extract_by_width(s, 0, width - 2)),
    }
}

/// Shrinks the leading account segments in weighted passes (the weight is the code's
/// `counter * 3`, not the formula its comment describes), never below `abbrev_len`; if
/// that is still too wide, cuts from the front and prepends `..`.
fn abbreviate(s: &str, len: usize, width: usize, abbrev_len: usize) -> String {
    let parts: Vec<&str> = s.split(':').collect();
    let mut lens: Vec<usize> = parts.iter().map(|p| raw_width(p)).collect();
    let mut overflow = len - width;
    let mut iteration = 1usize;
    let len_minus_last = len - *lens.last().unwrap();
    while overflow > 0 {
        let overflow_at_start = overflow;
        let mut counter = lens.len();
        for (i, seg) in lens.iter_mut().enumerate() {
            counter -= 1;
            if counter == 0 || overflow == 0 {
                break;
            }
            let mut adjust = if overflow == 1 {
                1
            } else {
                (overflow as f64 * (((*seg + counter * 3) as f64 * iteration as f64) / (len_minus_last as f64 - counter as f64)))
                    .ceil() as usize
            };
            if adjust == 0 {
                adjust = 1;
            } else if adjust > overflow {
                adjust = overflow;
            }
            let slack = *seg - (*seg).min(abbrev_len);
            if adjust > slack {
                adjust = slack;
            }
            if adjust > 0 {
                let bytes = parts[i].as_bytes();
                while adjust < *seg && bytes.get(*seg - adjust - 1).is_some_and(|b| b.is_ascii_whitespace()) {
                    adjust += 1;
                }
                *seg -= adjust;
                overflow = overflow.saturating_sub(adjust);
            }
        }
        if overflow == overflow_at_start {
            break;
        }
        iteration += 1;
    }

    let mut result = String::new();
    for (i, part) in parts.iter().enumerate() {
        if i + 1 == parts.len() {
            result.push_str(part);
            break;
        }
        if raw_width(part) > lens[i] {
            result.push_str(&extract_by_width(part, 0, lens[i]));
        } else {
            result.push_str(part);
        }
        result.push(':');
    }
    if overflow > 0 {
        let w = raw_width(&result);
        format!("..{}", extract_by_width(&result, w - (width - 2), width - 2))
    } else {
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abbreviation_follows_the_code_formula() {
        assert_eq!(truncate("Expenses:Food:Groceries", 22, 2), "Expense:Food:Groceries");
        assert_eq!(truncate("Equity:Opening Balances", 22, 2), "Equit:Opening Balances");
        assert_eq!(
            truncate("Expenses:Very Long Account Name Segment:Another Long Segment:Leaf", 22, 2),
            "Ex:Ve:Another Lon:Leaf"
        );
        assert_eq!(truncate("Expenses:Very Long Account Name Segment:Another Long Segment:Leaf", 10, 2), "..:An:Leaf");
        assert_eq!(truncate("Expenses:Food:Groceries", 2, 2), "Ex");
        assert_eq!(truncate("abc", 3, 2), "abc");
    }
}
