use std::cell::Cell;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Date {
    days: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DateTime {
    secs: i64,
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i32 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i32 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i32) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

impl Date {
    pub fn from_ymd(y: i32, m: u32, d: u32) -> Option<Date> {
        if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
            return None;
        }
        Some(Date { days: days_from_civil(y, m, d) })
    }

    pub fn ymd(self) -> (i32, u32, u32) {
        civil_from_days(self.days)
    }

    pub fn days_since_epoch(self) -> i32 {
        self.days
    }

    pub fn from_days_since_epoch(days: i32) -> Date {
        Date { days }
    }

    pub fn add_days(self, n: i32) -> Date {
        Date { days: self.days + n }
    }

    /// `%Y/%m/%d` (or `--date-format`), the form used when writing lot dates and journal output.
    pub fn written(self) -> String {
        if let Some(f) = date_format() {
            return self.format(&f);
        }
        let (y, m, d) = self.ymd();
        format!("{:04}/{:02}/{:02}", y, m, d)
    }
}

impl DateTime {
    pub fn from_date(d: Date) -> DateTime {
        DateTime { secs: d.days as i64 * 86400 }
    }

    pub fn from_date_hms(d: Date, h: u32, mi: u32, s: u32) -> DateTime {
        DateTime { secs: d.days as i64 * 86400 + (h * 3600 + mi * 60 + s) as i64 }
    }

    pub fn from_unix(secs: i64) -> DateTime {
        DateTime { secs }
    }

    pub fn unix(self) -> i64 {
        self.secs
    }

    pub fn date(self) -> Date {
        Date { days: self.secs.div_euclid(86400) as i32 }
    }

    pub fn hms(self) -> (u32, u32, u32) {
        let s = self.secs.rem_euclid(86400) as u32;
        (s / 3600, s / 60 % 60, s % 60)
    }

    pub fn seconds_since(self, earlier: DateTime) -> i64 {
        self.secs - earlier.secs
    }

    pub fn written(self) -> String {
        if let Some(f) = datetime_format() {
            return self.format(&f);
        }
        self.format("%Y/%m/%d %H:%M:%S")
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written())
    }
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written())
    }
}

