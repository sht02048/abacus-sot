use std::cell::Cell;

use crate::datetime::{checked_date, current_date, parse_date_with_traits, Date, DateTraits, MONTH_ABBREV, WEEKDAY_ABBREV};
use crate::error::{Error, Result};

thread_local! {
    static START_OF_WEEK: Cell<u32> = const { Cell::new(0) };
    static DAY_OF_PERIOD: Cell<i32> = const { Cell::new(0) };
}

/// First weekday of a week (0 = Sunday), set by `--start-of-week`.
pub fn start_of_week() -> u32 {
    START_OF_WEEK.with(|c| c.get())
}

pub fn set_start_of_week(w: u32) {
    START_OF_WEEK.with(|c| c.set(w));
}

pub fn day_of_period() -> i32 {
    DAY_OF_PERIOD.with(|c| c.get())
}

pub fn set_day_of_period(d: i32) {
    DAY_OF_PERIOD.with(|c| c.set(d));
}

fn date_err(msg: impl Into<String>) -> Error {
    Error::new(msg)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantum {
    Days,
    Weeks,
    Months,
    Quarters,
    Years,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateDuration {
    pub quantum: Quantum,
    pub length: i32,
}

impl DateDuration {
    pub fn new(quantum: Quantum, length: i32) -> DateDuration {
        DateDuration { quantum, length }
    }

    pub fn add(&self, d: Date) -> Date {
        match self.quantum {
            Quantum::Days => d.add_days(self.length),
            Quantum::Weeks => d.add_days(self.length * 7),
            Quantum::Months => d.add_months(self.length),
            Quantum::Quarters => d.add_months(self.length * 3),
            Quantum::Years => d.add_years(self.length),
        }
    }

    pub fn subtract(&self, d: Date) -> Date {
        DateDuration { quantum: self.quantum, length: -self.length }.add(d)
    }

    pub fn to_string(&self) -> String {
        let unit = match self.quantum {
            Quantum::Days => "day",
            Quantum::Weeks => "week",
            Quantum::Months => "month",
            Quantum::Quarters => "quarter",
            Quantum::Years => "year",
        };
        format!("{} {}{}", self.length, unit, if self.length > 1 { "s" } else { "" })
    }

    /// The period boundary on or before `date` for `skip`.
    pub fn find_nearest(date: Date, skip: Quantum) -> Date {
        let (y, m, _) = date.ymd();
        let mut result = match skip {
            Quantum::Years => Date::from_ymd(y, 1, 1).unwrap(),
            Quantum::Quarters => Date::from_ymd(y, (m - 1) / 3 * 3 + 1, 1).unwrap(),
            Quantum::Months => Date::from_ymd(y, m, 1).unwrap(),
            Quantum::Weeks => {
                let mut r = date;
                while r.weekday() != start_of_week() {
                    r = r.add_days(-1);
                }
                r
            }
            Quantum::Days => date,
        };
        let dop = day_of_period();
        if dop != 0 && skip != Quantum::Weeks && skip != Quantum::Days {
            result = result.add_days(dop);
            if result > date {
                result = match skip {
                    Quantum::Years => result.add_years(-1),
                    Quantum::Quarters => result.add_months(-3),
                    Quantum::Months => result.add_months(-1),
                    _ => result,
                };
            }
        }
        result
    }
}

/// A partial date (`2024`, `jan`, `2024/03/15`, `monday`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateSpecifier {
    pub year: Option<i32>,
    pub month: Option<u32>,
    pub day: Option<u32>,
    pub wday: Option<u32>,
}

impl DateSpecifier {
    pub fn from_date(d: Date, traits: Option<DateTraits>) -> DateSpecifier {
        let (y, m, day) = d.ymd();
        let t = traits.unwrap_or(DateTraits { has_year: true, has_month: true, has_day: true });
        DateSpecifier {
            year: t.has_year.then_some(y),
            month: t.has_month.then_some(m),
            day: t.has_day.then_some(day),
            wday: None,
        }
    }

    pub fn begin(&self) -> Result<Date> {
        let y = self.year.unwrap_or_else(|| current_date().year());
        checked_date(y, self.month.unwrap_or(1), self.day.unwrap_or(1)).map_err(date_err)
    }

    pub fn end(&self) -> Result<Date> {
        let b = self.begin()?;
        Ok(if self.day.is_some() || self.wday.is_some() {
            b.add_days(1)
        } else if self.month.is_some() {
            b.add_months(1)
        } else {
            b.add_years(1)
        })
    }

    pub fn has_year(&self) -> bool {
        self.year.is_some()
    }

    pub fn implied_duration(&self) -> Option<DateDuration> {
        if self.day.is_some() || self.wday.is_some() {
            Some(DateDuration::new(Quantum::Days, 1))
        } else if self.month.is_some() {
            Some(DateDuration::new(Quantum::Months, 1))
        } else if self.year.is_some() {
            Some(DateDuration::new(Quantum::Years, 1))
        } else {
            None
        }
    }

    pub fn to_string(&self) -> String {
        let mut out = String::new();
        if let Some(y) = self.year {
            out.push_str(&format!(" year {}", y));
        }
        if let Some(m) = self.month {
            out.push_str(&format!(" month {}", MONTH_ABBREV[m as usize - 1]));
        }
        if let Some(d) = self.day {
            out.push_str(&format!(" day {}", d));
        }
        if let Some(w) = self.wday {
            out.push_str(&format!(" wday {}", WEEKDAY_ABBREV[w as usize]));
        }
        out
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateRange {
    pub range_begin: Option<DateSpecifier>,
    pub range_end: Option<DateSpecifier>,
    pub end_inclusive: bool,
}

impl DateRange {
    pub fn begin(&self) -> Result<Option<Date>> {
        self.range_begin.map(|b| b.begin()).transpose()
    }

    pub fn to_string(&self) -> String {
        let mut out = String::new();
        if let Some(b) = &self.range_begin {
            out.push_str(&format!("from{}", b.to_string()));
        }
        if let Some(e) = &self.range_end {
            out.push_str(&format!(" to{}", e.to_string()));
        }
        out
    }

    pub fn end(&self) -> Result<Option<Date>> {
        match &self.range_end {
            Some(e) if self.end_inclusive => e.end().map(Some),
            Some(e) => e.begin().map(Some),
            None => Ok(None),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecOrRange {
    Spec(DateSpecifier),
    Range(DateRange),
}

impl SpecOrRange {
    pub fn begin(&self) -> Result<Option<Date>> {
        match self {
            SpecOrRange::Spec(s) => s.begin().map(Some),
            SpecOrRange::Range(r) => r.begin(),
        }
    }

    pub fn end(&self) -> Result<Option<Date>> {
        match self {
            SpecOrRange::Spec(s) => s.end().map(Some),
            SpecOrRange::Range(r) => r.end(),
        }
    }

    pub fn to_string(&self) -> String {
        match self {
            SpecOrRange::Spec(s) => format!("in{}", s.to_string()),
            SpecOrRange::Range(r) => r.to_string(),
        }
    }

    pub fn begin_has_year(&self) -> bool {
        match self {
            SpecOrRange::Spec(s) => s.has_year(),
            SpecOrRange::Range(r) => r.range_begin.is_some_and(|b| b.has_year()),
        }
    }
}

/// A parsed period expression (`monthly from 2024/01`, `last 3 months`, ...). Iteration
/// state (`start`, `finish`, `next`, `end_of_duration`) belongs to the report tickets.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DateInterval {
    pub range: Option<SpecOrRange>,
    pub start: Option<Date>,
    pub finish: Option<Date>,
    pub aligned: bool,
    pub next: Option<Date>,
    pub duration: Option<DateDuration>,
    pub end_of_duration: Option<Date>,
    pub since_specified: bool,
}

impl DateInterval {
    pub fn parse(text: &str) -> Result<DateInterval> {
        Parser { lexer: Lexer { chars: text.chars().collect(), pos: 0, cache: None } }.parse()
    }

    pub fn begin(&self) -> Option<Date> {
        self.start.or_else(|| self.range.and_then(|r| r.begin().ok().flatten()))
    }

    pub fn end(&self) -> Option<Date> {
        self.finish.or_else(|| self.range.and_then(|r| r.end().ok().flatten()))
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Unknown(String),
    Date(DateSpecifier),
    Int(u32),
    Slash,
    Dash,
    Dot,
    AMonth(u32),
    AWday(u32),
    Ago,
    Hence,
    Since,
    Until,
    In,
    This,
    Next,
    Last,
    Every,
    Today,
    Tomorrow,
    Yesterday,
    Year,
    Quarter,
    Month,
    Week,
    Day,
    Yearly,
    Quarterly,
    Bimonthly,
    Monthly,
    Biweekly,
    Weekly,
    Daily,
    Years,
    Quarters,
    Months,
    Weeks,
    Days,
    End,
}

impl Tok {
    fn text(&self) -> String {
        match self {
            Tok::Unknown(s) => s.clone(),
            Tok::Date(d) => d.to_string(),
            Tok::Int(i) => i.to_string(),
            Tok::Slash => "/".into(),
            Tok::Dash => "-".into(),
            Tok::Dot => ".".into(),
            Tok::AMonth(m) => MONTH_ABBREV[*m as usize - 1].into(),
            Tok::AWday(w) => WEEKDAY_ABBREV[*w as usize].into(),
            Tok::Ago => "ago".into(),
            Tok::Hence => "hence".into(),
            Tok::Since => "since".into(),
            Tok::Until => "until".into(),
            Tok::In => "in".into(),
            Tok::This => "this".into(),
            Tok::Next => "next".into(),
            Tok::Last => "last".into(),
            Tok::Every => "every".into(),
            Tok::Today => "today".into(),
            Tok::Tomorrow => "tomorrow".into(),
            Tok::Yesterday => "yesterday".into(),
            Tok::Year => "year".into(),
            Tok::Quarter => "quarter".into(),
            Tok::Month => "month".into(),
            Tok::Week => "week".into(),
            Tok::Day => "day".into(),
            Tok::Yearly => "yearly".into(),
            Tok::Quarterly => "quarterly".into(),
            Tok::Bimonthly => "bimonthly".into(),
            Tok::Monthly => "monthly".into(),
            Tok::Biweekly => "biweekly".into(),
            Tok::Weekly => "weekly".into(),
            Tok::Daily => "daily".into(),
            Tok::Years => "years".into(),
            Tok::Quarters => "quarters".into(),
            Tok::Months => "months".into(),
            Tok::Weeks => "weeks".into(),
            Tok::Days => "days".into(),
            Tok::End => "<EOF>".into(),
        }
    }

    fn kind_name(&self) -> &'static str {
        match self {
            Tok::Unknown(_) => "UNKNOWN",
            Tok::Date(_) => "TOK_DATE",
            Tok::Int(_) => "TOK_INT",
            Tok::Slash => "TOK_SLASH",
            Tok::Dash => "TOK_DASH",
            Tok::Dot => "TOK_DOT",
            Tok::AMonth(_) => "TOK_A_MONTH",
            Tok::AWday(_) => "TOK_A_WDAY",
            Tok::Ago => "TOK_AGO",
            Tok::Hence => "TOK_HENCE",
            Tok::Since => "TOK_SINCE",
            Tok::Until => "TOK_UNTIL",
            Tok::In => "TOK_IN",
            Tok::This => "TOK_THIS",
            Tok::Next => "TOK_NEXT",
            Tok::Last => "TOK_LAST",
            Tok::Every => "TOK_EVERY",
            Tok::Today => "TOK_TODAY",
            Tok::Tomorrow => "TOK_TOMORROW",
            Tok::Yesterday => "TOK_YESTERDAY",
            Tok::Year => "TOK_YEAR",
            Tok::Quarter => "TOK_QUARTER",
            Tok::Month => "TOK_MONTH",
            Tok::Week => "TOK_WEEK",
            Tok::Day => "TOK_DAY",
            Tok::Yearly => "TOK_YEARLY",
            Tok::Quarterly => "TOK_QUARTERLY",
            Tok::Bimonthly => "TOK_BIMONTHLY",
            Tok::Monthly => "TOK_MONTHLY",
            Tok::Biweekly => "TOK_BIWEEKLY",
            Tok::Weekly => "TOK_WEEKLY",
            Tok::Daily => "TOK_DAILY",
            Tok::Years => "TOK_YEARS",
            Tok::Quarters => "TOK_QUARTERS",
            Tok::Months => "TOK_MONTHS",
            Tok::Weeks => "TOK_WEEKS",
            Tok::Days => "TOK_DAYS",
            Tok::End => "END_REACHED",
        }
    }

    fn unexpected(&self) -> Error {
        match self {
            Tok::End => date_err("Unexpected end of expression"),
            t => date_err(format!("Unexpected date period token '{}'", t.text())),
        }
    }
}

fn month_of(s: &str) -> Option<u32> {
    const FULL: [&str; 12] = [
        "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november",
        "december",
    ];
    for i in 0..12 {
        if s == FULL[i] || s == MONTH_ABBREV[i].to_ascii_lowercase() || s == i.to_string() {
            return Some(i as u32 + 1);
        }
    }
    None
}

fn wday_of(s: &str) -> Option<u32> {
    const FULL: [&str; 7] = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
    (0..7).find(|&i| s == FULL[i] || s == WEEKDAY_ABBREV[i].to_ascii_lowercase() || s == i.to_string()).map(|i| i as u32)
}

/// The `period` command's token listing; stops at the first lexer error.
pub fn show_period_tokens(arg: &str, out: &mut String) -> Result<()> {
    let mut lexer = Lexer { chars: arg.chars().collect(), pos: 0, cache: None };
    out.push_str("--- Period expression tokens ---\n");
    loop {
        let tok = lexer.next_token()?;
        out.push_str(&format!("{}: {}\n", tok.kind_name(), tok.text()));
        if tok == Tok::End {
            return Ok(());
        }
    }
}

struct Lexer {
    chars: Vec<char>,
    pos: usize,
    cache: Option<Tok>,
}

impl Lexer {
    fn next_token(&mut self) -> Result<Tok> {
        if let Some(t) = self.cache.take() {
            return Ok(t);
        }
        while self.pos < self.chars.len() && self.chars[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
        let Some(&c) = self.chars.get(self.pos) else { return Ok(Tok::End) };
        match c {
            '/' => {
                self.pos += 1;
                return Ok(Tok::Slash);
            }
            '-' => {
                self.pos += 1;
                return Ok(Tok::Dash);
            }
            '.' => {
                self.pos += 1;
                return Ok(Tok::Dot);
            }
            _ => {}
        }
        if c.is_ascii_digit() {
            let mut i = self.pos;
            while i < self.chars.len() && !self.chars[i].is_ascii_whitespace() {
                i += 1;
            }
            let word: String = self.chars[self.pos..i].iter().collect();
            match parse_date_with_traits(&word) {
                Ok((d, traits)) => {
                    self.pos = i;
                    return Ok(Tok::Date(DateSpecifier::from_date(d, Some(traits))));
                }
                Err(e) => {
                    let is_date_error = e.starts_with("Invalid date");
                    if !is_date_error || word.contains(['/', '-', '.']) {
                        return Err(date_err(e));
                    }
                }
            }
        }
        let start = self.pos;
        let alnum = c.is_ascii_alphanumeric();
        while self.pos < self.chars.len() {
            let ch = self.chars[self.pos];
            if ch.is_ascii_whitespace() || ch.is_ascii_alphanumeric() != alnum {
                break;
            }
            self.pos += 1;
        }
        let term: String = self.chars[start..self.pos].iter().collect();
        if term.is_empty() {
            return Err(date_err(format!("Invalid char '{}'", c)));
        }
        let first = term.chars().next().unwrap();
        if first.is_ascii_digit() {
            return term
                .parse::<u16>()
                .map(|n| Tok::Int(n as u32))
                .map_err(|_| date_err("bad lexical cast: source type value could not be interpreted as target"));
        }
        if !first.is_ascii_alphabetic() {
            self.pos = start + 1;
            return Err(date_err(format!("Invalid char '{}'", first)));
        }
        let t = term.to_ascii_lowercase();
        if let Some(m) = month_of(&t) {
            return Ok(Tok::AMonth(m));
        }
        if let Some(w) = wday_of(&t) {
            return Ok(Tok::AWday(w));
        }
        Ok(match t.as_str() {
            "ago" => Tok::Ago,
            "hence" => Tok::Hence,
            "from" | "since" => Tok::Since,
            "to" | "until" => Tok::Until,
            "in" => Tok::In,
            "this" => Tok::This,
            "next" => Tok::Next,
            "last" => Tok::Last,
            "every" => Tok::Every,
            "today" => Tok::Today,
            "tomorrow" => Tok::Tomorrow,
            "yesterday" | "yday" => Tok::Yesterday,
            "year" => Tok::Year,
            "quarter" => Tok::Quarter,
            "month" => Tok::Month,
            "week" => Tok::Week,
            "day" => Tok::Day,
            "yearly" => Tok::Yearly,
            "quarterly" => Tok::Quarterly,
            "bimonthly" => Tok::Bimonthly,
            "monthly" => Tok::Monthly,
            "biweekly" => Tok::Biweekly,
            "weekly" => Tok::Weekly,
            "daily" => Tok::Daily,
            "years" => Tok::Years,
            "quarters" => Tok::Quarters,
            "months" => Tok::Months,
            "weeks" => Tok::Weeks,
            "days" => Tok::Days,
            _ => Tok::Unknown(t),
        })
    }

    /// The original marks an empty cache with the UNKNOWN kind, so a peeked unknown
    /// word is dropped rather than kept for the next `next_token`.
    fn peek_token(&mut self) -> Result<Tok> {
        if let Some(t) = &self.cache {
            return Ok(t.clone());
        }
        let t = self.next_token()?;
        if !matches!(t, Tok::Unknown(_)) {
            self.cache = Some(t.clone());
        }
        Ok(t)
    }
}

struct Parser {
    lexer: Lexer,
}

fn today() -> Date {
    current_date()
}

fn ym_spec(d: Date) -> DateSpecifier {
    DateSpecifier { year: Some(d.year()), month: Some(d.month()), day: None, wday: None }
}

impl Parser {
    fn determine_when(&mut self, tok: Tok, spec: &mut DateSpecifier) -> Result<()> {
        let today = today();
        match tok {
            Tok::Date(d) => *spec = d,
            Tok::Int(amount) => {
                let mut adjust = 0;
                let kind = self.lexer.peek_token()?;
                let unit = matches!(
                    kind,
                    Tok::Year | Tok::Years | Tok::Quarter | Tok::Quarters | Tok::Month | Tok::Months | Tok::Week | Tok::Weeks | Tok::Day | Tok::Days
                );
                if unit {
                    self.lexer.next_token()?;
                    match self.lexer.next_token()? {
                        Tok::Ago => adjust = -1,
                        Tok::Hence => adjust = 1,
                        t => return Err(t.unexpected()),
                    }
                }
                let n = amount as i32 * adjust;
                let when = match kind {
                    Tok::Year | Tok::Years => today.add_years(n),
                    Tok::Quarter | Tok::Quarters => today.add_months(n * 3),
                    Tok::Month | Tok::Months => today.add_months(n),
                    Tok::Week | Tok::Weeks => today.add_days(n * 7),
                    Tok::Day | Tok::Days => today.add_days(n),
                    _ => {
                        if amount > 31 {
                            spec.year = Some(amount as i32);
                        } else {
                            spec.day = Some(amount);
                        }
                        today
                    }
                };
                if adjust != 0 {
                    *spec = DateSpecifier::from_date(when, None);
                }
            }
            Tok::This | Tok::Next | Tok::Last => {
                let adjust = match tok {
                    Tok::Next => 1,
                    Tok::Last => -1,
                    _ => 0,
                };
                match self.lexer.next_token()? {
                    Tok::AMonth(m) => {
                        let temp = Date::from_ymd(today.year(), m, 1).unwrap().add_years(adjust);
                        *spec = ym_spec(temp);
                    }
                    Tok::AWday(_) => {
                        return Err(date_err("std::get: wrong index for variant"));
                    }
                    Tok::Year => {
                        let temp = today.add_years(adjust);
                        *spec = DateSpecifier { year: Some(temp.year()), ..DateSpecifier::default() };
                    }
                    Tok::Quarter => {
                        let mut base = DateDuration::find_nearest(today, Quantum::Quarters);
                        let temp = if adjust < 0 {
                            base.add_months(3 * adjust)
                        } else if adjust == 0 {
                            base.add_months(3)
                        } else {
                            base = base.add_months(3 * adjust);
                            base.add_months(3 * adjust)
                        };
                        *spec = DateSpecifier::from_date(if adjust < 0 { temp } else { base }, None);
                    }
                    Tok::Week => {
                        let mut base = DateDuration::find_nearest(today, Quantum::Weeks);
                        let temp = if adjust < 0 {
                            base.add_days(7 * adjust)
                        } else if adjust == 0 {
                            base.add_days(7)
                        } else {
                            base = base.add_days(7 * adjust);
                            base.add_days(7 * adjust)
                        };
                        *spec = DateSpecifier::from_date(if adjust < 0 { temp } else { base }, None);
                    }
                    Tok::Day => *spec = DateSpecifier::from_date(today.add_days(adjust), None),
                    _ => *spec = ym_spec(today.add_months(adjust)),
                }
            }
            Tok::AMonth(m) => {
                spec.month = Some(m);
                if let Tok::Int(y) = self.lexer.peek_token()? {
                    spec.year = Some(y as i32);
                }
            }
            Tok::AWday(w) => spec.wday = Some(w),
            Tok::Today => *spec = DateSpecifier::from_date(today, None),
            Tok::Tomorrow => *spec = DateSpecifier::from_date(today.add_days(1), None),
            Tok::Yesterday => *spec = DateSpecifier::from_date(today.add_days(-1), None),
            t => return Err(t.unexpected()),
        }
        Ok(())
    }

    fn handle_relative(
        &mut self,
        tok: Tok,
        since: &mut Option<DateSpecifier>,
        until: &mut Option<DateSpecifier>,
        inclusion: &mut Option<DateSpecifier>,
    ) -> Result<()> {
        let today = today();
        let mut adjust = match tok {
            Tok::Next => 1,
            Tok::Last => -1,
            _ => 0,
        };
        let next = self.lexer.next_token()?;
        match next {
            Tok::Int(amount) => {
                let mut base = today;
                let mut end = today;
                if adjust == 0 {
                    adjust = 1;
                }
                let n = amount as i32 * adjust;
                match self.lexer.next_token()? {
                    Tok::Years => base = base.add_years(n),
                    Tok::Quarters => base = base.add_months(n * 3),
                    Tok::Months => base = base.add_months(n),
                    Tok::Weeks => base = base.add_days(n * 7),
                    Tok::Days => base = base.add_days(n),
                    t => return Err(t.unexpected()),
                }
                if adjust >= 0 {
                    std::mem::swap(&mut base, &mut end);
                }
                *since = Some(DateSpecifier::from_date(base, None));
                *until = Some(DateSpecifier::from_date(end, None));
            }
            Tok::AMonth(_) => {
                let mut spec = DateSpecifier::default();
                self.determine_when(next, &mut spec)?;
                let temp = Date::from_ymd(today.year(), spec.month.unwrap(), 1).unwrap().add_years(adjust);
                *inclusion = Some(ym_spec(temp));
            }
            Tok::AWday(_) => {
                let mut spec = DateSpecifier::default();
                self.determine_when(next, &mut spec)?;
                let mut temp = DateDuration::find_nearest(today, Quantum::Weeks);
                while Some(temp.weekday()) != spec.wday {
                    temp = temp.add_days(1);
                }
                *inclusion = Some(DateSpecifier::from_date(temp.add_days(7 * adjust), None));
            }
            Tok::Year => {
                let temp = today.add_years(adjust);
                *inclusion = Some(DateSpecifier { year: Some(temp.year()), ..DateSpecifier::default() });
            }
            Tok::Quarter | Tok::Week => {
                let (q, step, unit) = if next == Tok::Quarter {
                    (Quantum::Quarters, 3, true)
                } else {
                    (Quantum::Weeks, 7, false)
                };
                let add = |d: Date, n: i32| if unit { d.add_months(n) } else { d.add_days(n) };
                let mut base = DateDuration::find_nearest(today, q);
                let temp = if adjust < 0 {
                    add(base, step * adjust)
                } else if adjust == 0 {
                    add(base, step)
                } else {
                    base = add(base, step * adjust);
                    add(base, step * adjust)
                };
                *since = Some(DateSpecifier::from_date(if adjust < 0 { temp } else { base }, None));
                *until = Some(DateSpecifier::from_date(if adjust < 0 { base } else { temp }, None));
            }
            Tok::Day => *inclusion = Some(DateSpecifier::from_date(today.add_days(adjust), None)),
            _ => *inclusion = Some(ym_spec(today.add_months(adjust))),
        }
        Ok(())
    }

    fn handle_every(&mut self) -> Result<DateDuration> {
        let tok = self.lexer.next_token()?;
        if let Tok::Int(q) = tok {
            let q = q as i32;
            return Ok(match self.lexer.next_token()? {
                Tok::Years => DateDuration::new(Quantum::Years, q),
                Tok::Quarters => DateDuration::new(Quantum::Quarters, q),
                Tok::Months => DateDuration::new(Quantum::Months, q),
                Tok::Weeks => DateDuration::new(Quantum::Weeks, q),
                Tok::Days => DateDuration::new(Quantum::Days, q),
                t => return Err(t.unexpected()),
            });
        }
        Ok(match tok {
            Tok::Year => DateDuration::new(Quantum::Years, 1),
            Tok::Quarter => DateDuration::new(Quantum::Quarters, 1),
            Tok::Month => DateDuration::new(Quantum::Months, 1),
            Tok::Week => DateDuration::new(Quantum::Weeks, 1),
            Tok::Day => DateDuration::new(Quantum::Days, 1),
            t => return Err(t.unexpected()),
        })
    }

    fn parse(mut self) -> Result<DateInterval> {
        let mut since: Option<DateSpecifier> = None;
        let mut until: Option<DateSpecifier> = None;
        let mut inclusion: Option<DateSpecifier> = None;
        let mut period = DateInterval::default();
        let mut end_inclusive = false;
        let today = today();
        loop {
            let tok = self.lexer.next_token()?;
            match tok {
                Tok::End => break,
                Tok::Date(_) | Tok::Int(_) | Tok::AMonth(_) | Tok::AWday(_) => {
                    let mut spec = inclusion.unwrap_or_default();
                    self.determine_when(tok, &mut spec)?;
                    inclusion = Some(spec);
                }
                Tok::Dash => {
                    if inclusion.is_some() {
                        since = inclusion.take();
                        let mut spec = DateSpecifier::default();
                        let t = self.lexer.next_token()?;
                        self.determine_when(t, &mut spec)?;
                        until = Some(spec);
                        end_inclusive = true;
                    } else {
                        return Err(tok.unexpected());
                    }
                }
                Tok::Since | Tok::Until | Tok::In => {
                    let slot = match tok {
                        Tok::Since => &mut since,
                        Tok::Until => &mut until,
                        _ => &mut inclusion,
                    };
                    if slot.is_some() {
                        return Err(tok.unexpected());
                    }
                    let mut spec = DateSpecifier::default();
                    let t = self.lexer.next_token()?;
                    self.determine_when(t, &mut spec)?;
                    *slot = Some(spec);
                }
                Tok::This | Tok::Next | Tok::Last => self.handle_relative(tok, &mut since, &mut until, &mut inclusion)?,
                Tok::Today => inclusion = Some(DateSpecifier::from_date(today, None)),
                Tok::Tomorrow => inclusion = Some(DateSpecifier::from_date(today.add_days(1), None)),
                Tok::Yesterday => inclusion = Some(DateSpecifier::from_date(today.add_days(-1), None)),
                Tok::Every => period.duration = Some(self.handle_every()?),
                Tok::Yearly => period.duration = Some(DateDuration::new(Quantum::Years, 1)),
                Tok::Quarterly => period.duration = Some(DateDuration::new(Quantum::Quarters, 1)),
                Tok::Bimonthly => period.duration = Some(DateDuration::new(Quantum::Months, 2)),
                Tok::Monthly => period.duration = Some(DateDuration::new(Quantum::Months, 1)),
                Tok::Biweekly => period.duration = Some(DateDuration::new(Quantum::Weeks, 2)),
                Tok::Weekly => period.duration = Some(DateDuration::new(Quantum::Weeks, 1)),
                Tok::Daily => period.duration = Some(DateDuration::new(Quantum::Days, 1)),
                t => return Err(t.unexpected()),
            }
        }
        if since.is_some() || until.is_some() {
            period.range = Some(SpecOrRange::Range(DateRange { range_begin: since, range_end: until, end_inclusive }));
            period.since_specified = since.is_some();
        } else if let Some(spec) = inclusion {
            period.range = Some(SpecOrRange::Spec(spec));
        }
        Ok(period)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datetime::{set_epoch, DateTime};

    #[test]
    fn periods() {
        set_epoch(Some(DateTime::from_date(Date::from_ymd(2025, 6, 1).unwrap())));
        let p = DateInterval::parse("monthly").unwrap();
        assert_eq!(p.duration, Some(DateDuration::new(Quantum::Months, 1)));
        assert_eq!(DateInterval::parse("foo bar").unwrap_err().msg, "Unexpected date period token 'foo'");
        let p = DateInterval::parse("2024/05/01").unwrap();
        assert_eq!(p.begin().unwrap().written(), "2024/05/01");
        let p = DateInterval::parse("from 2024/01 to 2024/03").unwrap();
        assert_eq!(p.end().unwrap().written(), "2024/03/01");
        set_epoch(None);
    }
}
