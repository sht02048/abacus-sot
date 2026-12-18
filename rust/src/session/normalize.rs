//! `report_t::normalize_options`: settles option interactions once the command is known.

use std::io::IsTerminal;

use crate::cli::msg;
use crate::commodity;
use crate::datetime;
use crate::error::{Error, Result};
use crate::pool;
use crate::times::{self, DateInterval};

use super::Session;

/// `boost::lexical_cast<long>`: an optional sign and digits, nothing else.
pub fn lexical_cast_long(s: &str) -> Result<i64> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return Err(Error::new(msg::BAD_LEXICAL_CAST));
    }
    s.parse::<i64>().map_err(|_| Error::new(msg::BAD_LEXICAL_CAST))
}

pub fn lexical_cast_int(s: &str) -> Result<i32> {
    i32::try_from(lexical_cast_long(s)?).map_err(|_| Error::new(msg::BAD_LEXICAL_CAST))
}

/// `std::stoi`: leading blanks, a sign and at least one digit; the rest is ignored.
fn stoi(s: &str) -> Result<i32> {
    let t = s.trim_start();
    let (sign, rest) = match t.strip_prefix('-') {
        Some(r) => (-1i64, r),
        None => (1, t.strip_prefix('+').unwrap_or(t)),
    };
    let n = rest.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 {
        return Err(Error::new(msg::STOI));
    }
    rest[..n]
        .parse::<i64>()
        .ok()
        .and_then(|v| i32::try_from(sign * v).ok())
        .ok_or_else(|| Error::new(msg::STOI))
}

pub fn day_of_week(s: &str) -> Option<u32> {
    const NAMES: [(&str, &str); 7] = [
        ("sun", "sunday"),
        ("mon", "monday"),
        ("tue", "tuesday"),
        ("wed", "wednesday"),
        ("thu", "thursday"),
        ("fri", "friday"),
        ("sat", "saturday"),
    ];
    NAMES.iter().enumerate().find_map(|(i, (a, b))| (s == *a || s == *b || s == i.to_string()).then_some(i as u32))
}

/// `--price-exp`: a count with an optional s/m/h/d/w unit (hours by default), in seconds.
fn parse_leeway_seconds(raw: &str) -> Result<i64> {
    let mut s = raw.trim().to_string();
    if s.is_empty() {
        return Err(Error::new(msg::price_exp_missing()));
    }
    let mut multiplier = 3600i64;
    let suffix = s.chars().last().unwrap();
    if !suffix.is_ascii_digit() {
        multiplier = match suffix.to_ascii_lowercase() {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            'd' => 86400,
            'w' => 604800,
            _ => return Err(Error::new(msg::price_exp_bad_unit(suffix))),
        };
        s.pop();
        s.truncate(s.trim_end().len());
    }
    let value = lexical_cast_long(&s).map_err(|_| Error::new(msg::price_exp_invalid(raw)))?;
    if value < 0 {
        return Err(Error::new(msg::price_exp_negative(raw)));
    }
    if value > i64::MAX / multiplier {
        return Err(Error::new(msg::price_exp_too_large(raw)));
    }
    Ok(value * multiplier)
}

/// Terminal width of stdin, asked from `stty` since only std is available.
pub fn stdin_columns() -> Option<i64> {
    if !std::io::stdin().is_terminal() {
        return None;
    }
    let out = std::process::Command::new("stty").arg("size").stdin(std::process::Stdio::inherit()).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let cols: i64 = text.split_whitespace().nth(1)?.parse().ok()?;
    (cols > 0).then_some(cols)
}