thread_local! {
    static EPOCH: Cell<Option<DateTime>> = const { Cell::new(None) };
    static DATE_FORMAT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    static DATETIME_FORMAT: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// `--date-format`: replaces both the written and the printed date form.
pub fn set_date_format(fmt: &str) {
    DATE_FORMAT.with(|f| *f.borrow_mut() = Some(fmt.to_string()));
}

pub fn date_format() -> Option<String> {
    DATE_FORMAT.with(|f| f.borrow().clone())
}

/// `--datetime-format`: replaces both the written and the printed date-time form.
pub fn set_datetime_format(fmt: &str) {
    DATETIME_FORMAT.with(|f| *f.borrow_mut() = Some(fmt.to_string()));
}

pub fn datetime_format() -> Option<String> {
    DATETIME_FORMAT.with(|f| f.borrow().clone())
}

/// The display form (`FMT_PRINTED`), `%y-%b-%d` unless `--date-format` is given.
pub fn printed_date(d: Date) -> String {
    d.format(&date_format().unwrap_or_else(|| "%y-%b-%d".to_string()))
}

pub fn printed_datetime(t: DateTime) -> String {
    t.format(&datetime_format().unwrap_or_else(|| "%y-%b-%d %H:%M:%S".to_string()))
}

/// A date followed by ` ` or `@` and a time of day (`2018/12/16@08:12:33`); `None` for
/// anything else, including period expressions.
pub fn try_parse_datetime(s: &str) -> Option<DateTime> {
    if s.len() > 127 {
        return None;
    }
    let sep = s.find([' ', '@'])?;
    let day = parse_date(&s[..sep]).ok()?;
    let secs = parse_time_of_day(&s[sep + 1..])?;
    Some(DateTime::from_unix(DateTime::from_date(day).unix() + secs))
}

/// `H[:M[:S[.fraction]]]` with an optional leading `-`, as seconds.
fn parse_time_of_day(s: &str) -> Option<i64> {
    let (neg, body) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let mut parts = body.split(':');
    let mut total = 0i64;
    for (k, mult) in [3600i64, 60, 1].iter().enumerate() {
        let Some(p) = parts.next() else { break };
        let p = if k == 2 { p.split('.').next().unwrap_or("") } else { p };
        if p.is_empty() || !p.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        total += p.parse::<i64>().ok()? * mult;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(if neg { -total } else { total })
}

/// Sets the `--now` override that `current_time()` returns.
pub fn set_epoch(t: Option<DateTime>) {
    EPOCH.with(|e| e.set(t));
}

pub fn epoch() -> Option<DateTime> {
    EPOCH.with(|e| e.get())
}

pub fn current_time() -> DateTime {
    epoch().unwrap_or_else(true_current_time)
}

pub fn true_current_time() -> DateTime {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    DateTime { secs }
}

pub const MONTH_ABBREV: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
pub const MONTH_FULL: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November",
    "December",
];
pub const WEEKDAY_ABBREV: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
pub const WEEKDAY_FULL: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

impl Date {
    /// 0 = Sunday.
    pub fn weekday(self) -> u32 {
        (self.days + 4).rem_euclid(7) as u32
    }

    pub fn year(self) -> i32 {
        self.ymd().0
    }

    pub fn month(self) -> u32 {
        self.ymd().1
    }

    pub fn day(self) -> u32 {
        self.ymd().2
    }

    pub fn day_of_year(self) -> u32 {
        let (y, _, _) = self.ymd();
        (self.days - days_from_civil(y, 1, 1) + 1) as u32
    }

    /// Calendar month arithmetic: a month-end date stays at month end, other days are
    /// clamped to the target month's length.
    pub fn add_months(self, n: i32) -> Date {
        let (y, m, d) = self.ymd();
        let total = y * 12 + (m as i32 - 1) + n;
        let ny = total.div_euclid(12);
        let nm = (total.rem_euclid(12) + 1) as u32;
        let eom = days_in_month(ny, nm);
        let nd = if d == days_in_month(y, m) { eom } else { d.min(eom) };
        Date { days: days_from_civil(ny, nm, nd) }
    }

    pub fn add_years(self, n: i32) -> Date {
        self.add_months(n * 12)
    }

    pub fn format(self, fmt: &str) -> String {
        strftime(fmt, self, 0, 0, 0)
    }
}

impl DateTime {
    pub fn format(self, fmt: &str) -> String {
        let (h, m, s) = self.hms();
        strftime(fmt, self.date(), h, m, s)
    }
}

/// The subset of `strftime` conversions the original's formats use.
pub fn strftime(fmt: &str, d: Date, h: u32, mi: u32, s: u32) -> String {
    let (y, m, day) = d.ymd();
    let mut out = String::new();
    let mut it = fmt.chars();
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let Some(spec) = it.next() else {
            out.push('%');
            break;
        };
        match spec {
            'Y' => out.push_str(&y.to_string()),
            'y' => out.push_str(&format!("{:02}", y.rem_euclid(100))),
            'C' => out.push_str(&format!("{:02}", y.div_euclid(100))),
            'm' => out.push_str(&format!("{:02}", m)),
            'd' => out.push_str(&format!("{:02}", day)),
            'e' => out.push_str(&format!("{:>2}", day)),
            'b' | 'h' => out.push_str(MONTH_ABBREV[m as usize - 1]),
            'B' => out.push_str(MONTH_FULL[m as usize - 1]),
            'a' => out.push_str(WEEKDAY_ABBREV[d.weekday() as usize]),
            'A' => out.push_str(WEEKDAY_FULL[d.weekday() as usize]),
            'u' => out.push_str(&(if d.weekday() == 0 { 7 } else { d.weekday() }).to_string()),
            'w' => out.push_str(&d.weekday().to_string()),
            'j' => out.push_str(&format!("{:03}", d.day_of_year())),
            'F' => out.push_str(&format!("{}-{:02}-{:02}", y, m, day)),
            'D' => out.push_str(&format!("{:02}/{:02}/{:02}", m, day, y.rem_euclid(100))),
            'H' => out.push_str(&format!("{:02}", h)),
            'I' => out.push_str(&format!("{:02}", if h % 12 == 0 { 12 } else { h % 12 })),
            'M' => out.push_str(&format!("{:02}", mi)),
            'S' => out.push_str(&format!("{:02}", s)),
            'p' => out.push_str(if h < 12 { "AM" } else { "PM" }),
            'T' => out.push_str(&format!("{:02}:{:02}:{:02}", h, mi, s)),
            'R' => out.push_str(&format!("{:02}:{:02}", h, mi)),
            'n' => out.push('\n'),
            't' => out.push('\t'),
            '%' => out.push('%'),
            other => {
                out.push('%');
                out.push(other);
            }
        }
    }
    out
}

