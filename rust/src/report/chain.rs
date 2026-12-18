//! The posting pipeline (`chain.cc`, `filters.cc`): handlers wrap one another and each
//! passes postings on to the next, ending in an output handler.
//!
//! This file holds the chain builders and the predicate/total handlers; the reordering
//! and grouping filters live in `filters`.

use crate::error::{add_error_context, Result};
use crate::journal::item::ITEM_GENERATED;
use crate::journal::xact::item_context;
use crate::journal::{Journal, ObjRef, PostId};
use crate::session::lexical_cast_int;
use crate::times::DateInterval;
use crate::value::Value;

use super::anon::AnonymizePosts;
use super::budget::{BudgetPosts, ForecastPosts};
use super::equity::PostsAsEquity;
use super::revalue::{shared_accounts, ChangedValuePosts, SharedAccounts};
use super::filters::{handle_value_with_total, CollapsePosts, PostDate, RelatedPosts, SortPosts, SortXacts, TruncateXacts};
use super::subtotal::{ByPayeePosts, DayOfWeekPosts, IntervalPosts, SubtotalPosts, Subtotals};
use super::group::{ChainFactory, PostFlush, PostSplitter};
use super::transfer::{Element, InjectPosts, RewritePosts, TransferDetails};
use super::{add_or_set_value, Report, ACCOUNT_EXT_VISITED, POST_EXT_DISPLAY_TOTAL_CACHED, POST_EXT_MATCHES, POST_EXT_VISITED};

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
pub(super) fn eval_post(cx: &Ctx, expr: &crate::expr::Expr, post: PostId) -> Result<Value> {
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
    /// `--average` over periods: each generated posting continues its own account's
    /// running total.
    period_average: bool,
    account_period_totals: std::collections::HashMap<crate::journal::AccountId, Value>,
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
        let account = rep.reported_account(cx.journal, post);
        let calc_running = self.calc_running_total;
        let maintain = self.maintain_stripped_total;
        let keep = rep.what_to_keep();
        let per_account = self.period_average && generated;
        let account_total = if per_account { self.account_period_totals.get(&account).cloned() } else { None };
        let total = rep.with_post(post, |x| -> Result<Value> {
            match &last {
                Some(l) => {
                    x.count = if same_group { l.count } else { l.count + 1 };
                    if calc_running {
                        if per_account {
                            if let Some(t) = &account_total {
                                x.total = t.clone();
                            }
                        } else {
                            x.total = l.total.clone();
                        }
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
                    add_or_set_value(&mut x.display_total, &visited.strip_annotations_keeping(&keep))?;
                    x.flags |= POST_EXT_DISPLAY_TOTAL_CACHED;
                }
            }
            Ok(x.total.clone())
        })?;
        if calc_running && per_account {
            self.account_period_totals.insert(account, total);
        }
        rep.with_account(account, |a| a.flags |= ACCOUNT_EXT_VISITED);
        self.next.handle(cx, post)?;
        self.last_post = Some(post);
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.next.flush(cx)
    }
}

/// `display_filter_posts`: drops postings whose display amount is zero unless `--empty`,
/// and with `show_rounding` adds an `<Adjustment>` posting wherever display rounding made
/// the running total drift from the sum of the shown amounts.
pub struct DisplayFilterPosts {
    show_rounding: bool,
    incremental: bool,
    last_display_total: Value,
    last_stripped_display_total: Value,
    has_stripped_cache: bool,
    accounts: SharedAccounts,
    next: Handler,
}