impl Session {
    pub fn normalize_options(&mut self, verb: &str) -> Result<()> {
        let stdout_tty = std::io::stdout().is_terminal();
        if !self.opts.handled("force-color") {
            if !self.opts.handled("no-color") && stdout_tty {
                self.option_on("color", Some("?normalize"), None)?;
            }
            if self.opts.handled("color") && !stdout_tty {
                self.opts.off("color");
            }
        } else {
            self.option_on("color", Some("?normalize"), None)?;
        }
        if !self.opts.handled("force-pager") && self.opts.handled("pager") && !stdout_tty {
            self.opts.off("pager");
        }
        if self.opts.handled("output") {
            if self.opts.handled("color") && !self.opts.handled("force-color") {
                self.opts.off("color");
            }
            if self.opts.handled("pager") && !self.opts.handled("force-pager") {
                self.opts.off("pager");
            }
        }

        self.journal.use_aux_date = self.opts.handled("aux-date") && !self.opts.handled("primary-date");
        pool::set_keep_base(self.opts.handled("base"));

        if self.opts.handled("price-exp") {
            self.quote_leeway = Some(parse_leeway_seconds(self.opts.value("price-exp"))?);
        }

        if self.opts.handled("decimal-places") {
            let places = lexical_cast_int(self.opts.value("decimal-places"))? as u16;
            for (_, c) in pool::commodities() {
                if c.precision() > places {
                    c.set_precision(places);
                }
                c.add_flags(commodity::STYLE_NO_MIGRATE);
            }
        }

        if self.opts.handled("date-format") {
            datetime::set_date_format(self.opts.str("date-format")?);
        }
        if self.opts.handled("datetime-format") {
            datetime::set_datetime_format(self.opts.str("datetime-format")?);
        }
        if self.opts.handled("start-of-week") {
            if let Some(w) = day_of_week(self.opts.str("start-of-week")?) {
                times::set_start_of_week(w);
            }
        }
        if self.opts.handled("period-shift") {
            times::set_day_of_period(stoi(self.opts.str("period-shift")?)?);
        }

        let mut meta_width: i64 = -1;
        if !self.opts.handled("prepend-format") && self.opts.handled("meta") {
            if !self.opts.handled("meta-width") {
                let meta = self.opts.str("meta")?.to_string();
                if let Some((tag, width)) = meta.split_once(':') {
                    self.option_on("meta-width", Some("?normalize"), Some(width))?;
                    self.option_on("meta", Some("?normalize"), Some(tag))?;
                }
            }
            let meta = self.opts.str("meta")?.to_string();
            if self.opts.handled("meta-width") {
                let w = self.opts.value("meta-width").to_string();
                let fmt = format!("%(justify(truncated(tag(\"{}\"), {} - 1), {}))", meta, w, w);
                self.option_on("prepend-format", Some("?normalize"), Some(&fmt))?;
                meta_width = lexical_cast_long(&w)?;
            } else {
                self.option_on("prepend-format", Some("?normalize"), Some(&format!("%(tag(\"{}\"))", meta)))?;
            }
        }

        if matches!(verb, "print" | "xact" | "dump") {
            self.option_on("related-all", Some("?normalize"), None)?;
        } else if verb == "equity" {
            self.option_on("equity", Some("?normalize"), None)?;
        }
        if !verb.starts_with(['b', 'r']) {
            self.option_on("base", Some("?normalize"), None)?;
        }

        if self.opts.handled("period") {
            self.normalize_period()?;
        }

        if self.opts.handled("amount-data") {
            let f = self.opts.value("plot-amount-format").to_string();
            self.option_on("format", Some("?normalize"), Some(&f))?;
            self.option_on("base", Some("?normalize"), None)?;
        } else if self.opts.handled("total-data") {
            let f = self.opts.value("plot-total-format").to_string();
            self.option_on("format", Some("?normalize"), Some(&f))?;
            self.option_on("base", Some("?normalize"), None)?;
        }

        if self.opts.handled("exchange") && self.opts.str("exchange")?.contains('=') {
            let spec = self.opts.str("exchange")?.to_string();
            for token in spec.split(',') {
                let target = token.split_once(':').map_or(token, |(_, t)| t);
                let name = target.strip_suffix('!').unwrap_or(target);
                pool::parse_price_expression(name, true, Some(self.report.terminus))?;
            }
        }

        if self.opts.handled("no-revalued") {
            self.opts.off("revalued");
        }

        if self.opts.handled("percent") {
            commodity::set_decimal_comma_by_default(false);
            if self.opts.handled("market") {
                self.option_on("total", Some("?normalize"), Some(crate::options::formats::PERCENT_MARKET_TOTAL))?;
            }
        }

        if self.opts.handled("immediate") && self.opts.handled("market") {
            self.option_on("amount", Some("?normalize"), Some("market(amount_expr, value_date, exchange)"))?;
        }

        if self.opts.handled("round") {
            if self.opts.handled("market") {
                if !self.opts.handled("immediate") {
                    self.option_on("amount", Some("?normalize"), Some("market(amount_expr, today, exchange)"))?;
                }
                self.option_on("amount", Some("?normalize_round"), Some("roundto_commodity(amount_expr)"))?;
            } else {
                self.option_on("amount", Some("?normalize_round"), Some("roundto_commodity(amount_expr)"))?;
                self.option_on("total", Some("?normalize_round"), Some("roundto_commodity(total_expr)"))?;
            }
        }

        if self.opts.handled("gain") && self.opts.handled("gain-since") {
            let d = self.report.gain_from.map(|t| t.date().format("%Y-%m-%d")).unwrap_or_default();
            self.opts.expr_mut("amount").set_base_expr(&format!(
                "(amount, date < [{}] ? market(amount, [{}], exchange) : cost)",
                d, d
            ));
        }

        self.normalize_columns(meta_width)
    }