/// Broken-down time as filled by `strptime`; `year` is the full year.
#[derive(Clone, Copy, Debug)]
struct Tm {
    year: i32,
    mon: u32,
    mday: u32,
    hour: u32,
    min: u32,
    sec: u32,
}

fn get_number(s: &[u8], pos: &mut usize, from: u32, to: u32, n: u32) -> Option<u32> {
    while *pos < s.len() && crate::cursor::is_space(s[*pos]) {
        *pos += 1;
    }
    if *pos >= s.len() || !s[*pos].is_ascii_digit() {
        return None;
    }
    let mut val: u32 = 0;
    let mut left = n;
    loop {
        val = val * 10 + (s[*pos] - b'0') as u32;
        *pos += 1;
        left -= 1;
        if !(left > 0 && val * 10 <= to && *pos < s.len() && s[*pos].is_ascii_digit()) {
            break;
        }
    }
    if val < from || val > to {
        return None;
    }
    Some(val)
}

fn match_name(s: &[u8], pos: &mut usize, full: &[&str], abbrev: &[&str]) -> Option<usize> {
    let rest = &s[*pos..];
    for (i, name) in full.iter().enumerate() {
        if rest.len() >= name.len() && rest[..name.len()].eq_ignore_ascii_case(name.as_bytes()) {
            *pos += name.len();
            return Some(i);
        }
    }
    for (i, name) in abbrev.iter().enumerate() {
        if rest.len() >= name.len() && rest[..name.len()].eq_ignore_ascii_case(name.as_bytes()) {
            *pos += name.len();
            return Some(i);
        }
    }
    None
}

/// glibc-style `strptime`: fills `tm` and returns the unparsed remainder offset.
fn strptime(input: &str, fmt: &str, tm: &mut Tm) -> Option<usize> {
    let s = input.as_bytes();
    let f = fmt.as_bytes();
    let mut pos = 0;
    let mut fi = 0;
    while fi < f.len() {
        let c = f[fi];
        if crate::cursor::is_space(c) {
            while pos < s.len() && crate::cursor::is_space(s[pos]) {
                pos += 1;
            }
            fi += 1;
            continue;
        }
        if c != b'%' {
            if pos >= s.len() || s[pos] != c {
                return None;
            }
            pos += 1;
            fi += 1;
            continue;
        }
        fi += 1;
        let Some(&spec) = f.get(fi) else { return None };
        fi += 1;
        match spec {
            b'Y' => tm.year = get_number(s, &mut pos, 0, 9999, 4)? as i32,
            b'y' => {
                let v = get_number(s, &mut pos, 0, 99, 2)? as i32;
                tm.year = if v >= 69 { 1900 + v } else { 2000 + v };
            }
            b'm' => tm.mon = get_number(s, &mut pos, 1, 12, 2)?,
            b'd' | b'e' => tm.mday = get_number(s, &mut pos, 1, 31, 2)?,
            b'H' => tm.hour = get_number(s, &mut pos, 0, 23, 2)?,
            b'M' => tm.min = get_number(s, &mut pos, 0, 59, 2)?,
            b'S' => tm.sec = get_number(s, &mut pos, 0, 61, 2)?,
            b'b' | b'B' | b'h' => tm.mon = match_name(s, &mut pos, &MONTH_FULL, &MONTH_ABBREV)? as u32 + 1,
            b'a' | b'A' => {
                match_name(s, &mut pos, &WEEKDAY_FULL, &WEEKDAY_ABBREV)?;
            }
            b'j' => {
                get_number(s, &mut pos, 1, 366, 3)?;
            }
            b'F' => {
                tm.year = get_number(s, &mut pos, 0, 9999, 4)? as i32;
                if s.get(pos) != Some(&b'-') {
                    return None;
                }
                pos += 1;
                tm.mon = get_number(s, &mut pos, 1, 12, 2)?;
                if s.get(pos) != Some(&b'-') {
                    return None;
                }
                pos += 1;
                tm.mday = get_number(s, &mut pos, 1, 31, 2)?;
            }
            b'T' => {
                tm.hour = get_number(s, &mut pos, 0, 23, 2)?;
                if s.get(pos) != Some(&b':') {
                    return None;
                }
                pos += 1;
                tm.min = get_number(s, &mut pos, 0, 59, 2)?;
                if s.get(pos) != Some(&b':') {
                    return None;
                }
                pos += 1;
                tm.sec = get_number(s, &mut pos, 0, 61, 2)?;
            }
            b'%' => {
                if s.get(pos) != Some(&b'%') {
                    return None;
                }
                pos += 1;
            }
            b'n' | b't' => {
                while pos < s.len() && crate::cursor::is_space(s[pos]) {
                    pos += 1;
                }
            }
            _ => return None,
        }
    }
    Some(pos)
}

