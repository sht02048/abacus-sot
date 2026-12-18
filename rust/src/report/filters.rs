//! Posting filters that reorder, regroup or synthesize postings (`filters.cc`):
//! sorting, `--head`/`--tail`, `--collapse`/`--depth`, `--subtotal`, period grouping and
//! `--related`.

use std::collections::BTreeMap;

use crate::amount::Amount;
use crate::datetime::Date;
use crate::error::{Error, Result};
use crate::journal::item::ITEM_GENERATED;
use crate::journal::post::{POST_MUST_BALANCE, POST_VIRTUAL};
use crate::journal::account::ACCOUNT_TEMP;
use crate::journal::{Account, AccountId, ObjRef, Post, PostId, Xact, XactId, XactKind};
use crate::times::DateInterval;
use crate::value::Value;

use super::chain::{Ctx, Handler, PostHandler};
use super::sort::SortOrder;
use super::{
    add_or_set_value, ACCOUNT_EXT_AUTO_VIRTUALIZE, ACCOUNT_EXT_HAS_NON_VIRTUALS, ACCOUNT_EXT_HAS_UNB_VIRTUALS,
    POST_EXT_COMPOUND, POST_EXT_HANDLED, POST_EXT_RECEIVED,
};

/// A generated transaction (`temporaries_t::create_xact`).
fn new_xact(cx: &mut Ctx, payee: String, date: Option<Date>) -> XactId {
    let mut xact = Xact::plain();
    xact.kind = XactKind::Plain { code: None, payee };
    xact.item.date = date;
    xact.item.flags |= ITEM_GENERATED;
    cx.journal.xacts.push(xact);
    cx.journal.xacts.len() - 1
}

/// Where `handle_value` puts its date: the posting's own date or its value date.
enum PostDate {
    None,
    Actual(Date),
    Value(Date),
}

/// `handle_value`: a generated posting carrying `value`, handed to `next`. `force_virtual`
/// is `Some(must_balance)` when the caller knows the posting is virtual; otherwise the
/// account's xdata decides.
fn handle_value(
    cx: &mut Ctx,
    value: Value,
    account: AccountId,
    xid: XactId,
    date: PostDate,
    force_virtual: Option<bool>,
    next: &mut Handler,
) -> Result<()> {
    let mut post = Post::new(account);
    post.xact = Some(xid);
    post.item.flags |= ITEM_GENERATED;
    let virtual_flags = match force_virtual {
        Some(true) => POST_VIRTUAL | POST_MUST_BALANCE,
        Some(false) => POST_VIRTUAL,
        None => {
            let ax = cx.report.account(account);
            if ax.flags & ACCOUNT_EXT_AUTO_VIRTUALIZE != 0 && ax.flags & ACCOUNT_EXT_HAS_NON_VIRTUALS == 0 {
                if ax.flags & ACCOUNT_EXT_HAS_UNB_VIRTUALS == 0 {
                    POST_VIRTUAL | POST_MUST_BALANCE
                } else {
                    POST_VIRTUAL
                }
            } else {
                0
            }
        }
    };
    post.item.flags |= virtual_flags;
    let compound = match value {
        Value::Integer(i) => {
            post.amount = Some(Amount::from_i64(i));
            None
        }
        Value::Bool(b) => {
            post.amount = Some(Amount::from_i64(b as i64));
            None
        }
        Value::Amount(a) => {
            post.amount = Some(a);
            None
        }
        Value::Balance(_) | Value::Sequence(_) => Some(value),
        _ => None,
    };
    let pid = cx.journal.posts.len();
    cx.journal.posts.push(post);
    cx.journal.xacts[xid].posts.push(pid);
    cx.report.with_post(pid, |x| {
        match date {
            PostDate::Actual(d) => x.date = Some(d),
            PostDate::Value(d) => x.value_date = Some(d),
            PostDate::None => {}
        }
        if let Some(c) = compound {
            x.compound_value = c;
            x.flags |= POST_EXT_COMPOUND;
        }
    });
    next.handle(cx, pid)
}

struct AcctValue {
    account: AccountId,
    value: Value,
    is_virtual: bool,
    must_balance: bool,
}

