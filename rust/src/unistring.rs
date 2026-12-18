/// Terminal column width of one character (wcwidth: wide East Asian = 2, combining = 0).
pub fn char_width(c: char) -> usize {
    let cp = c as u32;
    if cp == 0 {
        return 0;
    }
    if (0x0300..=0x036F).contains(&cp) || (0x200B..=0x200F).contains(&cp) || (0xFE00..=0xFE0F).contains(&cp) {
        return 0;
    }
    let wide = (0x1100..=0x115F).contains(&cp)
        || (0x2E80..=0x303E).contains(&cp)
        || (0x3041..=0x33FF).contains(&cp)
        || (0x3400..=0x4DBF).contains(&cp)
        || (0x4E00..=0x9FFF).contains(&cp)
        || (0xA000..=0xA4CF).contains(&cp)
        || (0xAC00..=0xD7A3).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
        || (0xFE30..=0xFE4F).contains(&cp)
        || (0xFF00..=0xFF60).contains(&cp)
        || (0xFFE0..=0xFFE6).contains(&cp)
        || (0x1F300..=0x1F64F).contains(&cp)
        || (0x1F900..=0x1F9FF).contains(&cp)
        || (0x20000..=0x3FFFD).contains(&cp);
    if wide {
        2
    } else {
        1
    }
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' && it.peek() == Some(&'[') {
            it.next();
            for d in it.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

pub fn width(s: &str) -> usize {
    strip_ansi(s).chars().map(char_width).sum()
}

/// Pads `s` to `width` columns, on the left when `right` (right-justified).
pub fn justify(s: &str, width_cols: i32, right: bool, redden: bool) -> String {
    let body = if redden { format!("\x1b[31m{}\x1b[0m", s) } else { s.to_string() };
    let spacing = width_cols - width(s) as i32;
    let pad = if spacing > 0 { " ".repeat(spacing as usize) } else { String::new() };
    if right {
        pad + &body
    } else {
        body + &pad
    }
}
