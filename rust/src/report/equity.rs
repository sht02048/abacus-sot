//! `posts_as_equity` (`equity`): the subtotals as one `Opening Balances` transaction,
//! balanced by `Equity:Opening Balances` postings per commodity.

use crate::datetime::Date;
use crate::error::Result;
use crate::amount::Amount;
use crate::journal::{AccountId, Post, PostId, XactId};
use crate::value::Value;

use super::chain::{Ctx, Handler, PostHandler};
use super::filters::{create_detached_account, handle_value_with_total, new_xact, PostDate};
use super::subtotal::Subtotals;

pub struct PostsAsEquity {
    subtotals: Subtotals,
    unround: bool,
    next: Handler,
}

impl PostsAsEquity {
    pub fn new(unround: bool, next: Handler) -> PostsAsEquity {
        PostsAsEquity { subtotals: Subtotals::default(), unround, next }
    }

    fn report_subtotal(&mut self, cx: &mut Ctx) -> Result<()> {
        let equity = create_detached_account(cx, "Equity");
        let balance_account = cx.journal.find_account_from(equity, "Opening Balances", true)?.expect("auto-created");

        let mut finish: Option<Date> = None;
        for &p in &self.subtotals.component_posts {
            let date = cx.report.post_date(cx.journal, p);
            if finish.is_none_or(|f| date > f) {
                finish = Some(date);
            }
        }
        self.subtotals.component_posts.clear();
        let xid = new_xact(cx, "Opening Balances".to_string(), finish);

        let invert = cx.report.handled("invert");
        let keep = cx.report.what_to_keep();
        let mut total = Value::Integer(0);
        for (_, v) in std::mem::take(&mut self.subtotals.values) {
            let mut value = v.value.strip_annotations_keeping(&keep);
            if self.unround {
                value = match value {
                    Value::Amount(a) => Value::Amount(a.unrounded()),
                    Value::Balance(b) => Value::Balance(b.map(|a| a.unrounded())),
                    other => other,
                };
            }
            if invert {
                value = value.negated()?;
            }
            if !value.is_zero() {
                let force = Some(v.must_balance).filter(|_| v.is_virtual);
                let amounts: Vec<Value> = match &value {
                    Value::Balance(b) => {
                        b.sorted_amounts().into_iter().filter(|a| !a.is_zero()).map(|a| Value::Amount(a.clone())).collect()
                    }
                    other => vec![Value::Amount(other.to_amount()?)],
                };
                for amt in amounts {
                    let date = finish.map_or(PostDate::None, PostDate::Value);
                    handle_value_with_total(cx, amt, v.account, xid, date, force, Value::Null, false, true, &mut self.next)?;
                }
            }
            if !v.is_virtual || v.must_balance {
                total = total.add(&value)?;
            }
        }

        if !total.is_zero() {
            let amounts = match &total {
                Value::Balance(b) => b.sorted_amounts().into_iter().cloned().collect(),
                other => vec![other.to_amount()?],
            };
            for amount in amounts.into_iter().filter(|a| !a.is_zero()) {
                let id = self.balance_post(cx, xid, balance_account, amount.negated());
                self.next.handle(cx, id)?;
            }
        }
        Ok(())
    }

    fn balance_post(&self, cx: &mut Ctx, xid: XactId, account: AccountId, amount: Amount) -> PostId {
        let mut post = Post::new(account);
        post.xact = Some(xid);
        post.amount = Some(amount);
        let id = cx.journal.posts.len();
        cx.journal.posts.push(post);
        cx.journal.accounts[account].posts.push(id);
        cx.journal.xacts[xid].posts.push(id);
        id
    }
}

impl PostHandler for PostsAsEquity {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        self.subtotals.add(cx, post)
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.report_subtotal(cx)?;
        self.subtotals.report(cx, None, None, &mut self.next)?;
        self.next.flush(cx)
    }
}