/// The calendar library's constructor checks, with its exact messages.
pub fn checked_date(y: i32, m: u32, d: u32) -> Result<Date, String> {
    if !(1400..=9999).contains(&y) {
        return Err("Year is out of valid range: 1400..9999".to_string());
    }
    if !(1..=12).contains(&m) {
        return Err("Month number is out of range 1..12".to_string());
    }
    if !(1..=31).contains(&d) {
        return Err("Day of month value is out of range 1..31".to_string());
    }
    if d > days_in_month(y, m) {
        return Err("Day of month is not valid for year".to_string());
    }
    Ok(Date { days: days_from_civil(y, m, d) })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateTraits {
    pub has_year: bool,
    pub has_month: bool,
    pub has_day: bool,
}

impl DateTraits {
    pub fn of_format(fmt: &str) -> DateTraits {
        let l = fmt.to_ascii_lowercase();
        DateTraits {
            has_year: l.contains("%f") || l.contains("%y"),
            has_month: l.contains("%f") || l.contains("%m") || l.contains("%b"),
            has_day: l.contains("%f") || l.contains("%d"),
        }
    }
}

const BUILTIN_READERS: [&str; 6] = ["%m/%d", "%Y/%m/%d", "%Y/%m", "%y/%m/%d", "%Y-%m-%d", "%m-%d"];

thread_local! {
    static YEAR_DIRECTIVE: Cell<Option<i32>> = const { Cell::new(None) };
    static CUSTOM_READERS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    static CONVERT_SEPARATORS: Cell<bool> = const { Cell::new(true) };
}

/// The year set by `year`/`Y`/`apply year`; takes priority over `--now` for yearless dates.
pub fn year_directive() -> Option<i32> {
    YEAR_DIRECTIVE.with(|y| y.get())
}

pub fn set_year_directive(y: Option<i32>) {
    YEAR_DIRECTIVE.with(|c| c.set(y));
}

/// `--input-date-format`: tried before the built-in formats, and stops `.`/`-` rewriting.
pub fn set_input_date_format(fmt: &str) {
    CUSTOM_READERS.with(|r| r.borrow_mut().insert(0, fmt.to_string()));
    CONVERT_SEPARATORS.with(|c| c.set(false));
}

pub fn reset_date_parsing() {
    YEAR_DIRECTIVE.with(|y| y.set(None));
    CUSTOM_READERS.with(|r| r.borrow_mut().clear());
    CONVERT_SEPARATORS.with(|c| c.set(true));
}

pub fn current_date() -> Date {
    current_time().date()
}

fn parse_date_mask_routine(date_str: &str, fmt: &str) -> Result<Option<(Date, DateTraits)>, String> {
    if date_str.len() >= 128 {
        return Err(format!("Invalid date: {}", date_str));
    }
    let buf: String = if CONVERT_SEPARATORS.with(|c| c.get()) {
        date_str.chars().map(|c| if c == '.' || c == '-' { '/' } else { c }).collect()
    } else {
        date_str.to_string()
    };
    let mut tm = Tm {
        year: year_directive().unwrap_or_else(|| current_date().year()),
        mon: 1,
        mday: 1,
        hour: 0,
        min: 0,
        sec: 0,
    };
    if strptime(&buf, fmt, &mut tm).is_none() {
        return Ok(None);
    }
    let mut when = checked_date(tm.year, tm.mon, tm.mday)?;

    let when_str = when.format(fmt);
    let p = when_str.as_bytes();
    let q = buf.as_bytes();
    let (mut i, mut j) = (0, 0);
    while i < p.len() && j < q.len() {
        if p[i] != q[j] && p[i] == b'0' {
            i += 1;
        }
        if i >= p.len() || p[i] != q[j] {
            break;
        }
        i += 1;
        j += 1;
    }
    if i < p.len() || j < q.len() {
        return Err(format!("Invalid date: {}", date_str));
    }

    let traits = DateTraits::of_format(fmt);
    if !traits.has_year {
        let (_, m, d) = when.ymd();
        if let Some(y) = year_directive() {
            when = checked_date(y, m, d)?;
        } else {
            let reference = current_date();
            when = checked_date(reference.year(), m, d)?;
            if m > reference.month() {
                when = when.add_years(-1);
            }
        }
    }
    Ok(Some((when, traits)))
}

/// Tries each input format in order; partial matches that fail the round trip are errors.
pub fn parse_date_with_traits(s: &str) -> Result<(Date, DateTraits), String> {
    let mut readers: Vec<String> = CUSTOM_READERS.with(|r| r.borrow().clone());
    readers.extend(BUILTIN_READERS.iter().map(|s| s.to_string()));
    for fmt in &readers {
        if let Some(r) = parse_date_mask_routine(s, fmt)? {
            return Ok(r);
        }
    }
    Err(format!("Invalid date: {}", s))
}

pub fn parse_date(s: &str) -> Result<Date, String> {
    parse_date_with_traits(s).map(|r| r.0)
}

pub fn parse_datetime(s: &str) -> Result<DateTime, String> {
    if s.len() > 127 {
        return Err(format!("Invalid date: {}", s));
    }
    let buf: String = s.chars().map(|c| if c == '.' || c == '-' { '/' } else { c }).collect();
    for fmt in ["%Y/%m/%d %H:%M:%S", "%m/%d/%Y %H:%M:%S"] {
        let mut tm = Tm { year: 1900, mon: 1, mday: 0, hour: 0, min: 0, sec: 0 };
        if strptime(&buf, fmt, &mut tm).is_some() {
            let d = checked_date(tm.year, tm.mon, tm.mday)?;
            return Ok(DateTime::from_date_hms(d, tm.hour, tm.min, tm.sec));
        }
    }
    Err(format!("Invalid date/time: {}", s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_roundtrip() {
        let d = Date::from_ymd(2024, 3, 1).unwrap();
        assert_eq!(d.ymd(), (2024, 3, 1));
        assert_eq!(d.written(), "2024/03/01");
        assert_eq!(Date::from_ymd(1970, 1, 1).unwrap().days_since_epoch(), 0);
        assert!(Date::from_ymd(2023, 2, 29).is_none());
        let t = parse_datetime("2024-01-01 10:30:05").unwrap();
        assert_eq!(t.written(), "2024/01/01 10:30:05");
        assert_eq!(parse_date("2024/02/30").unwrap_err(), "Day of month is not valid for year");
        assert_eq!(parse_date("2024/13/01").unwrap_err(), "Invalid date: 2024/13/01");
        assert_eq!(parse_date("24/01/15").unwrap_err(), "Year is out of valid range: 1400..9999");
        assert_eq!(parse_date("2024").unwrap_err(), "Invalid date: 2024");
        assert_eq!(parse_date("2024-1-5").unwrap().written(), "2024/01/05");
    }
}