    fn normalize_columns(&mut self, meta_width: i64) -> Result<()> {
        let mut cols = if self.opts.handled("columns") {
            lexical_cast_long(self.opts.value("columns"))?
        } else if let Ok(c) = std::env::var("COLUMNS") {
            lexical_cast_long(&c)?
        } else {
            stdin_columns().unwrap_or(80)
        };
        if meta_width > 0 {
            cols -= meta_width;
        }
        if cols <= 0 {
            return Ok(());
        }
        let o = &self.opts;
        let width = |name: &str| -> Result<Option<i64>> {
            if o.handled(name) {
                Ok(Some(lexical_cast_long(o.str(name)?)?))
            } else {
                Ok(None)
            }
        };
        let date_width = width("date-width")?
            .unwrap_or(datetime::printed_date(datetime::current_date()).len() as i64);
        let mut payee_width = match width("payee-width")? {
            Some(w) => w,
            None if o.handled("period") => date_width + 3,
            None => (cols as f64 * 0.263157) as i64,
        };
        let mut account_width = width("account-width")?.unwrap_or((cols as f64 * 0.302631) as i64);
        let amount_width = width("amount-width")?.unwrap_or((cols as f64 * 0.157894) as i64);
        let total_width = width("total-width")?.unwrap_or(amount_width);

        if ["date-width", "payee-width", "account-width", "amount-width", "total-width"].iter().all(|n| !o.handled(n))
        {
            let dc = if o.handled("dc") { 1 + amount_width } else { 0 };
            let mut total = 4 + date_width + payee_width + account_width + amount_width + total_width + dc;
            while total > cols && account_width > 5 && payee_width > 5 {
                if total > cols {
                    account_width -= 1;
                    total -= 1;
                    if total > cols {
                        account_width -= 1;
                        total -= 1;
                    }
                }
                if total > cols {
                    payee_width -= 1;
                    total -= 1;
                }
            }
        }

        for (name, v) in [
            ("meta-width", 0),
            ("prepend-width", 0),
            ("date-width", date_width),
            ("payee-width", payee_width),
            ("account-width", account_width),
            ("amount-width", amount_width),
            ("total-width", total_width),
        ] {
            if !self.opts.handled(name) {
                self.opts.set_value(name, &v.to_string());
            }
        }
        Ok(())
    }

    /// A `--period` with a begin or end limits the report; without a duration it is dropped.
    pub(crate) fn normalize_period(&mut self) -> Result<()> {
        let interval = DateInterval::parse(self.opts.str("period")?)?;
        let begin = interval.begin();
        let end = interval.end();
        if let Some(b) = begin {
            if !self.opts.handled("begin") {
                self.option_on("limit", Some("?normalize"), Some(&format!("date>=[{}]", b.format("%Y-%m-%d"))))?;
                if self.report.origin.is_none_or(|o| b < o) {
                    self.report.origin = Some(b);
                }
            }
        }
        if let Some(e) = end {
            if !self.opts.handled("end") {
                self.option_on("limit", Some("?normalize"), Some(&format!("date<[{}]", e.format("%Y-%m-%d"))))?;
            }
        }
        if interval.duration.is_none() {
            self.opts.off("period");
        } else if !self.opts.handled("sort-all") {
            self.option_on("sort-xacts", Some("?normalize"), None)?;
        }
        Ok(())
    }
}
