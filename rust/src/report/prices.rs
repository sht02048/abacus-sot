//! `prices`, `pricedb` and `pricemap`: the price history turned into synthetic
//! postings (`report_t::commodities_report`, `posts_commodities_iterator`) and the price
//! graph in graphviz form (`commodity_history_t::print_map`).

use std::collections::BTreeMap;

use crate::amount::Amount;
use crate::commodity::{self, Commodity};
use crate::datetime::{Date, DateTime};
use crate::error::{add_error_context, Result};
use crate::journal::item::{State, ITEM_GENERATED};
use crate::journal::post::Post;
use crate::journal::{AccountId, XactId};
use crate::options::Options;
use crate::pool;
use crate::times::DateInterval;

use super::chain::{chain_post_handlers, chain_pre_post_handlers, Ctx, Handler};
use super::filters::new_xact;

/// Drops the transaction-state terms (`--cleared`, `--real`, ...) from `--limit`, since
/// they do not apply to prices. Returns the saved limit to put back afterwards.
pub fn strip_state_limit(opts: &mut Options) -> Option<String> {
    if !opts.handled("limit") {
        return None;
    }
    let saved = opts.value("limit").to_string();
    let mut terms = Vec::new();
    let mut rest = saved.clone();
    while !rest.is_empty() {
        match rest.rfind(")&(") {
            None => {
                terms.push(rest.clone());
                break;
            }
            Some(sep) => {
                terms.push(rest[sep + 3..rest.len() - 1].to_string());
                rest = rest[1..sep].to_string();
            }
        }
    }
    let state_preds = ["cleared", "pending", "uncleared|pending", "actual", "real"];
    let mut new_limit = String::new();
    for term in terms.iter().filter(|t| !state_preds.contains(&t.as_str())) {
        new_limit = if new_limit.is_empty() { term.clone() } else { format!("({})&({})", new_limit, term) };
    }
    opts.off("limit");
    if !new_limit.is_empty() {
        let i = crate::options::id("limit");
        let s = opts.state_mut(i);
        s.handled = true;
        s.value = new_limit;
    }
    Some(saved)
}

pub fn restore_limit(opts: &mut Options, saved: Option<String>) {
    if let Some(v) = saved {
        opts.off("limit");
        let s = opts.state_mut(crate::options::id("limit"));
        s.handled = true;
        s.value = v;
    }
}

struct Builder<'c, 'a> {
    cx: &'c mut Ctx<'a>,
    xacts: Vec<XactId>,
}

impl Builder<'_, '_> {
    fn new_xact(&mut self, payee: String, date: Date) -> XactId {
        let x = new_xact(self.cx, payee, Some(date));
        self.cx.journal.xacts[x].item.state = State::Cleared;
        self.xacts.push(x);
        x
    }

    fn add_post(&mut self, xid: XactId, account: AccountId, when: DateTime, price: &Amount) {
        let mut post = Post::new(account);
        post.xact = Some(xid);
        post.item.flags |= ITEM_GENERATED;
        post.item.date = Some(when.date());
        post.item.state = State::Cleared;
        post.amount = Some(price.clone());
        let j = &mut *self.cx.journal;
        j.posts.push(post);
        let id = j.posts.len() - 1;
        j.accounts[account].posts.push(id);
        j.xacts[xid].posts.push(id);
        self.cx.report.with_post(id, |x| x.datetime = Some(when));
    }
}

/// The base commodities to report: those of every posting amount, plus any commodity
/// whose only appearance is in price history; ordered by symbol.
fn reported_commodities(cx: &Ctx, bidirectional: bool) -> Vec<Commodity> {
    let mut set: BTreeMap<String, Commodity> = BTreeMap::new();
    for &x in &cx.journal.xact_list {
        for &p in &cx.journal.xacts[x].posts {
            let comm = match cx.journal.posts[p].amount.as_ref().and_then(|a| a.commodity()) {
                Some(c) => c.clone(),
                None => pool::null_commodity(),
            };
            if comm.flags() & commodity::NOMARKET != 0 {
                continue;
            }
            let base = comm.referent();
            set.entry(base.symbol().to_string()).or_insert(base);
        }
    }
    for (_, comm) in pool::commodities() {
        if comm.symbol().is_empty() || comm.flags() & commodity::NOMARKET != 0 {
            continue;
        }
        let base = comm.referent();
        if set.contains_key(base.symbol()) {
            continue;
        }
        if !base.map_prices(None, None, bidirectional).is_empty() {
            set.insert(base.symbol().to_string(), base);
        }
    }
    set.into_values().collect()
}

