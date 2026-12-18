//! Postings generated from periodic transactions (`generate_posts`): `budget_posts`
//! (`--budget`, `--add-budget`, `--unbudgeted`, `budget`) and `forecast_posts`
//! (`--forecast`).

use crate::datetime::{current_date, Date};
use crate::error::{Error, Result};
use crate::journal::item::{ITEM_GENERATED, ITEM_TEMP};
use crate::journal::post::POST_CALCULATED;
use crate::journal::{AccountId, PostId, XactId};
use crate::options::{BUDGET_BUDGETED, BUDGET_UNBUDGETED, BUDGET_WRAP_VALUES};
use crate::times::{DateDuration, DateInterval, Quantum};
use crate::value::Value;

use super::chain::{eval_post, Ctx, Handler, PostHandler};
use super::filters::new_xact;
use super::{POST_EXT_COMPOUND, POST_EXT_VISITED};

/// Each posting of each periodic transaction with its own copy of the period
/// (`add_period_xacts`); a period without a duration is monthly.
fn period_posts(cx: &Ctx) -> Vec<(DateInterval, PostId)> {
    let j = &*cx.journal;
    let mut out = Vec::new();
    for &x in &j.period_xacts {
        let Some(data) = j.xacts[x].period() else { continue };
        for &p in &j.xacts[x].posts {
            let post = &j.posts[p];
            if !post.has_flags(ITEM_GENERATED) || post.has_flags(POST_CALCULATED) {
                let mut period = data.period.clone();
                if period.duration.is_none() {
                    period.duration = Some(DateDuration { quantum: Quantum::Months, length: 1 });
                }
                out.push((period, p));
            }
        }
    }
    out
}

/// `temporaries_t::copy_post`: a copy of `origin` in `xact`, listed in its account.
fn copy_post(cx: &mut Ctx, origin: PostId, xact: XactId) -> PostId {
    let mut post = cx.journal.posts[origin].clone();
    post.xact = Some(xact);
    post.item.flags |= ITEM_TEMP | ITEM_GENERATED;
    let account = post.account;
    let id = cx.journal.posts.len();
    cx.journal.posts.push(post);
    cx.journal.accounts[account].posts.push(id);
    cx.journal.xacts[xact].posts.push(id);
    id
}

pub struct BudgetPosts {
    pending: Vec<(DateInterval, PostId)>,
    flags: u8,
    terminus: Date,
    origin: Option<Date>,
    next: Handler,
}

impl BudgetPosts {
    pub fn new(cx: &Ctx, next: Handler) -> BudgetPosts {
        BudgetPosts {
            pending: period_posts(cx),
            flags: cx.report.budget_flags,
            terminus: cx.report.terminus.date(),
            origin: cx.report.origin,
            next,
        }
    }

    fn report_budget_items(&mut self, cx: &mut Ctx, date: Date) -> Result<()> {
        self.pending.retain(|(p, _)| !(p.finish.is_some() && p.start.is_none() && p.finish.is_some_and(|f| f < date)));
        if self.pending.is_empty() {
            return Ok(());
        }
        loop {
            let mut reported = false;
            for i in 0..self.pending.len() {
                let (period, post) = &mut self.pending[i];
                if period.finish.is_some() && period.start.is_none() {
                    continue;
                }
                let begin = match period.start {
                    Some(b) => b,
                    None => {
                        let range_begin = match &period.range {
                            Some(r) => r.begin()?,
                            None => None,
                        };
                        if !period.find_period(range_begin.or(self.origin).unwrap_or(date), false, true)? {
                            continue;
                        }
                        period.start.ok_or_else(|| Error::new("Failed to find period for periodic transaction"))?
                    }
                };
                if begin <= date && period.finish.is_none_or(|f| begin < f) {
                    let post = *post;
                    period.increment()?;
                    let xid = new_xact(cx, "Budget transaction".to_string(), Some(begin));
                    let temp = copy_post(cx, post, xid);
                    let amount = cx.journal.posts[temp].amount.as_ref().map(|a| a.negated());
                    cx.journal.posts[temp].amount = amount.clone();
                    if self.flags & BUDGET_WRAP_VALUES != 0 {
                        let budget = amount.map(Value::Amount).unwrap_or(Value::Null);
                        cx.report.with_post(temp, |x| {
                            x.compound_value = Value::Sequence(vec![Value::Integer(0), budget]);
                            x.flags |= POST_EXT_COMPOUND;
                        });
                    }
                    self.next.handle(cx, temp)?;
                    reported = true;
                }
            }
            if !reported {
                return Ok(());
            }
        }
    }

