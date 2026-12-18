//! Subtotaling filters (`filters.cc`): `--subtotal`, period grouping (`--period`,
//! `--monthly`, ...), `--dow` and `--by-payee`. Each turns the postings it collects into
//! one generated transaction per group, with one posting per account.

use std::collections::BTreeMap;

use crate::amount::Amount;
use crate::datetime::Date;
use crate::error::{Error, Result};
use crate::journal::post::{POST_CALCULATED, POST_MUST_BALANCE, POST_VIRTUAL};
use crate::journal::{AccountId, Post, PostId};
use crate::times::DateInterval;
use crate::value::Value;

use super::chain::{Ctx, Handler, PostHandler};
use super::filters::{create_detached_account, handle_value, new_xact, PostDate};
use super::{
    add_or_set_value, ACCOUNT_EXT_AUTO_VIRTUALIZE, ACCOUNT_EXT_HAS_NON_VIRTUALS, ACCOUNT_EXT_HAS_UNB_VIRTUALS,
    POST_EXT_COMPOUND,
};

pub(super) struct AcctValue {
    pub account: AccountId,
    pub value: Value,
    pub is_virtual: bool,
    pub must_balance: bool,
}

/// The accumulator of `subtotal_posts`: one value per account (virtual postings kept
/// apart), reported as one generated transaction.
#[derive(Default)]
pub struct Subtotals {
    pub(super) component_posts: Vec<PostId>,
    pub(super) values: BTreeMap<String, AcctValue>,
}

impl Subtotals {
    pub fn add(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        self.component_posts.push(post);
        let rep = cx.report;
        let amount = rep.post_amount_expr_value(cx.journal, post)?;
        let p = &cx.journal.posts[post];
        let compound = p.amount.clone().map(Value::Amount).unwrap_or(Value::Null);
        rep.with_post(post, |x| {
            x.compound_value = compound;
            x.flags |= POST_EXT_COMPOUND;
        });
        let account = rep.reported_account(cx.journal, post);
        let is_virtual = p.has_flags(POST_VIRTUAL);
        let must_balance = p.has_flags(POST_MUST_BALANCE);
        let mut key = cx.journal.fullname(account).to_string();
        if is_virtual {
            key.push('\x01');
        }
        match self.values.get_mut(&key) {
            Some(v) => add_or_set_value(&mut v.value, &amount)?,
            None => {
                self.values.insert(key, AcctValue { account, value: amount, is_virtual, must_balance });
            }
        }
        rep.with_account(account, |a| {
            a.flags |= ACCOUNT_EXT_AUTO_VIRTUALIZE;
            if !is_virtual {
                a.flags |= ACCOUNT_EXT_HAS_NON_VIRTUALS;
            } else if !must_balance {
                a.flags |= ACCOUNT_EXT_HAS_UNB_VIRTUALS;
            }
        });
        Ok(())
    }

    /// `subtotal_posts::report_subtotal`: dated from the interval when it has both ends,
    /// otherwise from the component postings. The payee is `spec_fmt` applied to the end
    /// date, or `- END`.
    pub fn report(
        &mut self,
        cx: &mut Ctx,
        spec_fmt: Option<&str>,
        interval: Option<&DateInterval>,
        next: &mut Handler,
    ) -> Result<()> {
        if self.component_posts.is_empty() {
            return Ok(());
        }
        let mut range_start = interval.and_then(|i| i.start);
        let mut range_finish = interval.and_then(|i| i.inclusive_end());
        if range_start.is_none() || range_finish.is_none() {
            for &p in &self.component_posts {
                let date = cx.report.post_date(cx.journal, p);
                let value_date = cx.report.post_value_date(cx.journal, p);
                if range_start.is_none_or(|s| date < s) {
                    range_start = Some(date);
                }
                if range_finish.is_none_or(|f| value_date > f) {
                    range_finish = Some(value_date);
                }
            }
        }
        self.component_posts.clear();
        let finish = range_finish.expect("a subtotal has an end");
        let payee = match spec_fmt {
            Some(f) => finish.format(f),
            None => format!("- {}", crate::datetime::printed_date(finish)),
        };
        let xid = new_xact(cx, payee, range_start);
        for (_, v) in std::mem::take(&mut self.values) {
            let force = if v.is_virtual { Some(v.must_balance) } else { None };
            handle_value(cx, v.value, v.account, xid, PostDate::Value(finish), force, next)?;
        }
        Ok(())
    }
}

/// `subtotal_posts` (`--subtotal`): everything as one transaction.
pub struct SubtotalPosts {
    pub subtotals: Subtotals,
    pub next: Handler,
}

impl PostHandler for SubtotalPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        self.subtotals.add(cx, post)
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.subtotals.report(cx, None, None, &mut self.next)?;
        self.next.flush(cx)
    }
}

/// `interval_posts` (`--period`, `--monthly`, ...): one subtotal per period. With
/// `--empty`, periods without postings get a zero posting to `<None>`.
pub struct IntervalPosts {
    pub interval: DateInterval,
    pub exact: bool,
    pub generate_empty: bool,
    pub align: bool,
    pub begin_of_report: Option<Date>,
    pub end_of_report: Option<Date>,
    pub next: Handler,
    all_posts: Vec<PostId>,
    subtotals: Subtotals,
    empty_account: Option<AccountId>,
}

