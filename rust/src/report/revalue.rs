//! `changed_value_posts` (`--revalued`, set by `-V`/`-X`/`-G`): in posting reports a
//! `<Revalued>` posting wherever a price change moved the running total's value between
//! postings and up to the report's terminus; in balance reports with `--unrealized`, the
//! change goes to the unrealized gains or losses account instead, measured from cost when
//! the report allows it (`uses_cost_baseline`).

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

use crate::datetime::{Date, DateTime};
use crate::error::Result;
use crate::expr::Expr;
use crate::journal::item::ITEM_GENERATED;
use crate::journal::{AccountId, ObjRef, Post, PostId};
use crate::value::Value;

use super::chain::{Ctx, Handler, PostHandler};
use super::filters::{create_temp_account, handle_value_with_total, new_xact, PostDate};
use super::{POST_EXT_COMPOUND, POST_EXT_DISPLAYED};

/// The `<Adjustment>` and `<Revalued>` accounts, created once and shared by the display
/// filter and the revaluation filter.
pub type SharedAccounts = Rc<Cell<Option<(AccountId, AccountId)>>>;

pub fn shared_accounts(cx: &mut Ctx, accounts: &SharedAccounts) -> (AccountId, AccountId) {
    if let Some(a) = accounts.get() {
        return a;
    }
    let rounding = create_temp_account(cx, "<Adjustment>");
    let made = (rounding, create_temp_account(cx, "<Revalued>"));
    accounts.set(Some(made));
    made
}

pub struct ChangedValuePosts {
    pub accounts: SharedAccounts,
    pub next: Handler,
    last_post: Option<PostId>,
    last_total: Value,
    repriced_total: Value,
    for_accounts: bool,
    show_unrealized: bool,
    /// Gains and losses accounts and `value_from_cost`, settled on the first posting.
    unrealized: Option<(AccountId, AccountId, bool)>,
    cost_total: Value,
}

/// `amount_expr_reads_cost`: the report's own amount expression, which passes a
/// posting's amount on unchanged.
fn amount_expr_reads_cost(cx: &Ctx) -> bool {
    const DC_EXPR: &str = "is_seq(amount) ? amount : (amount > 0 ? amount : 0, amount < 0 ? amount : 0)";
    const BASES: [&str; 4] = ["amount", "rounded(cost)", "price", DC_EXPR];
    const PIECES: [&str; 4] = [
        "roundto_commodity(amount_expr)",
        "unrounded(amount_expr)",
        "market(amount_expr, today, exchange)",
        "(amount, cleared ? amount : 0)",
    ];
    let expr = cx.report.opts.expr("amount");
    BASES.contains(&expr.base_expr.as_str()) && expr.exprs.iter().all(|e| PIECES.contains(&e.as_str()))
}

/// `uses_cost_baseline`: a balance report under `-V`/`-X` with `--unrealized` whose
/// running total is the plain sum of the postings it shows.
fn uses_cost_baseline(cx: &Ctx) -> bool {
    let r = cx.report;
    let one_commodity = !r.handled("exchange") || !r.opts.value("exchange").contains([',', '=', ':']);
    r.handled("market")
        && amount_expr_reads_cost(cx)
        && one_commodity
        && ![
            "historical", "immediate", "revalued-total", "plopen", "percent", "average", "deviation", "period", "dow",
            "by-payee", "forecast-while", "anon", "pivot", "pivot-only", "account", "payee", "date", "inject",
        ]
        .iter()
        .any(|o| r.handled(o))
        && r.budget_flags == crate::options::BUDGET_NO_BUDGET
        && cx.journal.payee_rewrite_mappings.is_empty()
        && cx.journal.account_rewrite_mappings.is_empty()
}

fn as_balance(v: &Value) -> Value {
    match v {
        Value::Amount(a) if a.has_commodity() || !a.is_realzero() => Value::Balance(crate::balance::Balance::from_amount(a)),
        Value::Balance(_) => v.clone(),
        _ => Value::Null,
    }
}

