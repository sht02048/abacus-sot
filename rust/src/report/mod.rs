//! Report scope: the state a report command keeps while it runs (the original `report_t`
//! as an expression scope, plus the per-posting and per-account `xdata`).
//!
//! `chain` drives postings through filters into an output handler; `posts` (register),
//! `accounts` (balance) and `print` are the handlers; `functions` are the report-level
//! expression functions (`justify`, `scrub`, `display_total`, option values, ...).

pub mod accounts;
pub mod anon;
pub mod args;
pub mod budget;
pub mod chain;
pub mod command;
pub mod convert;
pub mod csvread;
pub mod draft;
pub mod emacs;
pub mod equity;
pub mod filters;
pub mod functions;
pub mod group;
pub mod lists;
pub mod lookup;
pub mod posts;
pub mod precmd;
pub mod prices;
pub mod print;
pub mod revalue;
pub mod scoped;
pub mod select;
pub mod sort;
pub mod stats;
pub mod subtotal;
pub mod transfer;
pub mod xml;

use std::cell::RefCell;
use std::collections::HashMap;

use crate::annotate::KeepDetails;
use crate::datetime::Date;
use crate::error::Result;
use crate::expr::{Env, Expr};
use crate::journal::{AccountId, Journal, ObjRef, PostId};
use crate::options::Options;
use crate::value::Value;

pub const POST_EXT_RECEIVED: u32 = 0x0001;
pub const POST_EXT_HANDLED: u32 = 0x0002;
pub const POST_EXT_DISPLAYED: u32 = 0x0004;
pub const POST_EXT_DIRECT_AMT: u32 = 0x0008;
pub const POST_EXT_SORT_CALC: u32 = 0x0010;
pub const POST_EXT_COMPOUND: u32 = 0x0020;
pub const POST_EXT_VISITED: u32 = 0x0040;
pub const POST_EXT_MATCHES: u32 = 0x0080;
pub const POST_EXT_CONSIDERED: u32 = 0x0100;
pub const POST_EXT_PAYEE_CHANGED: u32 = 0x0200;
pub const POST_EXT_DISPLAY_TOTAL_CACHED: u32 = 0x0400;

pub const ACCOUNT_EXT_SORT_CALC: u32 = 0x01;
pub const ACCOUNT_EXT_HAS_NON_VIRTUALS: u32 = 0x02;
pub const ACCOUNT_EXT_HAS_UNB_VIRTUALS: u32 = 0x04;
pub const ACCOUNT_EXT_AUTO_VIRTUALIZE: u32 = 0x08;
pub const ACCOUNT_EXT_VISITED: u32 = 0x10;
pub const ACCOUNT_EXT_MATCHING: u32 = 0x20;
pub const ACCOUNT_EXT_TO_DISPLAY: u32 = 0x40;
pub const ACCOUNT_EXT_DISPLAYED: u32 = 0x80;

/// A posting's report-time data (`post_t::xdata_t`).
#[derive(Clone, Debug, Default)]
pub struct PostX {
    pub flags: u32,
    pub visited_value: Value,
    pub compound_value: Value,
    pub total: Value,
    pub display_total: Value,
    pub count: usize,
    pub date: Option<Date>,
    pub value_date: Option<Date>,
    pub datetime: Option<crate::datetime::DateTime>,
    /// `set_reported_account`: the account the posting is shown under.
    pub account: Option<AccountId>,
}

/// An account's report-time data (`account_t::xdata_t`).
#[derive(Clone, Debug, Default)]
pub struct AccountX {
    pub flags: u32,
    /// Generated postings attributed to the account (`reported_posts`).
    pub reported_posts: Vec<PostId>,
    pub amount: Option<Value>,
    pub total: Option<Value>,
}

pub struct Report<'s> {
    pub opts: &'s Options,
    /// Valuation moment: `--now`, or the day before `--end`.
    pub terminus: crate::datetime::DateTime,
    /// Earliest `--begin`/`--period` date, where budget periods start.
    pub origin: Option<Date>,
    pub budget_flags: u8,
    posts: RefCell<HashMap<PostId, PostX>>,
    accounts: RefCell<HashMap<AccountId, AccountX>>,
    exprs: RefCell<HashMap<String, Expr>>,
    /// `--group-by` title waiting for the next line a formatter writes.
    pub group_title: RefCell<Option<String>>,
    pub first_group_title: std::cell::Cell<bool>,
}