impl DisplayFilterPosts {
    fn output_rounding(&mut self, cx: &mut Ctx, post: PostId) -> Result<bool> {
        let (rounding_account, revalued_account) = shared_accounts(cx, &self.accounts);
        let rep = cx.report;
        let keep = rep.what_to_keep();
        let account = cx.journal.posts[post].account;
        let mut new_display_total = Value::Null;
        if self.show_rounding {
            let x = rep.post(post);
            if self.has_stripped_cache
                && self.incremental
                && account != revalued_account
                && rep.has_post_xdata(post)
                && x.flags & POST_EXT_VISITED != 0
                && !x.visited_value.is_null()
            {
                new_display_total = self.last_stripped_display_total.clone();
                add_or_set_value(&mut new_display_total, &x.visited_value.strip_annotations_keeping(&keep))?;
            } else {
                let expr = rep.option_expr("display-total")?;
                new_display_total = eval_post(cx, &expr, post)?.strip_annotations_keeping(&keep);
            }
        }
        if account == revalued_account {
            if self.show_rounding {
                self.last_display_total = new_display_total;
            }
            self.has_stripped_cache = false;
            return Ok(true);
        }
        let expr = rep.option_expr("display-amount")?;
        let repriced_amount = eval_post(cx, &expr, post)?.strip_annotations_keeping(&keep);
        if !repriced_amount.to_boolean()? {
            return Ok(rep.handled("empty"));
        }
        if !self.last_display_total.is_null() {
            let precise = new_display_total.display_rounded()?.sub(&repriced_amount.display_rounded()?)?;
            let diff = precise.sub(&self.last_display_total)?;
            if diff.to_boolean()? {
                let xid = cx.journal.posts[post].xact.expect("posting in a transaction");
                handle_value_with_total(
                    cx,
                    diff,
                    rounding_account,
                    xid,
                    PostDate::None,
                    None,
                    precise,
                    true,
                    false,
                    &mut self.next,
                )?;
            }
        }
        if self.show_rounding {
            self.last_display_total = new_display_total.clone();
            self.last_stripped_display_total = new_display_total.clone();
            self.has_stripped_cache = true;
            if rep.has_post_xdata(post) {
                rep.with_post(post, |x| {
                    x.display_total = new_display_total;
                    x.flags |= POST_EXT_DISPLAY_TOTAL_CACHED;
                });
            }
        }
        Ok(true)
    }
}

impl PostHandler for DisplayFilterPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        if self.output_rounding(cx, post)? {
            self.next.handle(cx, post)?;
        }
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.next.flush(cx)
    }
}

/// `report_t::total_is_running_total`: `--total` untouched except by `--flat`.
fn total_is_running_total(report: &Report) -> bool {
    let total = report.opts.expr("total");
    total.base_expr == "total" && total.exprs.iter().all(|e| e == crate::options::formats::FLAT_TOTAL_EXPR)
}