fn commodities_of(v: &Value) -> BTreeSet<u32> {
    match v {
        Value::Amount(a) => [a.commodity().map(|c| c.id()).unwrap_or(0)].into_iter().collect(),
        Value::Balance(b) => b.amounts().map(|a| a.commodity().map(|c| c.id()).unwrap_or(0)).collect(),
        _ => BTreeSet::new(),
    }
}

impl ChangedValuePosts {
    pub fn new(accounts: SharedAccounts, for_accounts: bool, show_unrealized: bool, next: Handler) -> ChangedValuePosts {
        ChangedValuePosts {
            accounts,
            next,
            last_post: None,
            last_total: Value::Null,
            repriced_total: Value::Null,
            for_accounts,
            show_unrealized,
            unrealized: None,
            cost_total: Value::Null,
        }
    }

    fn unrealized_setup(&mut self, cx: &mut Ctx) -> Result<(AccountId, AccountId, bool)> {
        if let Some(u) = self.unrealized {
            return Ok(u);
        }
        let mut account = |option: &str, default: &str| -> Result<AccountId> {
            let name = if cx.report.handled(option) { cx.report.opts.str(option)?.to_string() } else { default.to_string() };
            let a = cx.journal.find_account(&name)?;
            cx.journal.accounts[a].flags |= crate::journal::account::ACCOUNT_GENERATED;
            Ok(a)
        };
        let gains = account("unrealized-gains", "Equity:Unrealized Gains")?;
        let losses = account("unrealized-losses", "Equity:Unrealized Losses")?;
        let from_cost = self.for_accounts && self.show_unrealized && uses_cost_baseline(cx);
        self.unrealized = Some((gains, losses, from_cost));
        Ok((gains, losses, from_cost))
    }

    /// `calc_as_of`: `expr` for `post` as though dated `date`, with `amount` standing in
    /// for its amount and `total` for its running total; the posting is left unchanged.
    fn calc_as_of(cx: &Ctx, post: PostId, date: Date, expr: &Expr, amount: Option<&Value>, total: Option<&Value>) -> Result<Value> {
        let saved = cx.report.post(post);
        cx.report.with_post(post, |x| {
            x.date = Some(date);
            x.value_date = Some(date);
            if let Some(a) = amount {
                x.compound_value = a.clone();
                x.flags |= POST_EXT_COMPOUND;
            }
            if let Some(t) = total {
                x.total = t.clone();
            }
        });
        let result = Self::calc(cx, expr, post);
        cx.report.with_post(post, |x| {
            x.date = saved.date;
            x.value_date = saved.value_date;
            x.compound_value = saved.compound_value.clone();
            if saved.flags & POST_EXT_COMPOUND == 0 {
                x.flags &= !POST_EXT_COMPOUND;
            }
            x.total = saved.total.clone();
        });
        result
    }

    fn incomparable_at_terminus(cx: &Ctx, post: PostId, contribution: &Value, at_cost: &Value) -> Result<bool> {
        if let Value::Sequence(columns) = contribution {
            let Value::Sequence(costs) = at_cost else { return Ok(false) };
            if costs.len() != columns.len() {
                return Ok(false);
            }
            let mut tested = false;
            for (column, cost) in columns.iter().zip(costs) {
                if !matches!(column, Value::Amount(_) | Value::Balance(_)) || column.is_realzero() {
                    continue;
                }
                if !Self::incomparable_at_terminus(cx, post, column, cost)? {
                    return Ok(false);
                }
                tested = true;
            }
            return Ok(tested);
        }
        let held = as_balance(contribution);
        if held.is_null() || held.is_realzero() {
            return Ok(false);
        }
        let terminus = cx.report.terminus.date();
        let held_value_expr = Expr::parse("market(amount, value_date, exchange)")?;
        let held_value = Self::calc_as_of(cx, post, terminus, &held_value_expr, Some(&held), None)?;
        let mut baseline = as_balance(at_cost);
        if !baseline.is_null() {
            baseline = Self::calc_as_of(cx, post, terminus, &held_value_expr, Some(&baseline), None)?;
        }
        if commodities_of(&held_value) == commodities_of(&baseline) {
            return Ok(false);
        }
        if baseline.is_null() || baseline.is_realzero() {
            return held_value.is_equal_to(&held);
        }
        Ok(true)
    }