/// The accumulator of `subtotal_posts`: one value per account (virtual postings kept
/// apart), reported as one generated transaction.
#[derive(Default)]
pub struct Subtotals {
    component_posts: Vec<PostId>,
    values: BTreeMap<String, AcctValue>,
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
        let account = p.account;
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
    /// otherwise from the component postings.
    pub fn report(&mut self, cx: &mut Ctx, interval: Option<&DateInterval>, next: &mut Handler) -> Result<()> {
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
        let xid = new_xact(cx, format!("- {}", crate::datetime::printed_date(finish)), range_start);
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
        self.subtotals.report(cx, None, &mut self.next)?;
        self.next.flush(cx)
    }
}

/// `interval_posts` (`--period`, `--monthly`, ...): one subtotal per period.
pub struct IntervalPosts {
    pub interval: DateInterval,
    pub all_posts: Vec<PostId>,
    pub subtotals: Subtotals,
    pub next: Handler,
}

impl PostHandler for IntervalPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        if self.interval.duration.is_some() {
            self.all_posts.push(post);
        } else {
            let date = cx.report.post_date(cx.journal, post);
            if self.interval.find_period(date, false, true)? {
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
            Some(b) => self.interval.find_period(b, false, true)?,
            None => false,
        };
        if !has_begin {
            if let Some(&first) = posts.first() {
                let anchor = cx.report.post_date(cx.journal, first);
                if !self.interval.find_period(anchor, false, true)? {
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
                    self.subtotals.report(cx, Some(&self.interval), &mut self.next)?;
                    saw_posts = false;
                }
                self.interval.increment()?;
                if self.interval.start.is_none() {
                    break;
                }
            }
        }
        if saw_posts {
            self.subtotals.report(cx, Some(&self.interval), &mut self.next)?;
        }
        self.next.flush(cx)
    }
}

/// `collapse_posts` (`--collapse`, `--depth N`): each transaction's postings become one
/// `<Total>` posting, or one per account cut at depth N.
pub struct CollapsePosts {
    pub depth: usize,
    pub only_if_zero: bool,
    pub next: Handler,
    subtotal: Value,
    count: usize,
    component_posts: Vec<PostId>,
    totals: BTreeMap<AccountId, Value>,
    last_xact: Option<XactId>,
    last_post: Option<PostId>,
    total_account: Option<AccountId>,
}

impl CollapsePosts {
    pub fn new(depth: usize, only_if_zero: bool, next: Handler) -> CollapsePosts {
        CollapsePosts {
            depth,
            only_if_zero,
            next,
            subtotal: Value::Null,
            count: 0,
            component_posts: Vec::new(),
            totals: BTreeMap::new(),
            last_xact: None,
            last_post: None,
            total_account: None,
        }
    }

    /// The `<Total>` account: a temporary child of the master account at depth 0.
    fn total_account(&mut self, cx: &mut Ctx) -> AccountId {
        if let Some(a) = self.total_account {
            return a;
        }
        let master = cx.journal.master;
        let id = cx.journal.accounts.len();
        cx.journal.accounts.push(Account {
            parent: Some(master),
            name: "<Total>".to_string(),
            fullname: "<Total>".to_string(),
            depth: 0,
            flags: ACCOUNT_TEMP,
            ..Account::default()
        });
        cx.journal.accounts[master].children.insert("<Total>".to_string(), id);
        self.total_account = Some(id);
        id
    }

    fn totals_account(&mut self, cx: &mut Ctx, account: AccountId) -> AccountId {
        if self.depth == 0 {
            return self.total_account(cx);
        }
        let mut a = account;
        while cx.journal.accounts[a].depth > self.depth {
            match cx.journal.accounts[a].parent {
                Some(p) => a = p,
                None => break,
            }
        }
        a
    }

    fn passes(cx: &Ctx, option: &str, post: PostId) -> Result<bool> {
        if !cx.report.handled(option) {
            return Ok(true);
        }
        let pred = cx.report.value_expr(option)?;
        let mut env = cx.report.env(cx.journal);
        env.push_obj(ObjRef::Post(post));
        pred.calc(&mut env)?.strip_annotations().to_boolean()
    }