/// `add_or_set_value` for any value.
pub fn add_or_set_value(lhs: &mut Value, rhs: &Value) -> Result<()> {
    if lhs.is_null() {
        *lhs = rhs.clone();
    } else if !rhs.is_null() {
        *lhs = lhs.add(rhs)?;
    }
    Ok(())
}

impl<'s> Report<'s> {
    pub fn new(opts: &'s Options) -> Report<'s> {
        Report {
            opts,
            terminus: crate::datetime::current_time(),
            origin: None,
            budget_flags: crate::options::BUDGET_NO_BUDGET,
            posts: RefCell::new(HashMap::new()),
            accounts: RefCell::new(HashMap::new()),
            exprs: RefCell::new(HashMap::new()),
            group_title: RefCell::new(None),
            first_group_title: std::cell::Cell::new(true),
        }
    }

    pub fn handled(&self, name: &str) -> bool {
        self.opts.handled(name)
    }

    /// An expression scope bound to this report over `journal`.
    pub fn env<'a>(&'a self, journal: &'a Journal) -> Env<'a> {
        let mut env = Env::new(journal);
        env.report = Some(self);
        env.push_obj(ObjRef::Report);
        env
    }

    /// The expression of a merged-expression option (`amount`, `total`, `display-amount`,
    /// `display-total`, `display-account`), parsed once.
    pub fn option_expr(&self, name: &str) -> Result<Expr> {
        if let Some(e) = self.exprs.borrow().get(name) {
            return Ok(e.clone());
        }
        let mut e = Expr::parse(&self.opts.expr(name).text())?;
        e.merged = true;
        self.exprs.borrow_mut().insert(name.to_string(), e.clone());
        Ok(e)
    }

    /// A predicate or other option whose value is an expression (`limit`, `bold-if`, ...).
    pub fn value_expr(&self, name: &str) -> Result<Expr> {
        let key = format!("value:{}", name);
        if let Some(e) = self.exprs.borrow().get(&key) {
            return Ok(e.clone());
        }
        let e = Expr::parse(self.opts.value(name))?;
        self.exprs.borrow_mut().insert(key, e.clone());
        Ok(e)
    }

    pub fn what_to_keep(&self) -> KeepDetails {
        let lots = self.handled("lots") || self.handled("lots-actual");
        KeepDetails::new(
            lots || self.handled("lot-prices"),
            lots || self.handled("lot-dates"),
            lots || self.handled("lot-notes"),
            self.handled("lots-actual"),
        )
    }

    /// `display_value`: annotations stripped, and unreduced unless `--base`/`-X`.
    pub fn display_value(&self, v: &Value) -> Value {
        let stripped = v.strip_annotations_keeping(&self.what_to_keep());
        if self.handled("base") || self.handled("exchange") {
            stripped
        } else {
            unreduced(&stripped)
        }
    }

    pub fn post(&self, id: PostId) -> PostX {
        self.posts.borrow().get(&id).cloned().unwrap_or_default()
    }

    pub fn has_post_xdata(&self, id: PostId) -> bool {
        self.posts.borrow().contains_key(&id)
    }

    pub fn with_post<R>(&self, id: PostId, f: impl FnOnce(&mut PostX) -> R) -> R {
        f(self.posts.borrow_mut().entry(id).or_default())
    }

    pub fn post_has(&self, id: PostId, flags: u32) -> bool {
        self.posts.borrow().get(&id).is_some_and(|x| x.flags & flags == flags)
    }

    pub fn account(&self, id: AccountId) -> AccountX {
        self.accounts.borrow().get(&id).cloned().unwrap_or_default()
    }

    /// `journal_t::clear_xdata`: forget every posting's and account's report state.
    pub fn clear_xdata(&self) {
        self.posts.borrow_mut().clear();
        self.accounts.borrow_mut().clear();
    }

    /// `account_t::clear_display_state` over every account: display flags and the tree
    /// totals are reset while visited postings still count.
    pub fn clear_display_state(&self) {
        for x in self.accounts.borrow_mut().values_mut() {
            x.flags = ACCOUNT_EXT_VISITED;
            x.amount = None;
            x.total = None;
        }
    }

    /// Prints a pending `--group-by` title through `--group-title-format`, with a blank
    /// line before every title but the first.
    pub fn emit_group_title(&self, journal: &Journal, obj: ObjRef, out: &mut String) -> Result<()> {
        let Some(title) = self.group_title.borrow_mut().take() else { return Ok(()) };
        if !self.first_group_title.replace(false) {
            out.push('\n');
        }
        let fmt = crate::format::Format::parse(self.opts.value("group-title-format"))?;
        let mut env = self.env(journal);
        env.push_obj(obj);
        env.push_value(Value::String(title));
        out.push_str(&fmt.calc(&mut env)?);
        Ok(())
    }

    pub fn has_account_xdata(&self, id: AccountId) -> bool {
        self.accounts.borrow().contains_key(&id)
    }

    pub fn with_account<R>(&self, id: AccountId, f: impl FnOnce(&mut AccountX) -> R) -> R {
        f(self.accounts.borrow_mut().entry(id).or_default())
    }

    pub fn account_has(&self, id: AccountId, flags: u32) -> bool {
        self.accounts.borrow().get(&id).is_some_and(|x| x.flags & flags == flags)
    }

    /// `post_t::reported_account()`.
    pub fn reported_account(&self, journal: &Journal, id: PostId) -> AccountId {
        self.posts.borrow().get(&id).and_then(|x| x.account).unwrap_or(journal.posts[id].account)
    }

    /// `post_t::set_reported_account`.
    pub fn set_reported_account(&self, id: PostId, account: AccountId) {
        self.with_post(id, |x| x.account = Some(account));
        self.with_account(account, |x| x.reported_posts.push(id));
    }

    /// `post_t::date()`: an xdata date override, else the journal's date.
    pub fn post_date(&self, journal: &Journal, id: PostId) -> Date {
        self.posts.borrow().get(&id).and_then(|x| x.date).unwrap_or_else(|| journal.post_date(id))
    }

    pub fn post_value_date(&self, journal: &Journal, id: PostId) -> Date {
        self.posts.borrow().get(&id).and_then(|x| x.value_date).unwrap_or_else(|| self.post_date(journal, id))
    }

    /// `post_t::add_to_value` without an expression: the compound value, the visited
    /// value, or the amount.
    pub fn post_value(&self, journal: &Journal, id: PostId) -> Value {
        let x = self.post(id);
        if x.flags & POST_EXT_COMPOUND != 0 {
            return x.compound_value;
        }
        if x.flags & POST_EXT_VISITED != 0 && !x.visited_value.is_null() {
            return x.visited_value;
        }
        journal.posts[id].amount.clone().map(Value::Amount).unwrap_or(Value::Null)
    }

    /// `post_t::add_to_value(value, amount_expr)`.
    pub fn post_amount_expr_value(&self, journal: &Journal, id: PostId) -> Result<Value> {
        let x = self.post(id);
        if x.flags & POST_EXT_COMPOUND != 0 {
            return Ok(x.compound_value);
        }
        let expr = self.option_expr("amount")?;
        if expr.text == "amount" || expr.text == "a" {
            return Ok(journal.posts[id].amount.clone().map(Value::Amount).unwrap_or(Value::Integer(0)));
        }
        let mut env = self.env(journal);
        env.push_obj(ObjRef::Post(id));
        expr.calc(&mut env)
    }
}

/// `value_t::unreduced`.
pub fn unreduced(v: &Value) -> Value {
    match v {
        Value::Amount(a) => Value::Amount(a.unreduced()),
        Value::Balance(b) => {
            // Rebuilt by addition, as the original does, so zero entries drop out.
            let mut t = crate::balance::Balance::new();
            t.lot_order = b.lot_order;
            for a in b.amounts() {
                t.add_amount(&a.unreduced()).expect("same commodity");
            }
            Value::Balance(t)
        }
        Value::Sequence(s) => Value::Sequence(s.iter().map(unreduced).collect()),
        other => other.clone(),
    }
}