/// Builds the inner chain (`chain_post_handlers`) in front of `base`. Handlers are added
/// from the output inward, so postings meet them in the reverse of this order.
pub fn chain_post_handlers(base: Handler, report: &Report, for_accounts_report: bool) -> Result<Handler> {
    let mut handler = base;
    let accounts = SharedAccounts::default();
    if report.handled("forecast-while") {
        handler = Box::new(FilterPosts { option: "forecast-while", next: handler });
    }
    if !for_accounts_report {
        if report.handled("head") || report.handled("tail") {
            let count = |name: &str| -> Result<i64> {
                Ok(if report.handled(name) { lexical_cast_int(report.opts.value(name))? as i64 } else { 0 })
            };
            handler = Box::new(TruncateXacts::new(count("head")?, count("tail")?, handler));
        }
        if report.handled("display") {
            handler = Box::new(FilterPosts { option: "display", next: handler });
        }
        if report.handled("only") {
            handler = Box::new(FilterPosts { option: "only", next: handler });
        }
        let display_total = report.opts.expr("display-total");
        let display_amount = report.opts.expr("display-amount");
        let amount = report.opts.expr("amount");
        let running = display_total.exprs.is_empty()
            && display_total.base_expr == "total_expr"
            && total_is_running_total(report);
        let default_exprs = running
            && display_amount.exprs.is_empty()
            && display_amount.base_expr == "amount_expr"
            && amount.exprs.is_empty()
            && amount.base_expr == "amount";
        handler = Box::new(DisplayFilterPosts {
            show_rounding: !report.handled("no-rounding")
                && (report.handled("revalued") || (!report.handled("base") && default_exprs)),
            incremental: running && !report.what_to_keep().keep_all(),
            last_display_total: Value::Null,
            last_stripped_display_total: Value::Null,
            has_stripped_cache: false,
            accounts: accounts.clone(),
            next: handler,
        });
    }
    if for_accounts_report && report.handled("only") {
        handler = Box::new(FilterPosts { option: "only", next: handler });
    }
    let unrealized = report.handled("unrealized");
    if report.handled("revalued") && (!for_accounts_report || unrealized) {
        handler = Box::new(ChangedValuePosts::new(accounts.clone(), for_accounts_report, unrealized, handler));
    }
    let calc_running = !for_accounts_report || (report.handled("revalued") && unrealized);
    let display_total = report.opts.expr("display-total");
    let maintain = calc_running
        && display_total.exprs.is_empty()
        && display_total.base_expr == "total_expr"
        && total_is_running_total(report)
        && !report.what_to_keep().keep_all();
    handler = Box::new(CalcPosts {
        calc_running_total: calc_running,
        maintain_stripped_total: maintain,
        period_average: report.handled("average") && !report.handled("collapse") && !report.handled("depth"),
        account_period_totals: Default::default(),
        last_post: None,
        next: handler,
    });

    if !for_accounts_report {
        let sort_xacts = report.opts.value("sort-xacts");
        if report.handled("sort") {
            let mut xacts_only = false;
            if report.handled("sort-xacts") {
                if sort_xacts.is_empty() {
                    handler = Box::new(SortXacts::new(report.opts.str("sort")?, handler)?);
                    xacts_only = true;
                } else {
                    handler = Box::new(SortXacts::new(sort_xacts, handler)?);
                }
            }
            if !xacts_only {
                handler = Box::new(SortPosts::new(report.opts.str("sort")?, handler)?);
            }
        } else if report.handled("sort-xacts") && !sort_xacts.is_empty() {
            handler = Box::new(SortXacts::new(sort_xacts, handler)?);
        }
        if report.handled("collapse") || report.handled("depth") {
            let depth = if report.handled("depth") { lexical_cast_int(report.opts.str("depth")?)? as u16 as usize } else { 0 };
            handler = Box::new(CollapsePosts::new(depth, report.handled("collapse-if-zero"), handler));
        }
        if report.handled("equity") {
            handler = Box::new(PostsAsEquity::new(report.handled("unround"), handler));
        } else if report.handled("subtotal") {
            handler = Box::new(SubtotalPosts { subtotals: Subtotals::default(), next: handler });
        }
    }
    if report.handled("dow") {
        handler = Box::new(DayOfWeekPosts::new(handler));
    } else if report.handled("by-payee") {
        handler = Box::new(ByPayeePosts::new(handler));
    }
    if report.handled("period") {
        let mut posts = IntervalPosts::new(DateInterval::parse(report.opts.value("period"))?, handler);
        if report.handled("begin") && posts.interval.begin().is_none() {
            posts.begin_of_report = DateInterval::parse(report.opts.str("begin")?)?.begin();
        }
        if report.handled("end") && posts.interval.end().is_none() && report.handled("empty") && !report.handled("average") {
            posts.end_of_report = DateInterval::parse(report.opts.str("end")?)?.begin();
        }
        posts.exact = report.handled("exact");
        posts.generate_empty = report.handled("empty");
        posts.align = report.handled("align-intervals");
        handler = Box::new(posts);
    }
    if report.handled("date") {
        handler = Box::new(TransferDetails::new(Element::Date, report.opts.str("date")?, handler)?);
    }
    if report.handled("account") {
        handler = Box::new(TransferDetails::new(Element::Account, report.opts.str("account")?, handler)?);
    }
    if report.handled("payee") {
        handler = Box::new(TransferDetails::new(Element::Payee, report.opts.str("payee")?, handler)?);
    }
    handler = Box::new(RewritePosts::new(handler));
    if report.handled("related") {
        handler = Box::new(RelatedPosts::new(report.handled("related-all"), handler));
    }
    if report.handled("inject") {
        handler = Box::new(InjectPosts::new(report.opts.str("inject")?, handler));
    }
    Ok(handler)
}

