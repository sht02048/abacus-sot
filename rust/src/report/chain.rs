//! The posting pipeline (`chain.cc`, `filters.cc`): handlers wrap one another and each
//! passes postings on to the next, ending in an output handler.
//!
//! Only the filters the formatting tickets need exist so far: the `--limit` filter,
//! period grouping (`--monthly`, ...), running totals and the zero-amount display filter.

use std::collections::BTreeMap;

use crate::error::{add_error_context, Result};
use crate::journal::item::ITEM_GENERATED;
use crate::journal::post::{POST_MUST_BALANCE, POST_VIRTUAL};
use crate::journal::xact::item_context;
use crate::journal::{AccountId, Journal, ObjRef, Post, PostId, Xact, XactId, XactKind};
use crate::times::DateInterval;
use crate::value::Value;

use super::{
    add_or_set_value, Report, ACCOUNT_EXT_AUTO_VIRTUALIZE, ACCOUNT_EXT_HAS_NON_VIRTUALS, ACCOUNT_EXT_HAS_UNB_VIRTUALS,
    ACCOUNT_EXT_VISITED, POST_EXT_COMPOUND, POST_EXT_DISPLAY_TOTAL_CACHED, POST_EXT_MATCHES, POST_EXT_VISITED,
};

/// What every handler works with: the journal (generated postings are added to its
/// arenas), the report state and the output buffer.
pub struct Ctx<'a> {
    pub journal: &'a mut Journal,
    pub report: &'a Report<'a>,
    pub out: &'a mut String,
}

pub trait PostHandler {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()>;
    fn flush(&mut self, _cx: &mut Ctx) -> Result<()> {
        Ok(())
    }
}

pub type Handler = Box<dyn PostHandler>;

/// Evaluates `expr` for one posting.
fn eval_post(cx: &Ctx, expr: &crate::expr::Expr, post: PostId) -> Result<Value> {
    let mut env = cx.report.env(cx.journal);
    env.push_obj(ObjRef::Post(post));
    expr.calc(&mut env)
}

/// `filter_posts`: passes on the postings for which the option's predicate holds.
pub struct FilterPosts {
    option: &'static str,
    next: Handler,
}

impl PostHandler for FilterPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let pred = cx.report.value_expr(self.option)?;
        if eval_post(cx, &pred, post)?.strip_annotations().to_boolean()? {
            cx.report.with_post(post, |x| x.flags |= POST_EXT_MATCHES);
            self.next.handle(cx, post)?;
        }
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.next.flush(cx)
    }
}

/// `calc_posts`: the visited value, posting count and (for posting reports) running total.
pub struct CalcPosts {
    calc_running_total: bool,
    maintain_stripped_total: bool,
    last_post: Option<PostId>,
    next: Handler,
}

impl PostHandler for CalcPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let rep = cx.report;
        let last = self.last_post.map(|p| rep.post(p));
        let generated = cx.journal.posts[post].has_flags(ITEM_GENERATED);
        let same_group = self.last_post.is_some_and(|lp| {
            generated && cx.journal.posts[lp].has_flags(ITEM_GENERATED) && cx.journal.posts[lp].xact == cx.journal.posts[post].xact
        });
        let value = rep.post_amount_expr_value(cx.journal, post)?;
        let account = cx.journal.posts[post].account;
        let calc_running = self.calc_running_total;
        let maintain = self.maintain_stripped_total;
        rep.with_post(post, |x| -> Result<()> {
            match &last {
                Some(l) => {
                    x.count = if same_group { l.count } else { l.count + 1 };
                    if calc_running {
                        x.total = l.total.clone();
                    }
                }
                None => x.count = 1,
            }
            add_or_set_value(&mut x.visited_value, &value)?;
            x.flags |= POST_EXT_VISITED;
            if calc_running {
                let visited = x.visited_value.clone();
                add_or_set_value(&mut x.total, &visited)?;
                if maintain {
                    if let Some(l) = last.as_ref().filter(|l| l.flags & POST_EXT_DISPLAY_TOTAL_CACHED != 0) {
                        x.display_total = l.display_total.clone();
                    }
                    add_or_set_value(&mut x.display_total, &visited.strip_annotations())?;
                    x.flags |= POST_EXT_DISPLAY_TOTAL_CACHED;
                }
            }
            Ok(())
        })?;
        rep.with_account(account, |a| a.flags |= ACCOUNT_EXT_VISITED);
        self.next.handle(cx, post)?;
        self.last_post = Some(post);
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.next.flush(cx)
    }
}

/// `display_filter_posts` without the rounding adjustments: drops postings whose display
/// amount is zero unless `--empty`.
pub struct DisplayFilterPosts {
    next: Handler,
}

impl PostHandler for DisplayFilterPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let expr = cx.report.option_expr("display-amount")?;
        let shown = eval_post(cx, &expr, post)?.strip_annotations().to_boolean()?;
        if shown || cx.report.handled("empty") {
            self.next.handle(cx, post)?;
        }
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.next.flush(cx)
    }
}

struct AcctValue {
    account: AccountId,
    value: Value,
    is_virtual: bool,
    must_balance: bool,
}

/// `interval_posts` (with `subtotal_posts`): one generated posting per account and period.
pub struct IntervalPosts {
    interval: DateInterval,
    all_posts: Vec<PostId>,
    component_posts: Vec<PostId>,
    values: BTreeMap<String, AcctValue>,
    next: Handler,
}