    fn report_subtotal(&mut self, cx: &mut Ctx) -> Result<()> {
        if self.count == 0 {
            return Ok(());
        }
        let mut displayed = 0;
        for &p in &self.component_posts {
            if Self::passes(cx, "only", p)? && Self::passes(cx, "display", p)? {
                displayed += 1;
            }
        }
        if self.only_if_zero && !self.subtotal.is_zero() {
            for p in self.component_posts.clone() {
                self.next.handle(cx, p)?;
            }
        } else if !self.only_if_zero && self.depth == 0 && displayed == 1 {
            let last = self.last_post.expect("a collapsed transaction has postings");
            self.next.handle(cx, last)?;
        } else if !self.only_if_zero {
            let last_xact = self.last_xact.expect("a collapsed transaction has a transaction");
            let payee = cx.journal.xacts[last_xact].payee().to_string();
            if self.depth > 0 && cx.journal.use_aux_date {
                let mut grouped: BTreeMap<(Date, AccountId), Value> = BTreeMap::new();
                for p in self.component_posts.clone() {
                    let acct = self.totals_account(cx, cx.journal.posts[p].account);
                    let d = cx.report.post_date(cx.journal, p);
                    let v = cx.report.post_amount_expr_value(cx.journal, p)?;
                    add_or_set_value(grouped.entry((d, acct)).or_default(), &v)?;
                }
                for ((d, acct), v) in grouped {
                    let xid = new_xact(cx, payee.clone(), Some(d));
                    handle_value(cx, v, acct, xid, PostDate::Actual(d), None, &mut self.next)?;
                }
            } else {
                let mut earliest: Option<Date> = None;
                let mut latest: Option<Date> = None;
                for &p in &self.component_posts {
                    let date = cx.report.post_date(cx.journal, p);
                    let value_date = cx.report.post_value_date(cx.journal, p);
                    if earliest.is_none_or(|e| date < e) {
                        earliest = Some(date);
                    }
                    if latest.is_none_or(|l| value_date > l) {
                        latest = Some(value_date);
                    }
                }
                let date = earliest.or(cx.journal.xacts[last_xact].item.date);
                let xid = new_xact(cx, payee, date);
                for (acct, v) in std::mem::take(&mut self.totals) {
                    let d = latest.map_or(PostDate::None, PostDate::Value);
                    handle_value(cx, v, acct, xid, d, None, &mut self.next)?;
                }
            }
        }
        self.totals.clear();
        self.component_posts.clear();
        self.last_xact = None;
        self.last_post = None;
        self.subtotal = Value::Null;
        self.count = 0;
        Ok(())
    }
}

impl PostHandler for CollapsePosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let xact = cx.journal.posts[post].xact;
        if self.last_xact != xact && self.count > 0 {
            self.report_subtotal(cx)?;
        }
        let v = cx.report.post_amount_expr_value(cx.journal, post)?;
        add_or_set_value(&mut self.subtotal, &v)?;
        let acct = self.totals_account(cx, cx.journal.posts[post].account);
        add_or_set_value(self.totals.entry(acct).or_default(), &v)?;
        self.component_posts.push(post);
        self.last_xact = xact;
        self.last_post = Some(post);
        self.count += 1;
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.report_subtotal(cx)?;
        self.next.flush(cx)
    }
}

/// `truncate_xacts` (`--head`, `--tail`): keeps the first/last N transactions' postings;
/// negative counts skip instead.
pub struct TruncateXacts {
    head: i64,
    tail: i64,
    completed: bool,
    xacts_seen: i64,
    last_xact: Option<Option<XactId>>,
    posts: Vec<PostId>,
    next: Handler,
}

impl TruncateXacts {
    pub fn new(head: i64, tail: i64, next: Handler) -> TruncateXacts {
        TruncateXacts { head, tail, completed: false, xacts_seen: 0, last_xact: None, posts: Vec::new(), next }
    }
}

