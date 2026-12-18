//! Listing commands run through `posts_report_quick` (outer chain only): `accounts`,
//! `payees`, `tags`, `commodities` (`output.cc` `report_*`).

use std::collections::BTreeMap;

use crate::error::Result;
use crate::format::Format;
use crate::commodity::Commodity;
use crate::journal::account::ACCOUNT_KNOWN;
use crate::journal::item::Metadata;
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

/// `report_tags`: the tags of each posting's transaction and of the posting itself
/// (`--values` appends `: value`), in byte order.
#[derive(Default)]
pub struct ReportTags {
    tags: BTreeMap<String, usize>,
}

impl ReportTags {
    fn gather(&mut self, values: bool, metadata: Option<&Metadata>) {
        let Some(m) = metadata else { return };
        for (key, data) in m.iter() {
            let mut tag = key.clone();
            if values {
                if let Some(v) = &data.value {
                    tag.push_str(": ");
                    tag.push_str(&v.to_string());
                }
            }
            *self.tags.entry(tag).or_insert(0) += 1;
        }
    }
}

impl PostHandler for ReportTags {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let values = cx.report.handled("values");
        let p = &cx.journal.posts[post];
        if let Some(x) = p.xact {
            self.gather(values, cx.journal.xacts[x].item.metadata.as_ref());
        }
        self.gather(values, p.item.metadata.as_ref());
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        for (tag, count) in &self.tags {
            if cx.report.handled("count") {
                cx.out.push_str(&format!("{} ", count));
            }
            cx.out.push_str(tag);
            cx.out.push('\n');
        }
        Ok(())
    }
}

/// `report_commodities`: posting amount, lot price and cost commodities, keyed (and
/// ordered) by symbol bytes, so lots of one commodity count together.
#[derive(Default)]
pub struct ReportCommodities {
    commodities: BTreeMap<String, usize>,
}

impl ReportCommodities {
    fn count(&mut self, comm: Option<&Commodity>) {
        let sym = comm.map(|c| c.symbol().to_string()).unwrap_or_default();
        *self.commodities.entry(sym).or_insert(0) += 1;
    }
}

impl PostHandler for ReportCommodities {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let keep = cx.report.what_to_keep();
        let p = &cx.journal.posts[post];
        let amount = p.amount.as_ref().map(|a| a.strip_annotations(&keep));
        self.count(amount.as_ref().and_then(|a| a.commodity()));
        if let Some(price) = amount.as_ref().and_then(|a| a.annotation()).and_then(|a| a.price.as_ref()) {
            self.count(price.commodity());
        }
        if let Some(cost) = &p.cost {
            self.count(cost.strip_annotations(&keep).commodity());
        }
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        for (sym, count) in &self.commodities {
            if cx.report.handled("count") {
                cx.out.push_str(&format!("{} ", count));
            }
            cx.out.push_str(sym);
            cx.out.push('\n');
        }
        Ok(())
    }
}
