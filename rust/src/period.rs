//! Walking a `DateInterval` period by period (the original's `stabilize`, `find_period`
//! and `operator++`), used by interval reports such as `register --monthly`.

use crate::datetime::{current_date, printed_date, Date};
use crate::error::{Error, Result};
use crate::times::{DateDuration, DateInterval, Quantum};

impl DateInterval {
    fn resolve_end(&mut self) {
        let Some(duration) = self.duration else { return };
        if let (Some(start), None) = (self.start, self.end_of_duration) {
            self.end_of_duration = Some(duration.add(start));
        }
        if let (Some(finish), Some(eod)) = (self.finish, self.end_of_duration) {
            if eod > finish {
                self.end_of_duration = Some(finish);
            }
        }
        if self.start.is_some() && self.next.is_none() {
            self.next = self.end_of_duration;
        }
    }

    /// Seeds `start`/`end_of_duration` from `date` (once) and settles the current period.
    pub fn stabilize(&mut self, date: Option<Date>, align_intervals: bool) -> Result<()> {
        if let (Some(date), false) = (date, self.aligned) {
            if let Some(duration) = self.duration {
                let initial_start = self.start.or_else(|| self.begin());
                let initial_finish = self.finish.or_else(|| self.end());
                let when = self.start.unwrap_or(date);
                match duration.quantum {
                    Quantum::Months | Quantum::Quarters | Quantum::Years | Quantum::Weeks => {
                        if align_intervals && self.since_specified {
                            self.start = Some(when);
                        } else if let (true, Some(init)) = (self.since_specified, initial_start) {
                            let mut start = init;
                            let mut next = duration.add(start);
                            while next <= when {
                                start = next;
                                next = duration.add(start);
                            }
                            self.start = Some(start);
                        } else if duration.quantum == Quantum::Weeks {
                            let period = duration.length * 7;
                            self.start =
                                Some(DateDuration::find_nearest(when.add_days(-(period + 400 % period)), duration.quantum));
                        } else {
                            self.start = Some(DateDuration::find_nearest(when, duration.quantum));
                        }
                    }
                    Quantum::Days => self.start = Some(when),
                }

                while self.start.is_some_and(|s| s < date) {
                    let mut next_interval = self.clone();
                    next_interval.increment()?;
                    if next_interval.start.is_some_and(|s| s <= date) {
                        *self = next_interval;
                    } else {
                        self.end_of_duration = None;
                        self.next = None;
                        break;
                    }
                }

                if let Some(init) = initial_start {
                    if self.start.is_none_or(|s| s < init) {
                        self.resolve_end();
                        self.start = Some(init);
                        if self.end_of_duration.is_some_and(|e| e <= init) {
                            self.end_of_duration = None;
                            self.next = None;
                            self.resolve_end();
                        }
                    }
                }
                if let Some(init) = initial_finish {
                    if self.finish.is_none_or(|f| f > init) {
                        self.finish = Some(init);
                    }
                }
            } else if let Some(range) = self.range {
                self.start = range.begin()?;
                self.finish = range.end()?;
            }
            self.aligned = true;
        }

        if self.duration.is_none() {
            if self.start.is_none() && self.finish.is_none() {
                return Err(Error::new("Invalid date interval: neither start, nor finish, nor duration"));
            }
        } else {
            self.resolve_end();
        }
        Ok(())
    }

    /// Moves to the period containing `date`, scanning forward when `allow_shift`.
    pub fn find_period(&mut self, date: Date, align_intervals: bool, allow_shift: bool) -> Result<bool> {
        self.stabilize(Some(date), align_intervals)?;
        if self.finish.is_some_and(|f| date > f) {
            return Ok(false);
        }
        let Some(start) = self.start else {
            return Err(Error::new("Date interval is improperly initialized"));
        };
        if date < start {
            return Ok(false);
        }
        let Some(eod) = self.end_of_duration else { return Ok(false) };
        if date < eod {
            return Ok(true);
        }
        let duration = self.duration.expect("end_of_duration implies a duration");
        let mut scan = start;
        let mut end_of_scan = eod;
        while date >= scan && self.finish.is_none_or(|f| scan < f) {
            if date < end_of_scan {
                self.start = Some(scan);
                self.end_of_duration = Some(end_of_scan);
                self.next = None;
                self.resolve_end();
                return Ok(true);
            } else if !allow_shift {
                break;
            }
            scan = duration.add(scan);
            end_of_scan = duration.add(scan);
        }
        Ok(false)
    }