    /// `cost_baseline`: the posting's contribution valued at its cost on its
    /// transaction's date (not after the terminus).
    fn cost_baseline(cx: &Ctx, post: PostId) -> Result<Value> {
        let contribution = Self::calc(cx, &cx.report.option_expr("amount")?, post)?;
        let cost = Self::calc(cx, &Expr::parse("cost")?, post)?;
        let terminus = cx.report.terminus.date();
        let mut date = match cx.journal.posts[post].xact {
            Some(x) => cx.journal.xacts[x].item.date.unwrap_or_else(|| cx.report.post_date(cx.journal, post)),
            None => cx.report.post_date(cx.journal, post),
        };
        if terminus < date {
            date = terminus;
        }
        let baseline_expr = Expr::parse("market(amount_expr, value_date, exchange)")?;
        let at_cost = Self::calc_as_of(cx, post, date, &baseline_expr, Some(&cost), None)?;
        let same_shape = matches!(at_cost, Value::Sequence(_)) == matches!(contribution, Value::Sequence(_));
        if same_shape && at_cost.is_equal_to(&contribution).unwrap_or(false) {
            return Ok(at_cost);
        }
        Ok(if Self::incomparable_at_terminus(cx, post, &contribution, &at_cost)? { contribution } else { at_cost })
    }

    fn total_expr(cx: &Ctx) -> Result<Expr> {
        if cx.report.handled("revalued-total") {
            cx.report.value_expr("revalued-total")
        } else {
            cx.report.option_expr("display-total")
        }
    }

    fn calc(cx: &Ctx, expr: &Expr, post: PostId) -> Result<Value> {
        let mut env = cx.report.env(cx.journal);
        env.push_obj(ObjRef::Post(post));
        expr.calc(&mut env)
    }

    fn suppress_for_plot(cx: &Ctx) -> bool {
        let r = cx.report;
        r.handled("period") && (r.handled("amount-data") || r.handled("total-data"))
    }

    fn output_revaluation(&mut self, cx: &mut Ctx, post: PostId, date: Date) -> Result<()> {
        let rep = cx.report;
        let saved_value_date = rep.post(post).value_date;
        rep.with_post(post, |x| {
            x.date = Some(date);
            x.value_date = Some(date);
        });
        let expr = Self::total_expr(cx)?;
        let result = Self::calc(cx, &expr, post);
        rep.with_post(post, |x| {
            x.date = None;
            x.value_date = saved_value_date;
        });
        self.repriced_total = result?;

        if self.last_total.is_null() {
            return Ok(());
        }
        let diff = self.repriced_total.sub(&self.last_total)?;
        if !diff.to_boolean()? {
            return Ok(());
        }
        if self.for_accounts {
            if !self.show_unrealized {
                return Ok(());
            }
            let (gains, losses, _) = self.unrealized_setup(cx)?;
            let xid = new_xact(cx, "Commodities revalued".to_string(), Some(date));
            let account = if diff.is_less_than(&Value::Integer(0))? { losses } else { gains };
            let pid = cx.journal.posts.len();
            handle_value_with_total(cx, diff.negated()?, account, xid, PostDate::Actual(date), None, Value::Null, false, true, &mut self.next)?;
            cx.report.with_post(pid, |x| x.flags |= super::POST_EXT_VISITED);
            cx.report.with_account(account, |x| x.flags |= super::ACCOUNT_EXT_VISITED);
            return Ok(());
        }
        let xid = new_xact(cx, "Commodities revalued".to_string(), Some(date));
        let (_, revalued) = shared_accounts(cx, &self.accounts);
        handle_value_with_total(
            cx,
            diff,
            revalued,
            xid,
            PostDate::Actual(date),
            None,
            self.repriced_total.clone(),
            false,
            true,
            &mut self.next,
        )
    }