    fn budget_account(&self, cx: &Ctx, post: PostId) -> Option<AccountId> {
        for (_, template) in &self.pending {
            let target = cx.report.reported_account(cx.journal, *template);
            let mut acct = Some(cx.report.reported_account(cx.journal, post));
            while let Some(a) = acct {
                if a == target {
                    return Some(a);
                }
                acct = cx.journal.accounts[a].parent;
            }
        }
        None
    }
}

impl PostHandler for BudgetPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let in_budget = match self.budget_account(cx, post) {
            Some(a) => {
                if cx.report.reported_account(cx.journal, post) != a {
                    cx.report.set_reported_account(post, a);
                }
                true
            }
            None => false,
        };
        if in_budget && self.flags & BUDGET_BUDGETED != 0 {
            let date = cx.report.post_date(cx.journal, post);
            self.report_budget_items(cx, date)?;
            self.next.handle(cx, post)?;
        } else if !in_budget && self.flags & BUDGET_UNBUDGETED != 0 {
            if self.flags & BUDGET_WRAP_VALUES != 0 {
                let amount = cx.journal.posts[post].amount.clone().map(Value::Amount).unwrap_or(Value::Null);
                cx.report.with_post(post, |x| {
                    x.compound_value = Value::Sequence(vec![amount, Value::Null]);
                    x.flags |= POST_EXT_COMPOUND;
                });
            }
            self.next.handle(cx, post)?;
        }
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        if self.flags & BUDGET_BUDGETED != 0 {
            self.report_budget_items(cx, self.terminus)?;
        }
        self.next.flush(cx)
    }
}

pub struct ForecastPosts {
    pending: Vec<(DateInterval, PostId)>,
    forecast_years: usize,
    next: Handler,
}

impl ForecastPosts {
    /// Each period is moved to the one holding today; finished ones are dropped.
    pub fn new(cx: &Ctx, forecast_years: usize, next: Handler) -> Result<ForecastPosts> {
        let today = current_date();
        let mut pending = Vec::new();
        for (mut i, post) in period_posts(cx) {
            if i.start.is_none() {
                i.find_period(today, false, true)?;
            }
            if i.start.is_none() || i.finish.is_some_and(|f| today > f) {
                continue;
            }
            if i.next.is_none() {
                i.stabilize(Some(today), false)?;
            }
            while i.next.is_some_and(|n| n <= today) {
                i.increment()?;
            }
            pending.push((i, post));
        }
        Ok(ForecastPosts { pending, forecast_years, next })
    }
}

impl PostHandler for ForecastPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        self.next.handle(cx, post)
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        let last = current_date();
        while !self.pending.is_empty() {
            let mut least = 0;
            for i in 1..self.pending.len() {
                if self.pending[i].0.start < self.pending[least].0.start {
                    least = i;
                }
            }
            let earliest = self.pending[least].0.start.expect("pending forecast periods are started");
            let same_date: Vec<usize> = (0..self.pending.len()).filter(|&i| self.pending[i].0.start == Some(earliest)).collect();

            let days = earliest.days_since_epoch() as i64 - last.days_since_epoch() as i64;
            if earliest > last && days as usize > 365 * self.forecast_years {
                remove_indices(&mut self.pending, &same_date);
                continue;
            }

            let mut generated = Vec::new();
            for &i in &same_date {
                let xid = new_xact(cx, "Forecast transaction".to_string(), Some(earliest));
                let temp = copy_post(cx, self.pending[i].1, xid);
                self.next.handle(cx, temp)?;
                generated.push(temp);
            }

            let mut group_failed = false;
            if let Some(&fallback) = generated.last() {
                let check = generated.iter().rev().copied().find(|&p| cx.report.post_has(p, POST_EXT_VISITED)).unwrap_or(fallback);
                let pred = cx.report.value_expr("forecast-while")?;
                if !eval_post(cx, &pred, check)?.strip_annotations().to_boolean()? {
                    group_failed = true;
                    for &p in &generated {
                        if cx.report.has_post_xdata(p) {
                            cx.report.with_post(p, |x| x.flags &= !POST_EXT_VISITED);
                        }
                    }
                }
            }
            if group_failed {
                remove_indices(&mut self.pending, &same_date);
                continue;
            }

            let mut exhausted = Vec::new();
            for &i in &same_date {
                self.pending[i].0.increment()?;
                if self.pending[i].0.start.is_none() {
                    exhausted.push(i);
                }
            }
            remove_indices(&mut self.pending, &exhausted);
        }
        self.next.flush(cx)
    }
}

fn remove_indices<T>(v: &mut Vec<T>, sorted: &[usize]) {
    for &i in sorted.iter().rev() {
        v.remove(i);
    }
}
