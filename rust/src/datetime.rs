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

    /// `%Y/%m/%d`, the form used when writing lot dates and journal output.
    pub fn written(self) -> String {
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
        let (h, m, s) = self.hms();
        format!("{} {:02}:{:02}:{:02}", self.date().written(), h, m, s)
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

/// Minimal `Y/M/D` reader (`-` and `.` accepted as separators). Ticket 01 owns the full
/// date grammar and its error texts and should replace this body.
pub fn parse_date(s: &str) -> Result<Date, String> {
    let norm: String = s.trim().chars().map(|c| if c == '-' || c == '.' { '/' } else { c }).collect();
    let parts: Vec<&str> = norm.split('/').collect();
    if parts.len() == 3 {
        if let (Ok(y), Ok(m), Ok(d)) = (parts[0].parse::<i32>(), parts[1].parse::<u32>(), parts[2].parse::<u32>()) {
            if let Some(date) = Date::from_ymd(y, m, d) {
                return Ok(date);
            }
        }
    }
    Err(format!("Invalid date: {}", s))
}

pub fn parse_datetime(s: &str) -> Result<DateTime, String> {
    let s = s.trim();
    let (dpart, tpart) = match s.split_once(' ') {
        Some((d, t)) => (d, Some(t.trim())),
        None => (s, None),
    };
    let date = parse_date(dpart)?;
    let Some(t) = tpart else {
        return Ok(DateTime::from_date(date));
    };
    let nums: Vec<Option<u32>> = t.split(':').map(|x| x.parse().ok()).collect();
    match nums.as_slice() {
        [Some(h), Some(m)] if *h < 24 && *m < 60 => Ok(DateTime::from_date_hms(date, *h, *m, 0)),
        [Some(h), Some(m), Some(sec)] if *h < 24 && *m < 60 && *sec < 60 => {
            Ok(DateTime::from_date_hms(date, *h, *m, *sec))
        }
        _ => Err(format!("Invalid date/time: {}", s)),
    }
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
        let t = parse_datetime("2024-01-01 10:30").unwrap();
        assert_eq!(t.written(), "2024/01/01 10:30:00");
    }
}
