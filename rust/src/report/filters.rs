//! Posting filters that reorder, regroup or synthesize postings (`filters.cc`):
//! sorting, `--head`/`--tail`, `--collapse`/`--depth`, `--subtotal`, period grouping and
//! `--related`.

use std::collections::BTreeMap;

use crate::amount::Amount;
use crate::datetime::Date;
use crate::error::Result;
use crate::journal::item::ITEM_GENERATED;
use crate::journal::post::{POST_MUST_BALANCE, POST_VIRTUAL};
use crate::journal::account::ACCOUNT_TEMP;
use crate::journal::{Account, AccountId, ObjRef, Post, PostId, Xact, XactId, XactKind};
use crate::value::Value;

use super::chain::{Ctx, Handler, PostHandler};
use super::sort::SortOrder;
use super::{
    add_or_set_value, ACCOUNT_EXT_AUTO_VIRTUALIZE, ACCOUNT_EXT_HAS_NON_VIRTUALS, ACCOUNT_EXT_HAS_UNB_VIRTUALS,
    POST_EXT_COMPOUND, POST_EXT_DIRECT_AMT, POST_EXT_HANDLED, POST_EXT_RECEIVED,
};

/// A generated transaction (`temporaries_t::create_xact`).
pub(super) fn new_xact(cx: &mut Ctx, payee: String, date: Option<Date>) -> XactId {
    let mut xact = Xact::plain();
    xact.kind = XactKind::Plain { code: None, payee };
    xact.item.date = date;
    xact.item.flags |= ITEM_GENERATED;
    cx.journal.xacts.push(xact);
    cx.journal.xacts.len() - 1
}

/// A temporary child of the master account at depth 0 (`temporaries_t::create_account`).
pub(super) fn create_temp_account(cx: &mut Ctx, name: &str) -> AccountId {
    let master = cx.journal.master;
    let id = cx.journal.accounts.len();
    cx.journal.accounts.push(Account {
        parent: Some(master),
        name: name.to_string(),
        fullname: name.to_string(),
        depth: 0,
        flags: ACCOUNT_TEMP,
        ..Account::default()
    });
    cx.journal.accounts[master].children.insert(name.to_string(), id);
    id
}

/// A temporary account outside the account tree (`temps.create_account(name)` with no
/// parent), so balance reports never list it.
pub(super) fn create_detached_account(cx: &mut Ctx, name: &str) -> AccountId {
    let id = cx.journal.accounts.len();
    cx.journal.accounts.push(Account {
        parent: None,
        name: name.to_string(),
        fullname: name.to_string(),
        depth: 0,
        flags: ACCOUNT_TEMP,
        ..Account::default()
    });
    id
}

/// Where `handle_value` puts its date: the posting's own date or its value date.
pub(super) enum PostDate {
    None,
    Actual(Date),
    Value(Date),
}

/// `handle_value`: a generated posting carrying `value`, handed to `next`. `force_virtual`
/// is `Some(must_balance)` when the caller knows the posting is virtual; otherwise the
/// account's xdata decides.
pub(super) fn handle_value(
    cx: &mut Ctx,
    value: Value,
    account: AccountId,
    xid: XactId,
    date: PostDate,
    force_virtual: Option<bool>,
    next: &mut Handler,
) -> Result<()> {
    handle_value_with_total(cx, value, account, xid, date, force_virtual, Value::Null, false, true, next)
}

/// `handle_value` with its `total`, `direct_amount` and `bidir_link` arguments. The
/// posting always joins its account's postings; `bidir_link` also lists it in the
/// transaction.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_value_with_total(
    cx: &mut Ctx,
    value: Value,
    account: AccountId,
    xid: XactId,
    date: PostDate,
    force_virtual: Option<bool>,
    total: Value,
    direct_amount: bool,
    bidir_link: bool,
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
    cx.journal.accounts[account].posts.push(pid);
    if bidir_link {
        cx.journal.xacts[xid].posts.push(pid);
    }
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
        if !total.is_null() {
            x.total = total;
        }
        if direct_amount {
            x.flags |= POST_EXT_DIRECT_AMT;
        }
    });
    next.handle(cx, pid)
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
        let id = create_temp_account(cx, "<Total>");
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
