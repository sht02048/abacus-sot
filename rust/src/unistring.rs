//! Display width of UTF-8 text (the original's `unistring` and `mk_wcwidth`).

const COMBINING: &[(u32, u32)] = &[
    (0x0300, 0x036F),
    (0x0483, 0x0486),
    (0x0488, 0x0489),
    (0x0591, 0x05BD),
    (0x05BF, 0x05BF),
    (0x05C1, 0x05C2),
    (0x05C4, 0x05C5),
    (0x05C7, 0x05C7),
    (0x0600, 0x0603),
    (0x0610, 0x0615),
    (0x064B, 0x065E),
    (0x0670, 0x0670),
    (0x06D6, 0x06E4),
    (0x06E7, 0x06E8),
    (0x06EA, 0x06ED),
    (0x070F, 0x070F),
    (0x0711, 0x0711),
    (0x0730, 0x074A),
    (0x07A6, 0x07B0),
    (0x07EB, 0x07F3),
    (0x0901, 0x0902),
    (0x093C, 0x093C),
    (0x0941, 0x0948),
    (0x094D, 0x094D),
    (0x0951, 0x0954),
    (0x0962, 0x0963),
    (0x0981, 0x0981),
    (0x09BC, 0x09BC),
    (0x09C1, 0x09C4),
    (0x09CD, 0x09CD),
    (0x09E2, 0x09E3),
    (0x0A01, 0x0A02),
    (0x0A3C, 0x0A3C),
    (0x0A41, 0x0A42),
    (0x0A47, 0x0A48),
    (0x0A4B, 0x0A4D),
    (0x0A70, 0x0A71),
    (0x0A81, 0x0A82),
    (0x0ABC, 0x0ABC),
    (0x0AC1, 0x0AC5),
    (0x0AC7, 0x0AC8),
    (0x0ACD, 0x0ACD),
    (0x0AE2, 0x0AE3),
    (0x0B01, 0x0B01),
    (0x0B3C, 0x0B3C),
    (0x0B3F, 0x0B3F),
    (0x0B41, 0x0B43),
    (0x0B4D, 0x0B4D),
    (0x0B56, 0x0B56),
    (0x0B82, 0x0B82),
    (0x0BC0, 0x0BC0),
    (0x0BCD, 0x0BCD),
    (0x0C3E, 0x0C40),
    (0x0C46, 0x0C48),
    (0x0C4A, 0x0C4D),
    (0x0C55, 0x0C56),
    (0x0CBC, 0x0CBC),
    (0x0CBF, 0x0CBF),
    (0x0CC6, 0x0CC6),
    (0x0CCC, 0x0CCD),
    (0x0CE2, 0x0CE3),
    (0x0D41, 0x0D43),
    (0x0D4D, 0x0D4D),
    (0x0DCA, 0x0DCA),
    (0x0DD2, 0x0DD4),
    (0x0DD6, 0x0DD6),
    (0x0E31, 0x0E31),
    (0x0E34, 0x0E3A),
    (0x0E47, 0x0E4E),
    (0x0EB1, 0x0EB1),
    (0x0EB4, 0x0EB9),
    (0x0EBB, 0x0EBC),
    (0x0EC8, 0x0ECD),
    (0x0F18, 0x0F19),
    (0x0F35, 0x0F35),
    (0x0F37, 0x0F37),
    (0x0F39, 0x0F39),
    (0x0F71, 0x0F7E),
    (0x0F80, 0x0F84),
    (0x0F86, 0x0F87),
    (0x0F90, 0x0F97),
    (0x0F99, 0x0FBC),
    (0x0FC6, 0x0FC6),
    (0x102D, 0x1030),
    (0x1032, 0x1032),
    (0x1036, 0x1037),
    (0x1039, 0x1039),
    (0x1058, 0x1059),
    (0x1160, 0x11FF),
    (0x135F, 0x135F),
    (0x1712, 0x1714),
    (0x1732, 0x1734),
    (0x1752, 0x1753),
    (0x1772, 0x1773),
    (0x17B4, 0x17B5),
    (0x17B7, 0x17BD),
    (0x17C6, 0x17C6),
    (0x17C9, 0x17D3),
    (0x17DD, 0x17DD),
    (0x180B, 0x180D),
    (0x18A9, 0x18A9),
    (0x1920, 0x1922),
    (0x1927, 0x1928),
    (0x1932, 0x1932),
    (0x1939, 0x193B),
    (0x1A17, 0x1A18),
    (0x1B00, 0x1B03),
    (0x1B34, 0x1B34),
    (0x1B36, 0x1B3A),
    (0x1B3C, 0x1B3C),
    (0x1B42, 0x1B42),
    (0x1B6B, 0x1B73),
    (0x1DC0, 0x1DCA),
    (0x1DFE, 0x1DFF),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2063),
    (0x206A, 0x206F),
    (0x20D0, 0x20EF),
    (0x302A, 0x302F),
    (0x3099, 0x309A),
    (0xA806, 0xA806),
    (0xA80B, 0xA80B),
    (0xA825, 0xA826),
    (0xFB1E, 0xFB1E),
    (0xFE00, 0xFE0F),
    (0xFE20, 0xFE23),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x10A01, 0x10A03),
    (0x10A05, 0x10A06),
    (0x10A0C, 0x10A0F),
    (0x10A38, 0x10A3A),
    (0x10A3F, 0x10A3F),
    (0x1D167, 0x1D169),
    (0x1D173, 0x1D182),
    (0x1D185, 0x1D18B),
    (0x1D1AA, 0x1D1AD),
    (0x1D242, 0x1D244),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
    (0xE0100, 0xE01EF),
];

