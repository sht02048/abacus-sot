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

use super::filters::{
    CollapsePosts, IntervalPosts, RelatedPosts, SortPosts, SortXacts, SubtotalPosts, Subtotals, TruncateXacts,
};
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

/// Builds the inner chain (`chain_post_handlers`) in front of `base`. Handlers are added
/// from the output inward, so postings meet them in the reverse of this order.
pub fn chain_post_handlers(base: Handler, report: &Report, for_accounts_report: bool) -> Result<Handler> {
    let mut handler = base;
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
        if report.handled("subtotal") && !report.handled("equity") {
            handler = Box::new(SubtotalPosts { subtotals: Subtotals::default(), next: handler });
        }
    }
    if report.handled("period") {
        let interval = DateInterval::parse(report.opts.value("period"))?;
        handler = Box::new(IntervalPosts { interval, all_posts: Vec::new(), subtotals: Subtotals::default(), next: handler });
    }
    if report.handled("related") {
        handler = Box::new(RelatedPosts::new(report.handled("related-all"), handler));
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

/// `report_t::posts_report_quick`: only the outer chain, for the listing commands.
pub fn posts_report_quick(cx: &mut Ctx, base: Handler) -> Result<()> {
    let mut handler = chain_pre_post_handlers(base, cx.report);
    pass_down_posts(cx, &mut handler)
}

/// The end of an accounts report's posting chain.
pub struct IgnorePosts;

impl PostHandler for IgnorePosts {
    fn handle(&mut self, _cx: &mut Ctx, _post: PostId) -> Result<()> {
        Ok(())
    }
}