impl IntervalPosts {
    fn subtotal(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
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

    fn report_subtotal(&mut self, cx: &mut Ctx) -> Result<()> {
        if self.component_posts.is_empty() {
            return Ok(());
        }
        let mut range_start = self.interval.start;
        let mut range_finish = self.interval.inclusive_end();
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
        let finish = range_finish.expect("a period has an end");
        let mut xact = Xact::plain();
        xact.kind = XactKind::Plain { code: None, payee: format!("- {}", crate::datetime::printed_date(finish)) };
        xact.item.date = range_start;
        xact.item.flags |= ITEM_GENERATED;
        let xid: XactId = cx.journal.xacts.len();
        cx.journal.xacts.push(xact);

        for (_, v) in std::mem::take(&mut self.values) {
            let mut post = Post::new(v.account);
            post.xact = Some(xid);
            post.item.flags |= ITEM_GENERATED;
            if v.is_virtual {
                post.item.flags |= POST_VIRTUAL;
                if v.must_balance {
                    post.item.flags |= POST_MUST_BALANCE;
                }
            }
            let (amount, compound) = match v.value {
                Value::Integer(i) => (Some(crate::amount::Amount::from_i64(i)), None),
                Value::Bool(b) => (Some(crate::amount::Amount::from_i64(b as i64)), None),
                Value::Amount(a) => (Some(a), None),
                other => (None, Some(other)),
            };
            post.amount = amount;
            let pid = cx.journal.posts.len();
            cx.journal.posts.push(post);
            cx.journal.xacts[xid].posts.push(pid);
            cx.report.with_post(pid, |x| {
                x.value_date = Some(finish);
                if let Some(c) = compound {
                    x.compound_value = c;
                    x.flags |= POST_EXT_COMPOUND;
                }
            });
            self.next.handle(cx, pid)?;
        }
        Ok(())
    }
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
                    return Err(crate::error::Error::new("Failed to find period for interval report"));
                }
            }
        }
        let mut saw_posts = false;
        let mut i = 0;
        while i < posts.len() {
            let date = cx.report.post_date(cx.journal, posts[i]);
            if self.interval.within_period(date)? {
                self.subtotal(cx, posts[i])?;
                i += 1;
                saw_posts = true;
            } else {
                if saw_posts {
                    self.report_subtotal(cx)?;
                    saw_posts = false;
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
        self.next.flush(cx)
    }
}

/// Builds the inner chain (`chain_post_handlers`) in front of `base`.
pub fn chain_post_handlers(base: Handler, report: &Report, for_accounts_report: bool) -> Result<Handler> {
    let mut handler = base;
    if !for_accounts_report {
        if report.handled("display") {
            handler = Box::new(FilterPosts { option: "display", next: handler });
        }
        if report.handled("only") {
            handler = Box::new(FilterPosts { option: "only", next: handler });
        }
        handler = Box::new(DisplayFilterPosts { next: handler });
    }
    if for_accounts_report && report.handled("only") {
        handler = Box::new(FilterPosts { option: "only", next: handler });
    }
    let calc_running = !for_accounts_report;
    let display_total = report.opts.expr("display-total");
    let total = report.opts.expr("total");
    let maintain = calc_running
        && display_total.exprs.is_empty()
        && display_total.base_expr == "total_expr"
        && total.base_expr == "total"
        && total.exprs.iter().all(|e| e == crate::options::formats::FLAT_TOTAL_EXPR)
        && !report.what_to_keep().keep_all();
    handler = Box::new(CalcPosts { calc_running_total: calc_running, maintain_stripped_total: maintain, last_post: None, next: handler });
    if report.handled("period") {
        let interval = DateInterval::parse(report.opts.value("period"))?;
        handler = Box::new(IntervalPosts {
            interval,
            all_posts: Vec::new(),
            component_posts: Vec::new(),
            values: BTreeMap::new(),
            next: handler,
        });
    }
    Ok(handler)
}

/// Builds the outer chain (`chain_pre_post_handlers`): the `--limit` predicate.
pub fn chain_pre_post_handlers(base: Handler, report: &Report) -> Handler {
    if report.handled("limit") {
        Box::new(FilterPosts { option: "limit", next: base })
    } else {
        base
    }
}

/// `pass_down_posts` over every posting of every transaction, then the final flush.
pub fn pass_down_posts(cx: &mut Ctx, handler: &mut Handler) -> Result<()> {
    let xacts = cx.journal.xact_list.clone();
    for x in xacts {
        let posts = cx.journal.xacts[x].posts.clone();
        for p in posts {
            if let Err(e) = handler.handle(cx, p) {
                add_error_context(&item_context(&cx.journal.posts[p].item, "While handling posting"));
                return Err(e);
            }
        }
    }
    handler.flush(cx)
}

/// `report_t::posts_report`.
pub fn posts_report(cx: &mut Ctx, base: Handler) -> Result<()> {
    let handler = chain_post_handlers(base, cx.report, false)?;
    let mut handler = chain_pre_post_handlers(handler, cx.report);
    pass_down_posts(cx, &mut handler)
}

/// The end of an accounts report's posting chain.
pub struct IgnorePosts;

impl PostHandler for IgnorePosts {
    fn handle(&mut self, _cx: &mut Ctx, _post: PostId) -> Result<()> {
        Ok(())
    }
}