/// `mk_wcwidth`: 0 for NUL and combining marks, -1 for other control characters, 2 for
/// East Asian wide characters, 1 otherwise.
pub fn wcwidth(ucs: u32) -> i32 {
    if ucs == 0 {
        return 0;
    }
    if ucs < 32 || (0x7f..0xa0).contains(&ucs) {
        return -1;
    }
    if COMBINING.binary_search_by(|&(lo, hi)| if hi < ucs { std::cmp::Ordering::Less } else if lo > ucs { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Equal }).is_ok() {
        return 0;
    }
    let wide = ucs >= 0x1100
        && (ucs <= 0x115f
            || ucs == 0x2329
            || ucs == 0x232a
            || ((0x2e80..=0xa4cf).contains(&ucs) && ucs != 0x303f)
            || (0xac00..=0xd7a3).contains(&ucs)
            || (0xf900..=0xfaff).contains(&ucs)
            || (0xfe10..=0xfe19).contains(&ucs)
            || (0xfe30..=0xfe6f).contains(&ucs)
            || (0xff00..=0xff60).contains(&ucs)
            || (0xffe0..=0xffe6).contains(&ucs)
            || (0x20000..=0x2fffd).contains(&ucs)
            || (0x30000..=0x3fffd).contains(&ucs));
    1 + wide as i32
}

/// Column width of one character as the original adds it into a `size_t`: a control
/// character's -1 wraps, which shortens the sum by one.
fn char_cols(c: char) -> usize {
    wcwidth(c as u32) as isize as usize
}

/// `unistring::width()`: the sum of `mk_wcwidth` over the codepoints (no ANSI handling).
pub fn raw_width(s: &str) -> usize {
    s.chars().fold(0usize, |w, c| w.wrapping_add(char_cols(c)))
}

/// `unistring::length()`: the number of codepoints.
pub fn length(s: &str) -> usize {
    s.chars().count()
}

/// `strip_ansi_escapes`: drops `ESC [ params intermediates final` sequences.
pub fn strip_ansi(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == 0x1b && i + 1 < b.len() && b[i + 1] == b'[' {
            i += 2;
            while i < b.len() && (0x30..=0x3f).contains(&b[i]) {
                i += 1;
            }
            while i < b.len() && (0x20..=0x2f).contains(&b[i]) {
                i += 1;
            }
            i += 1;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Display width with ANSI escapes removed.
pub fn width(s: &str) -> usize {
    raw_width(&strip_ansi(s))
}

/// `unistring::extract_by_width`: `len` columns starting at column `begin`; a wide
/// character cut by either edge is replaced by `.` for the columns it would cover.
pub fn extract_by_width(s: &str, begin: usize, len: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    let this_width = raw_width(s);
    let len = if begin.wrapping_add(len) > this_width { this_width.wrapping_sub(begin) } else { len };
    let end = begin.wrapping_add(len);
    let mut pos = 0usize;
    let (mut begin_idx, mut end_idx, mut head, mut tail) = (0usize, 0usize, 0usize, 0usize);
    for (idx, &c) in chars.iter().enumerate() {
        let w = char_cols(c);
        let next = pos.wrapping_add(w);
        if pos < begin {
            if next >= begin {
                head = next.min(end) - begin;
                begin_idx = idx + 1;
            }
        } else if pos < end {
            if next > end {
                tail = end - pos;
                end_idx = idx;
            }
            if next == end {
                tail = 0;
                end_idx = idx + 1;
            }
        }
        pos = next;
    }
    let mut out = ".".repeat(head);
    if begin_idx < end_idx {
        out.extend(&chars[begin_idx..end_idx]);
    }
    out.push_str(&".".repeat(tail));
    out
}

/// Pads `s` to `width_cols` display columns (ANSI escapes do not count), on the left when
/// `right`; `redden` wraps the text in red.
pub fn justify(s: &str, width_cols: i32, right: bool, redden: bool) -> String {
    let body = if redden { format!("\x1b[31m{}\x1b[0m", s) } else { s.to_string() };
    let spacing = width_cols as i64 - raw_width(&strip_ansi(s)) as i32 as i64;
    let pad = if spacing > 0 { " ".repeat(spacing as usize) } else { String::new() };
    if right {
        pad + &body
    } else {
        body + &pad
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths() {
        assert_eq!(wcwidth('한' as u32), 2);
        assert_eq!(wcwidth('₩' as u32), 1);
        assert_eq!(wcwidth(0x301), 0);
        assert_eq!(wcwidth('\t' as u32), -1);
        assert_eq!(width("한글 상점"), 9);
        assert_eq!(width("\x1b[34mabc\x1b[0m"), 3);
    }

    #[test]
    fn extract_pads_split_wide_chars() {
        assert_eq!(extract_by_width("한글 상점", 0, 6), "한글 .");
        assert_eq!(extract_by_width("한글", 1, 2), "..");
        assert_eq!(extract_by_width("abcdef", 2, 3), "cde");
        assert_eq!(extract_by_width("abc", 1, 10), "bc");
    }
}