impl PostHandler for TruncateXacts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        if self.completed {
            return Ok(());
        }
        let xact = cx.journal.posts[post].xact;
        if self.last_xact != Some(xact) {
            if self.last_xact.is_some() {
                self.xacts_seen += 1;
            }
            self.last_xact = Some(xact);
        }
        if self.tail == 0 && self.head > 0 && self.xacts_seen >= self.head {
            self.flush(cx)?;
            self.completed = true;
            return Ok(());
        }
        self.posts.push(post);
        Ok(())
    }

    /// Like the original, an empty list does not flush the handlers downstream.
    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        if self.posts.is_empty() {
            return Ok(());
        }
        let posts: Vec<(PostId, Option<XactId>)> =
            std::mem::take(&mut self.posts).into_iter().map(|p| (p, cx.journal.posts[p].xact)).collect();
        let mut l = 0;
        let mut x = posts[0].1;
        for &(_, px) in &posts {
            if px != x {
                l += 1;
                x = px;
            }
        }
        l += 1;
        let mut x = posts[0].1;
        let mut i = 0;
        for (p, px) in posts {
            if px != x {
                x = px;
                i += 1;
            }
            let mut print = false;
            if self.head != 0 {
                print = (self.head > 0 && i < self.head) || (self.head < 0 && i >= -self.head);
            }
            if !print && self.tail != 0 {
                print = (self.tail > 0 && l - i <= self.tail) || (self.tail < 0 && l - i > -self.tail);
            }
            if print {
                self.next.handle(cx, p)?;
            }
        }
        self.next.flush(cx)
    }
}

/// `sort_posts` (`--sort`): holds every posting until flush, then passes them on sorted.
pub struct SortPosts {
    order: SortOrder<PostId>,
    posts: Vec<PostId>,
    next: Handler,
}

impl SortPosts {
    /// Parses the sort expression now, so a bad one fails before any output.
    pub fn new(expr: &str, next: Handler) -> Result<SortPosts> {
        Ok(SortPosts { order: SortOrder::new(expr)?, posts: Vec::new(), next })
    }

    fn post_accumulated_posts(&mut self, cx: &mut Ctx) -> Result<()> {
        let mut posts = std::mem::take(&mut self.posts);
        self.order.sort_posts(cx, &mut posts)?;
        self.order.clear();
        for p in posts {
            self.next.handle(cx, p)?;
        }
        Ok(())
    }
}

impl PostHandler for SortPosts {
    fn handle(&mut self, _cx: &mut Ctx, post: PostId) -> Result<()> {
        self.posts.push(post);
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.post_accumulated_posts(cx)?;
        self.next.flush(cx)
    }
}

/// `sort_xacts` (`--sort-xacts`): sorts the postings within each transaction.
pub struct SortXacts {
    sorter: SortPosts,
    last_xact: Option<Option<XactId>>,
}

impl SortXacts {
    pub fn new(expr: &str, next: Handler) -> Result<SortXacts> {
        Ok(SortXacts { sorter: SortPosts::new(expr, next)?, last_xact: None })
    }
}

impl PostHandler for SortXacts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let xact = cx.journal.posts[post].xact;
        if self.last_xact.is_some_and(|l| l != xact) {
            self.sorter.post_accumulated_posts(cx)?;
        }
        self.sorter.handle(cx, post)?;
        self.last_xact = Some(xact);
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.sorter.flush(cx)
    }
}

/// `related_posts` (`--related`, `--related-all`): the other postings of each matched
/// posting's transaction (and the matched ones too with `also_matching`).
pub struct RelatedPosts {
    also_matching: bool,
    posts: Vec<PostId>,
    next: Handler,
}

impl RelatedPosts {
    pub fn new(also_matching: bool, next: Handler) -> RelatedPosts {
        RelatedPosts { also_matching, posts: Vec::new(), next }
    }
}

impl PostHandler for RelatedPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        cx.report.with_post(post, |x| x.flags |= POST_EXT_RECEIVED);
        self.posts.push(post);
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        for p in std::mem::take(&mut self.posts) {
            let Some(xid) = cx.journal.posts[p].xact else { continue };
            for r in cx.journal.xacts[xid].posts.clone() {
                let flags = cx.report.post(r).flags;
                if flags & POST_EXT_HANDLED == 0 && (flags & POST_EXT_RECEIVED == 0 || self.also_matching) {
                    cx.report.with_post(r, |x| x.flags |= POST_EXT_HANDLED);
                    self.next.handle(cx, r)?;
                }
            }
        }
        self.next.flush(cx)
    }
}