/// `report_t::commodities_report`: one synthetic transaction per (commodity, price
/// commodity) pair, run through the full chain in date order.
pub fn commodities_report(cx: &mut Ctx, base: Handler) -> Result<()> {
    let report = cx.report;
    let handler = chain_post_handlers(base, report, false)?;
    let mut handler = chain_pre_post_handlers(handler, report)?;

    let interval = if report.handled("period") {
        let ival = DateInterval::parse(report.opts.str("period")?)?;
        ival.duration.is_some().then_some(ival)
    } else {
        None
    };
    let latest = report.handled("latest");
    let bidirectional = report.handled("both-directions");

    let commodities = reported_commodities(cx, bidirectional);
    let mut b = Builder { cx, xacts: Vec::new() };
    for comm in &commodities {
        let account = b.cx.journal.find_account(comm.symbol())?;
        if latest {
            let Some((when, price)) = comm.map_prices(None, None, bidirectional).pop() else { continue };
            let x = b.new_xact(price.commodity().map(|c| c.symbol().to_string()).unwrap_or_default(), when.date());
            b.add_post(x, account, when, &price);
        } else if let Some(ival) = &interval {
            let mut periods: BTreeMap<Date, (DateTime, Amount)> = BTreeMap::new();
            for (when, price) in comm.map_prices(None, None, false) {
                let mut probe = ival.clone();
                if probe.find_period(when.date(), false, true)? {
                    if let Some(start) = probe.start {
                        periods.insert(start, (when, price));
                    }
                }
            }
            for (when, price) in periods.into_values() {
                let x = b.new_xact(price.commodity().map(|c| c.symbol().to_string()).unwrap_or_default(), when.date());
                b.add_post(x, account, when, &price);
            }
        } else {
            let mut by_symbol: BTreeMap<String, XactId> = BTreeMap::new();
            let mut seen_amounts: BTreeMap<(String, Date), Vec<Amount>> = BTreeMap::new();
            for (when, price) in comm.map_prices(None, None, bidirectional) {
                let symbol = price.commodity().map(|c| c.symbol().to_string()).unwrap_or_default();
                let d = when.date();
                let x = match by_symbol.get(&symbol) {
                    Some(&x) => x,
                    None => {
                        let x = b.new_xact(symbol.clone(), d);
                        by_symbol.insert(symbol.clone(), x);
                        x
                    }
                };
                let amounts = seen_amounts.entry((symbol.clone(), d)).or_default();
                if !amounts.contains(&price) {
                    amounts.push(price.clone());
                    b.add_post(x, account, when, &price);
                }
            }
        }
    }

    let mut xacts = std::mem::take(&mut b.xacts);
    let j = &*b.cx.journal;
    xacts.sort_by_key(|&x| j.xacts[x].item.date);
    let cx = b.cx;
    for x in xacts {
        let posts = cx.journal.xacts[x].posts.clone();
        for p in posts {
            if let Err(e) = handler.handle(cx, p) {
                add_error_context(&crate::journal::xact::item_context(&cx.journal.posts[p].item, "While handling posting"));
                return Err(e);
            }
        }
    }
    handler.flush(cx)
}

/// `pricemap [DATE]`: the price graph without the built-in commodities; with a date,
/// only edges holding a price at or before it.
pub fn pricemap(out: &mut String, moment: Option<DateTime>) {
    pool::with_history(|h| out.push_str(&h.graphviz(moment)));
}