    /// A revaluation for every day between `post` and `current` on which a commodity of
    /// the running total got a new price.
    fn output_intermediate_prices(&mut self, cx: &mut Ctx, post: PostId, current: Date) -> Result<()> {
        let mut display_total = self.last_total.clone();
        if let Value::Sequence(_) = display_total {
            let xid = new_xact(cx, "Commodities revalued".to_string(), Some(current));
            let mut temp: Post = cx.journal.posts[post].clone();
            temp.xact = Some(xid);
            temp.item.flags |= ITEM_GENERATED;
            let compound = match &self.last_total {
                Value::Integer(i) => {
                    temp.amount = Some(crate::amount::Amount::from_i64(*i));
                    None
                }
                Value::Amount(a) => {
                    temp.amount = Some(a.clone());
                    None
                }
                other => Some(other.clone()),
            };
            let tid = cx.journal.posts.len();
            cx.journal.posts.push(temp);
            cx.journal.xacts[xid].posts.push(tid);
            let mut x = cx.report.post(post);
            x.date = Some(current);
            if let Some(c) = compound {
                x.compound_value = c;
                x.flags |= POST_EXT_COMPOUND;
            }
            cx.report.with_post(tid, |t| *t = x);
            let expr = cx.report.option_expr("display-total")?;
            display_total = Self::calc(cx, &expr, tid)?;
        }

        let amounts: Vec<crate::amount::Amount> = match &display_total {
            Value::Amount(a) => vec![a.clone()],
            Value::Balance(b) => b.amounts().cloned().collect(),
            _ => return Ok(()),
        };
        let oldest = DateTime::from_date(cx.report.post_value_date(cx.journal, post));
        let moment = DateTime::from_date(current);
        let mut pricing_dates = BTreeSet::new();
        for a in &amounts {
            if let Some(c) = a.commodity() {
                for (when, _) in c.map_prices(Some(moment), Some(oldest), true) {
                    pricing_dates.insert(when.date());
                }
            }
        }
        for date in pricing_dates {
            self.output_revaluation(cx, post, date)?;
            self.last_total = self.repriced_total.clone();
        }
        Ok(())
    }
}

impl PostHandler for ChangedValuePosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let historical = cx.report.handled("historical");
        if self.for_accounts {
            let (_, _, from_cost) = self.unrealized_setup(cx)?;
            if from_cost {
                if cx.report.handled("revalued-only") {
                    cx.report.with_post(post, |x| x.flags |= POST_EXT_DISPLAYED);
                }
                self.next.handle(cx, post)?;
                let baseline = Self::cost_baseline(cx, post)?;
                super::add_or_set_value(&mut self.cost_total, &baseline)?;
                self.last_post = Some(post);
                return Ok(());
            }
        }
        if let Some(last) = self.last_post {
            if cx.journal.posts[last].xact != cx.journal.posts[post].xact {
                let value_date = cx.report.post_value_date(cx.journal, post);
                if !self.for_accounts && !historical && !Self::suppress_for_plot(cx) {
                    self.output_intermediate_prices(cx, last, value_date)?;
                }
                if historical || cx.report.post_value_date(cx.journal, last) == value_date {
                    self.output_revaluation(cx, last, value_date)?;
                }
            }
        }
        if cx.report.handled("revalued-only") {
            cx.report.with_post(post, |x| x.flags |= POST_EXT_DISPLAYED);
        }
        self.next.handle(cx, post)?;
        let expr = Self::total_expr(cx)?;
        self.last_total = Self::calc(cx, &expr, post)?;
        self.last_post = Some(post);
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        if let Some(last) = self.last_post {
            let terminus = cx.report.terminus.date();
            let from_cost = self.unrealized.is_some_and(|u| u.2);
            if from_cost || cx.report.post_date(cx.journal, last) <= terminus {
                if !cx.report.handled("historical") {
                    if !self.for_accounts && !Self::suppress_for_plot(cx) {
                        self.output_intermediate_prices(cx, last, terminus)?;
                    }
                    if from_cost {
                        let expr = Self::total_expr(cx)?;
                        let cost_total = self.cost_total.clone();
                        self.last_total = Self::calc_as_of(cx, last, terminus, &expr, None, Some(&cost_total))?;
                    }
                    self.output_revaluation(cx, last, terminus)?;
                }
                self.last_post = None;
            }
        }
        self.next.flush(cx)
    }
}