impl IntervalPosts {
    pub fn new(interval: DateInterval, next: Handler) -> IntervalPosts {
        IntervalPosts {
            interval,
            exact: false,
            generate_empty: false,
            align: false,
            begin_of_report: None,
            end_of_report: None,
            next,
            all_posts: Vec::new(),
            subtotals: Subtotals::default(),
            empty_account: None,
        }
    }

    fn report_subtotal(&mut self, cx: &mut Ctx) -> Result<()> {
        let interval = if self.exact { None } else { Some(&self.interval) };
        self.subtotals.report(cx, None, interval, &mut self.next)
    }

    /// A zero posting to `<None>` for an empty period, subtotaled and reported.
    fn report_empty_period(&mut self, cx: &mut Ctx) -> Result<()> {
        let account = *self.empty_account.get_or_insert_with(|| create_detached_account(cx, "<None>"));
        let xid = new_xact(cx, String::new(), self.interval.inclusive_end());
        let mut post = Post::new(account);
        post.xact = Some(xid);
        post.item.flags |= POST_CALCULATED;
        post.amount = Some(Amount::from_i64(0));
        let pid = cx.journal.posts.len();
        cx.journal.posts.push(post);
        cx.journal.xacts[xid].posts.push(pid);
        cx.journal.accounts[account].posts.push(pid);
        self.subtotals.add(cx, pid)?;
        self.report_subtotal(cx)
    }
}

impl PostHandler for IntervalPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        if self.interval.duration.is_some() {
            self.all_posts.push(post);
        } else {
            let date = cx.report.post_date(cx.journal, post);
            if self.interval.find_period(date, self.align, true)? {
                self.next.handle(cx, post)?;
            }
        }
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        if self.interval.duration.is_none() {
            return self.next.flush(cx);
        }
        let mut posts = std::mem::take(&mut self.all_posts);
        posts.sort_by_key(|&p| cx.report.post_date(cx.journal, p));
        let has_begin = match self.interval.begin() {
            Some(b) => self.interval.find_period(b, self.align, true)?,
            None => false,
        };
        if !has_begin {
            if let Some(&first) = posts.first() {
                let first_date = cx.report.post_date(cx.journal, first);
                let anchor = match self.begin_of_report {
                    Some(b) if self.generate_empty && b < first_date => b,
                    _ => first_date,
                };
                if !self.interval.find_period(anchor, self.align, true)? {
                    return Err(Error::new("Failed to find period for interval report"));
                }
            }
        }
        let mut saw_posts = false;
        let mut i = 0;
        while i < posts.len() {
            let date = cx.report.post_date(cx.journal, posts[i]);
            if self.interval.within_period(date)? {
                self.subtotals.add(cx, posts[i])?;
                i += 1;
                saw_posts = true;
            } else {
                if saw_posts {
                    self.report_subtotal(cx)?;
                    saw_posts = false;
                } else if self.generate_empty {
                    self.report_empty_period(cx)?;
                }
                self.interval.increment()?;
                if self.interval.start.is_none() {
                    break;
                }
            }
        }
        if saw_posts {
            self.report_subtotal(cx)?;
        }
        if let (true, Some(end)) = (self.generate_empty, self.end_of_report) {
            self.interval.increment()?;
            while self.interval.start.is_some_and(|s| s < end) {
                self.report_empty_period(cx)?;
                self.interval.increment()?;
            }
        }
        self.subtotals.report(cx, None, None, &mut self.next)?;
        self.next.flush(cx)
    }
}

/// `day_of_week_posts` (`--dow`): one subtotal per weekday, Sunday first, named like
/// `Mondays`.
pub struct DayOfWeekPosts {
    days: [Vec<PostId>; 7],
    subtotals: Subtotals,
    next: Handler,
}

impl DayOfWeekPosts {
    pub fn new(next: Handler) -> DayOfWeekPosts {
        DayOfWeekPosts { days: Default::default(), subtotals: Subtotals::default(), next }
    }
}

impl PostHandler for DayOfWeekPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let day = cx.report.post_date(cx.journal, post).weekday() as usize;
        self.days[day].push(post);
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        for day in 0..7 {
            for p in std::mem::take(&mut self.days[day]) {
                self.subtotals.add(cx, p)?;
            }
            self.subtotals.report(cx, Some("%As"), None, &mut self.next)?;
        }
        self.subtotals.report(cx, None, None, &mut self.next)?;
        self.next.flush(cx)
    }
}

/// `by_payee_posts` (`--by-payee`): one subtotal per payee, in payee order, the payee
/// used as the date format of the generated transaction's payee.
pub struct ByPayeePosts {
    payees: BTreeMap<String, Subtotals>,
    next: Handler,
}

impl ByPayeePosts {
    pub fn new(next: Handler) -> ByPayeePosts {
        ByPayeePosts { payees: BTreeMap::new(), next }
    }
}

impl PostHandler for ByPayeePosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let payee = cx.journal.post_payee(post);
        self.payees.entry(payee).or_default().add(cx, post)
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        for (payee, mut subtotals) in std::mem::take(&mut self.payees) {
            subtotals.report(cx, Some(&payee), None, &mut self.next)?;
        }
        self.next.flush(cx)
    }
}
