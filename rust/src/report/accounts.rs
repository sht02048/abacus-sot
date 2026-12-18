//! Account totals over the visited postings and `format_accounts`, the balance tree
//! output (which accounts get a line, then the total under a separator).

use crate::error::Result;
use crate::format::Format;
use crate::journal::account::ACCOUNT_KNOWN;
use crate::journal::{AccountId, Journal, ObjRef};
use crate::value::Value;

use super::group::{ChainFactory, PostFlush, PostSplitter};
use super::chain::{self, Ctx, IgnorePosts};
use super::posts::{pad_left, split_format, write_with_append};
use super::sort::SortOrder;
use super::{add_or_set_value, Report, ACCOUNT_EXT_DISPLAYED, ACCOUNT_EXT_TO_DISPLAY, ACCOUNT_EXT_VISITED, POST_EXT_VISITED};

impl Report<'_> {
    /// `account_t::amount()`: the account's own visited postings.
    pub fn account_amount(&self, j: &Journal, a: AccountId) -> Result<Value> {
        let x = self.account(a);
        if x.flags & ACCOUNT_EXT_VISITED == 0 {
            return Ok(Value::Null);
        }
        if let Some(v) = x.amount {
            return Ok(v);
        }
        let mut total = Value::Null;
        for &p in j.accounts[a].posts.iter().chain(x.reported_posts.iter()) {
            if self.post_has(p, POST_EXT_VISITED) {
                add_or_set_value(&mut total, &self.post_value(j, p))?;
            }
        }
        self.with_account(a, |x| x.amount = Some(total.clone()));
        Ok(total)
    }

    /// `account_t::total()`: the account and all its descendants.
    pub fn account_total(&self, j: &Journal, a: AccountId) -> Result<Value> {
        if let Some(v) = self.account(a).total {
            return Ok(v);
        }
        let mut total = Value::Null;
        for &c in j.accounts[a].children.values() {
            let t = self.account_total(j, c)?;
            if !t.is_null() {
                add_or_set_value(&mut total, &t)?;
            }
        }
        let own = self.account_amount(j, a)?;
        if !own.is_null() {
            add_or_set_value(&mut total, &own)?;
        }
        self.with_account(a, |x| x.total = Some(total.clone()));
        Ok(total)
    }
}

pub struct FormatAccounts {
    account_line: Format,
    total_line: Format,
    separator: Format,
    prepend: Option<Format>,
    prepend_width: usize,
    append: Option<Format>,
    posted: Vec<AccountId>,
}

impl FormatAccounts {
    pub fn new(fmt: &str, prepend: Option<&str>, prepend_width: usize, append: Option<&str>) -> Result<FormatAccounts> {
        let (account_line, total_line, separator) = match fmt.find("%/") {
            Some(_) => split_format(fmt)?,
            None => {
                let first = Format::parse(fmt)?;
                let total = Format::parse_with(fmt, Some(&first))?;
                (first, total, None)
            }
        };
        Ok(FormatAccounts {
            account_line,
            total_line,
            separator: separator.unwrap_or_default(),
            prepend: prepend.map(Format::parse).transpose()?,
            prepend_width,
            append: append.map(Format::parse).transpose()?,
            posted: Vec::new(),
        })
    }

    pub fn add(&mut self, a: AccountId) {
        self.posted.push(a);
    }

    fn eval(cx: &Ctx, fmt: &Format, a: AccountId) -> Result<String> {
        let mut env = cx.report.env(cx.journal);
        env.push_obj(ObjRef::Account(a));
        fmt.calc(&mut env)
    }

    fn predicate(cx: &Ctx, option: &str, a: AccountId) -> Result<bool> {
        let expr = cx.report.value_expr(option)?;
        let mut env = cx.report.env(cx.journal);
        env.push_obj(ObjRef::Account(a));
        expr.calc(&mut env)?.strip_annotations().to_boolean()
    }

    fn post_account(&mut self, cx: &mut Ctx, a: AccountId, flat: bool) -> Result<usize> {
        if !flat {
            if let Some(parent) = cx.journal.accounts[a].parent {
                self.post_account(cx, parent, flat)?;
            }
        }
        let rep = cx.report;
        if !rep.account_has(a, ACCOUNT_EXT_TO_DISPLAY) || rep.account_has(a, ACCOUNT_EXT_DISPLAYED) {
            return Ok(0);
        }
        rep.with_account(a, |x| x.flags |= ACCOUNT_EXT_DISPLAYED);
        rep.emit_group_title(cx.journal, ObjRef::Account(a), cx.out)?;
        if let Some(prepend) = &self.prepend {
            let text = Self::eval(cx, prepend, a)?;
            cx.out.push_str(&pad_left(&text, self.prepend_width));
        }
        let text = Self::eval(cx, &self.account_line, a)?;
        write_with_append(cx, text, self.append.as_ref(), ObjRef::Account(a))?;
        Ok(1)
    }

