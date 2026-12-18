//! `stats` (`report_statistics`, `account_t::xdata_t::details_t::update`): counts over
//! the postings that pass `--limit`.

use std::collections::BTreeSet;

use crate::datetime::{self, Date};
use crate::error::Result;
use crate::journal::item::State;
use crate::journal::PostId;

use super::chain::{Ctx, PostHandler};

#[derive(Default)]
pub struct ReportStatistics {
    posts_count: usize,
    posts_cleared_count: usize,
    posts_last_7_count: usize,
    posts_last_30_count: usize,
    posts_this_month_count: usize,
    earliest_post: Option<Date>,
    latest_post: Option<Date>,
    latest_past_post: Option<Date>,
    /// Paths ordered element by element, as the original's set of paths.
    filenames: BTreeSet<Vec<String>>,
    accounts_referenced: BTreeSet<String>,
    payees_referenced: BTreeSet<String>,
}

/// `ostream << double` with `precision(2)`: `%.2g`.
fn format_g2(x: f64) -> String {
    if x == 0.0 {
        return "0".to_string();
    }
    let sci = format!("{:.1e}", x);
    let (mantissa, exp) = sci.split_once('e').expect("exponent");
    let exp: i32 = exp.parse().expect("exponent digits");
    let trim = |s: &str| -> String {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s.to_string()
        }
    };
    if !(-4..2).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{}e{}{:02}", trim(mantissa), sign, exp.abs())
    } else {
        let decimals = (1 - exp).max(0) as usize;
        trim(&format!("{:.*}", decimals, x))
    }
}

impl PostHandler for ReportStatistics {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let j = &*cx.journal;
        let p = &j.posts[post];
        self.posts_count += 1;
        if let Some(pos) = &p.item.pos {
            self.filenames.insert(pos.pathname.split('/').map(str::to_string).collect());
        }
        let date = cx.report.post_date(j, post);
        let today = datetime::current_date();
        if date <= today {
            if date.year() == today.year() && date.month() == today.month() {
                self.posts_this_month_count += 1;
            }
            let age = today.days_since_epoch() - date.days_since_epoch();
            if age <= 30 {
                self.posts_last_30_count += 1;
            }
            if age <= 7 {
                self.posts_last_7_count += 1;
            }
            if self.latest_past_post.is_none_or(|d| date > d) {
                self.latest_past_post = Some(date);
            }
        }
        if self.earliest_post.is_none_or(|d| date < d) {
            self.earliest_post = Some(date);
        }
        if self.latest_post.is_none_or(|d| date > d) {
            self.latest_post = Some(date);
        }
        if j.post_state(post) == State::Cleared {
            self.posts_cleared_count += 1;
        }
        self.accounts_referenced.insert(j.fullname(p.account).to_string());
        self.payees_referenced.insert(j.post_payee(post));
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        let (Some(earliest), Some(latest)) = (self.earliest_post, self.latest_post) else { return Ok(()) };
        let out = &mut *cx.out;
        let period_days = (latest.days_since_epoch() - earliest.days_since_epoch()) as i64 + 1;
        out.push_str(&format!(
            "Time period: {} to {} ({} days)\n\n",
            datetime::printed_date(earliest),
            datetime::printed_date(latest),
            period_days
        ));
        out.push_str("  Files these postings came from:\n");
        for parts in &self.filenames {
            let path = parts.join("/");
            if !path.is_empty() {
                out.push_str(&format!("    {}\n", path));
            }
        }
        out.push('\n');
        out.push_str(&format!("  Unique payees:          {:>6}\n", self.payees_referenced.len()));
        out.push_str(&format!("  Unique accounts:        {:>6}\n", self.accounts_referenced.len()));
        out.push('\n');
        out.push_str(&format!(
            "  Number of postings:     {:>6} ({} per day)\n",
            self.posts_count,
            format_g2(self.posts_count as f64 / period_days as f64)
        ));
        out.push_str(&format!("  Uncleared postings:     {:>6}\n", self.posts_count - self.posts_cleared_count));
        out.push('\n');
        let last = self.latest_past_post.unwrap_or(latest);
        let since = datetime::current_date().days_since_epoch() - last.days_since_epoch();
        out.push_str(&format!("  Days since last post:   {:>6}\n", since));
        out.push_str(&format!("  Posts in last 7 days:   {:>6}\n", self.posts_last_7_count));
        out.push_str(&format!("  Posts in last 30 days:  {:>6}\n", self.posts_last_30_count));
        out.push_str(&format!("  Posts seen this month:  {:>6}\n", self.posts_this_month_count));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::format_g2;

    #[test]
    fn two_significant_digits() {
        assert_eq!(format_g2(13.0 / 46.0), "0.28");
        assert_eq!(format_g2(2.5), "2.5");
        assert_eq!(format_g2(13.0), "13");
        assert_eq!(format_g2(123.4), "1.2e+02");
        assert_eq!(format_g2(1.0), "1");
        assert_eq!(format_g2(0.0001234), "0.00012");
        assert_eq!(format_g2(0.00001234), "1.2e-05");
    }
}
