//! `changed_value_posts` for posting reports (`--revalued`, set by `-V`/`-X`/`-G`): a
//! `<Revalued>` posting wherever a price change moved the running total's value between
//! postings and up to the report's terminus.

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
}

impl ChangedValuePosts {
    pub fn new(accounts: SharedAccounts, next: Handler) -> ChangedValuePosts {
        ChangedValuePosts { accounts, next, last_post: None, last_total: Value::Null, repriced_total: Value::Null }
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
        if let Some(last) = self.last_post {
            if cx.journal.posts[last].xact != cx.journal.posts[post].xact {
                let value_date = cx.report.post_value_date(cx.journal, post);
                if !historical && !Self::suppress_for_plot(cx) {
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
            if cx.report.post_date(cx.journal, last) <= terminus {
                if !cx.report.handled("historical") {
                    if !Self::suppress_for_plot(cx) {
                        self.output_intermediate_prices(cx, last, terminus)?;
                    }
                    self.output_revaluation(cx, last, terminus)?;
                }
                self.last_post = None;
            }
        }
        self.next.flush(cx)
    }
}