    fn mark_accounts(&self, cx: &mut Ctx, a: AccountId, flat: bool, collapsed_by_ancestor: bool) -> Result<(usize, usize)> {
        let rep = cx.report;
        let has_parent = cx.journal.accounts[a].parent.is_some();
        let collapse_here = rep.handled("collapse-if") && has_parent && Self::predicate(cx, "collapse-if", a)?;
        let descendants_collapsed = collapsed_by_ancestor || collapse_here;
        let mut visited = 0;
        let mut to_display = 0;
        let children: Vec<AccountId> = cx.journal.accounts[a].children.values().copied().collect();
        for c in children {
            let (v, d) = self.mark_accounts(cx, c, flat, descendants_collapsed)?;
            visited += v;
            to_display += d;
        }
        let self_visited = rep.account_has(a, ACCOUNT_EXT_VISITED);
        let known_empty_admit = |cx: &mut Ctx| -> Result<bool> {
            if !rep.handled("empty") || !cx.journal.accounts[a].has_flags(ACCOUNT_KNOWN) {
                return Ok(false);
            }
            if !rep.handled("limit") {
                return Ok(true);
            }
            Self::predicate(cx, "limit", a)
        };
        if has_parent
            && (self_visited || (!flat && visited > 0) || (flat && visited > 0 && to_display == 0) || known_empty_admit(cx)?)
        {
            if !collapsed_by_ancestor {
                let has_posts = !cx.journal.accounts[a].posts.is_empty();
                let show = if (!flat && to_display > 1) || (!flat && to_display == 1 && has_posts) {
                    true
                } else if flat || to_display != 1 || self_visited {
                    let nonzero = rep.handled("empty") || {
                        let mut env = rep.env(cx.journal);
                        env.push_obj(ObjRef::Account(a));
                        let total = super::functions::call(
                            &mut env,
                            "display_total",
                            &mut crate::expr::eval::CallArgs::empty(),
                            &mut None,
                        )?;
                        rep.display_value(&total).to_boolean()?
                    };
                    nonzero && (!rep.handled("display") || Self::predicate(cx, "display", a)?)
                } else {
                    false
                };
                if show {
                    rep.with_account(a, |x| x.flags |= ACCOUNT_EXT_TO_DISPLAY);
                    to_display = 1;
                }
            }
            visited = 1;
        }
        Ok((visited, to_display))
    }

    pub fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        let flat = cx.report.handled("flat");
        let master = cx.journal.master;
        self.mark_accounts(cx, master, flat, false)?;
        let mut displayed = 0;
        for a in std::mem::take(&mut self.posted) {
            displayed += self.post_account(cx, a, flat)?;
        }
        if displayed > 1 && !cx.report.handled("no-total") && !cx.report.handled("percent") {
            let text = Self::eval(cx, &self.separator, master)?;
            cx.out.push_str(&text);
            if let Some(prepend) = &self.prepend {
                let text = Self::eval(cx, prepend, master)?;
                cx.out.push_str(&pad_left(&text, self.prepend_width));
            }
            let text = Self::eval(cx, &self.total_line, master)?;
            write_with_append(cx, text, self.append.as_ref(), ObjRef::Account(master))?;
        }
        Ok(())
    }
}

fn push_accounts(j: &Journal, a: AccountId, out: &mut Vec<AccountId>) {
    for &c in j.accounts[a].children.values() {
        out.push(c);
        push_accounts(j, c, out);
    }
}

/// `sorted_accounts_iterator`: siblings sorted, each followed by its own subtree; with
/// `--flat` every account below `a` in one sorted list.
fn push_sorted_accounts(cx: &Ctx, order: &mut SortOrder<AccountId>, a: AccountId, flat: bool, out: &mut Vec<AccountId>) -> Result<()> {
    let mut level = Vec::new();
    if flat {
        push_accounts(cx.journal, a, &mut level);
    } else {
        level.extend(cx.journal.accounts[a].children.values().copied());
    }
    order.sort_accounts(cx, &mut level)?;
    for c in level {
        out.push(c);
        if !flat {
            push_sorted_accounts(cx, order, c, flat, out)?;
        }
    }
    Ok(())
}

/// `report_t::accounts_report`: totals the matching postings into their accounts, then
/// hands every account (depth first, by name or by `--sort`) to `format_accounts`.
/// Walks the account tree (sorted with `--sort`) into `handler` and prints it.
fn flush_accounts(cx: &mut Ctx, handler: &mut FormatAccounts) -> Result<()> {
    let mut accounts = Vec::new();
    if cx.report.handled("sort") {
        let mut order = SortOrder::new(cx.report.opts.str("sort")?)?;
        push_sorted_accounts(cx, &mut order, cx.journal.master, cx.report.handled("flat"), &mut accounts)?;
    } else {
        push_accounts(cx.journal, cx.journal.master, &mut accounts);
    }
    for a in accounts {
        if cx.report.handled("display") && !FormatAccounts::predicate(cx, "display", a)? {
            continue;
        }
        handler.add(a);
    }
    handler.flush(cx)
}

pub fn accounts_report(cx: &mut Ctx, mut handler: FormatAccounts) -> Result<()> {
    if cx.report.handled("group-by") {
        let text = cx.report.opts.str("group-by")?.to_string();
        let shared = std::rc::Rc::new(std::cell::RefCell::new(handler));
        let factory: ChainFactory = Box::new(|cx: &Ctx| chain::chain_post_handlers(Box::new(IgnorePosts), cx.report, true));
        let postflush: PostFlush = Box::new(move |cx: &mut Ctx| {
            flush_accounts(cx, &mut shared.borrow_mut())?;
            if cx.report.handled("group-by-cumulative") {
                cx.report.clear_display_state();
            } else {
                cx.report.clear_xdata();
            }
            Ok(())
        });
        let splitter = PostSplitter::new(&text, factory, Some(postflush))?;
        let mut chain = chain::chain_pre_post_handlers(cx, Box::new(splitter))?;
        return chain::pass_down_posts(cx, &mut chain);
    }
    let base = chain::chain_post_handlers(Box::new(IgnorePosts), cx.report, true)?;
    let mut chain = chain::chain_pre_post_handlers(cx, base)?;
    chain::pass_down_posts(cx, &mut chain)?;
    flush_accounts(cx, &mut handler)
}