    pub fn within_period(&mut self, date: Date) -> Result<bool> {
        self.find_period(date, false, false)
    }

    /// The last day of the current period.
    pub fn inclusive_end(&self) -> Option<Date> {
        self.end_of_duration.map(|d| d.add_days(-1))
    }

    fn dump_fields(&self, out: &mut String) {
        if let Some(r) = &self.range {
            out.push_str(&format!("   range: {}\n", r.to_string()));
        }
        if let Some(s) = self.start {
            out.push_str(&format!("   start: {}\n", printed_date(s)));
        }
        if let Some(f) = self.finish {
            out.push_str(&format!("  finish: {}\n", printed_date(f)));
        }
        if let Some(d) = &self.duration {
            out.push_str(&format!("duration: {}\n", d.to_string()));
        }
    }

    /// The `period` command's report: the interval before and after stabilizing, then up
    /// to 20 of its periods.
    pub fn dump(&mut self, out: &mut String) -> Result<()> {
        out.push_str("--- Before stabilization ---\n");
        self.dump_fields(out);
        let when = self.begin().unwrap_or_else(current_date);
        self.stabilize(Some(when), false)?;
        out.push_str("\n--- After stabilization ---\n");
        self.dump_fields(out);
        out.push_str("\n--- Sample dates in range (max. 20) ---\n");
        let mut last_date: Option<Date> = None;
        let mut i = 0;
        while i < 20 {
            let Some(start) = self.start else { break };
            if last_date == Some(start) {
                break;
            }
            out.push_str(&format!("{:>2}: {}", i + 1, printed_date(start)));
            if self.duration.is_some() {
                if let Some(end) = self.inclusive_end() {
                    out.push_str(&format!(" -- {}", printed_date(end)));
                }
            }
            out.push('\n');
            if self.duration.is_none() {
                break;
            }
            last_date = Some(start);
            i += 1;
            self.increment()?;
        }
        Ok(())
    }

    /// `++interval`: the next period; `start` becomes `None` past `finish`.
    pub fn increment(&mut self) -> Result<()> {
        if self.start.is_none() {
            return Err(Error::new("Cannot increment an unstarted date interval"));
        }
        self.stabilize(None, false)?;
        let Some(duration) = self.duration else {
            return Err(Error::new("Cannot increment a date interval without a duration"));
        };
        let next = self.next.expect("a stabilized interval has a next period");
        if self.finish.is_some_and(|f| next >= f) {
            self.start = None;
        } else {
            self.start = Some(next);
            self.end_of_duration = Some(duration.add(next));
        }
        self.next = None;
        self.resolve_end();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monthly_periods() {
        let mut iv = DateInterval::parse("monthly").unwrap();
        let d = Date::from_ymd(2024, 1, 5).unwrap();
        assert!(iv.find_period(d, false, true).unwrap());
        assert_eq!(iv.start, Date::from_ymd(2024, 1, 1));
        assert_eq!(iv.inclusive_end(), Date::from_ymd(2024, 1, 31));
        assert!(!iv.within_period(Date::from_ymd(2024, 2, 15).unwrap()).unwrap());
        iv.increment().unwrap();
        assert_eq!(iv.start, Date::from_ymd(2024, 2, 1));
        assert!(iv.within_period(Date::from_ymd(2024, 2, 15).unwrap()).unwrap());
        assert_eq!(iv.inclusive_end(), Date::from_ymd(2024, 2, 29));
    }
}
