//! Listing commands run through `posts_report_quick` (outer chain only): `accounts` and
//! `payees` (`output.cc` `report_accounts`, `report_payees`).

use std::collections::BTreeMap;

use crate::error::Result;
use crate::format::Format;
use crate::journal::account::ACCOUNT_KNOWN;
use crate::journal::{AccountId, ObjRef, PostId};

use super::chain::{Ctx, PostHandler};
use super::posts::pad_left;

/// `report_accounts`: every account a posting reached, plus accounts declared with
/// `account` (when they match `--limit`), in full-name order.
#[derive(Default)]
pub struct ReportAccounts {
    accounts: BTreeMap<String, (AccountId, usize)>,
}

impl ReportAccounts {
    fn collect_known(&mut self, cx: &Ctx, a: AccountId) -> Result<()> {
        let acct = &cx.journal.accounts[a];
        if acct.has_flags(ACCOUNT_KNOWN) && !self.accounts.contains_key(&acct.fullname) {
            let admit = if cx.report.handled("limit") {
                let pred = cx.report.value_expr("limit")?;
                let mut env = cx.report.env(cx.journal);
                env.push_obj(ObjRef::Account(a));
                pred.calc(&mut env)?.strip_annotations().to_boolean()?
            } else {
                true
            };
            if admit {
                self.accounts.insert(acct.fullname.clone(), (a, 0));
            }
        }
        for &c in cx.journal.accounts[a].children.values() {
            self.collect_known(cx, c)?;
        }
        Ok(())
    }

    fn eval(cx: &Ctx, fmt: &Format, a: AccountId) -> Result<String> {
        let mut env = cx.report.env(cx.journal);
        env.push_obj(ObjRef::Account(a));
        fmt.calc(&mut env)
    }
}

impl PostHandler for ReportAccounts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let a = cx.journal.posts[post].account;
        self.accounts.entry(cx.journal.fullname(a).to_string()).or_insert((a, 0)).1 += 1;
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        let rep = cx.report;
        let prepend = if rep.handled("prepend-format") { Some(Format::parse(rep.opts.str("prepend-format")?)?) } else { None };
        let prepend_width = if prepend.is_some() && rep.handled("prepend-width") {
            crate::session::lexical_cast_long(rep.opts.str("prepend-width")?)? as usize
        } else {
            0
        };
        let append = if rep.handled("append-format") { Some(Format::parse(rep.opts.str("append-format")?)?) } else { None };
        self.collect_known(cx, cx.journal.master)?;
        for (name, &(a, count)) in &self.accounts {
            if let Some(p) = &prepend {
                let text = Self::eval(cx, p, a)?;
                cx.out.push_str(&pad_left(&text, prepend_width));
            }
            if rep.handled("count") {
                cx.out.push_str(&format!("{} ", count));
            }
            cx.out.push_str(name);
            if let Some(p) = &append {
                let text = Self::eval(cx, p, a)?;
                cx.out.push_str(&text);
            }
            cx.out.push('\n');
        }
        Ok(())
    }
}

/// `report_payees`: the payees of the postings that pass `--limit`, in byte order.
#[derive(Default)]
pub struct ReportPayees {
    payees: BTreeMap<String, usize>,
}

impl PostHandler for ReportPayees {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        *self.payees.entry(cx.journal.post_payee(post)).or_insert(0) += 1;
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        for (payee, count) in &self.payees {
            if cx.report.handled("count") {
                cx.out.push_str(&format!("{} ", count));
            }
            cx.out.push_str(payee);
            cx.out.push('\n');
        }
        Ok(())
    }
}