/// Builds the outer chain (`chain_pre_post_handlers`): the `--limit` predicate, then
/// budget or forecast postings.
pub fn chain_pre_post_handlers(cx: &Ctx, base: Handler) -> Result<Handler> {
    let report = cx.report;
    let mut handler = base;
    if report.handled("anon") {
        handler = Box::new(AnonymizePosts::new(handler));
    }
    if report.handled("pivot-only") && !report.handled("account") {
        handler = Box::new(TransferDetails::pivot(Element::AccountReplace, report.opts.str("pivot-only")?, handler)?);
    }
    if report.handled("limit") {
        handler = Box::new(FilterPosts { option: "limit", next: handler });
    }
    if report.handled("pivot") && !report.handled("account") {
        handler = Box::new(TransferDetails::pivot(Element::Account, report.opts.str("pivot")?, handler)?);
    }
    if report.budget_flags != crate::options::BUDGET_NO_BUDGET {
        handler = Box::new(BudgetPosts::new(cx, handler));
        // Budget periods only advance, so postings must arrive in date order.
        handler = Box::new(SortPosts::new("date", handler)?);
        if report.handled("limit") {
            handler = Box::new(FilterPosts { option: "limit", next: handler });
        }
    } else if report.handled("forecast-while") {
        let years = if report.handled("forecast-years") {
            crate::session::lexical_cast_long(report.opts.value("forecast-years"))? as usize
        } else {
            5
        };
        handler = Box::new(ForecastPosts::new(cx, years, handler)?);
        if report.handled("limit") {
            handler = Box::new(FilterPosts { option: "limit", next: handler });
        }
    }
    Ok(handler)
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
    let mut handler = chain_pre_post_handlers(cx, handler)?;
    pass_down_posts(cx, &mut handler)
}

/// `posts_report` with `--group-by`: each group runs through a fresh inner chain built
/// on `make_base()`, and report state is cleared after every group.
pub fn posts_report_grouped(cx: &mut Ctx, mut make_base: Box<dyn FnMut() -> Handler>) -> Result<()> {
    let factory: ChainFactory = Box::new(move |cx: &Ctx| chain_post_handlers(make_base(), cx.report, false));
    report_grouped(cx, factory)
}

/// `posts_report_quick` with `--group-by`: a fresh listing handler per group.
pub fn posts_report_quick_grouped(cx: &mut Ctx, mut make_base: Box<dyn FnMut() -> Handler>) -> Result<()> {
    let factory: ChainFactory = Box::new(move |_: &Ctx| Ok(make_base()));
    report_grouped(cx, factory)
}

fn report_grouped(cx: &mut Ctx, factory: ChainFactory) -> Result<()> {
    let text = cx.report.opts.str("group-by")?.to_string();
    let postflush: PostFlush = Box::new(|cx: &mut Ctx| {
        cx.report.clear_xdata();
        Ok(())
    });
    let splitter = PostSplitter::new(&text, factory, Some(postflush))?;
    let mut handler = chain_pre_post_handlers(cx, Box::new(splitter))?;
    pass_down_posts(cx, &mut handler)
}

/// `report_t::posts_report_quick`: only the outer chain, for the listing commands.
pub fn posts_report_quick(cx: &mut Ctx, base: Handler) -> Result<()> {
    let mut handler = chain_pre_post_handlers(cx, base)?;
    pass_down_posts(cx, &mut handler)
}

/// The end of an accounts report's posting chain.
pub struct IgnorePosts;

impl PostHandler for IgnorePosts {
    fn handle(&mut self, _cx: &mut Ctx, _post: PostId) -> Result<()> {
        Ok(())
    }
}

/// `report_t::xact_report`: one transaction's postings through the whole chain.
pub fn xact_report(cx: &mut Ctx, base: Handler, xact: crate::journal::XactId) -> Result<()> {
    let handler = chain_post_handlers(base, cx.report, false)?;
    let mut handler = chain_pre_post_handlers(cx, handler)?;
    for p in cx.journal.xacts[xact].posts.clone() {
        handler.handle(cx, p)?;
    }
    handler.flush(cx)
}
