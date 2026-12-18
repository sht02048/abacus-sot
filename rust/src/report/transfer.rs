//! `transfer_details` (`--date`, `--account`, `--payee`, `--pivot`, `--pivot-only`): each
//! posting is copied into a copy of its transaction and one detail of the copy is
//! replaced by an expression's value.

use crate::datetime::Date;
use crate::error::{add_error_context, Error, Result};
use crate::expr::Expr;
use crate::journal::account::{ACCOUNT_GENERATED, ACCOUNT_TEMP};
use crate::journal::item::{ITEM_GENERATED, ITEM_TEMP};
use crate::journal::xact::XactKind;
use crate::journal::{AccountId, ObjRef, PostId};
use crate::value::Value;

use super::chain::{Ctx, Handler, PostHandler};

#[derive(Clone, Copy, PartialEq)]
pub enum Element {
    Date,
    Account,
    AccountReplace,
    Payee,
}

pub struct TransferDetails {
    which: Element,
    expr: Expr,
    next: Handler,
}

impl TransferDetails {
    pub fn new(which: Element, text: &str, next: Handler) -> Result<TransferDetails> {
        Ok(TransferDetails { which, expr: Expr::parse(text)?, next })
    }

    /// `--pivot TAG`: `"TAG:" + tag("TAG")`.
    pub fn pivot(which: Element, tag: &str, next: Handler) -> Result<TransferDetails> {
        Self::new(which, &format!("\"{0}:\" + tag(\"{0}\")", tag), next)
    }
}

fn value_to_date(v: &Value) -> Result<Date> {
    match v {
        Value::Date(d) => Ok(*d),
        Value::DateTime(t) => Ok(t.date()),
        Value::String(s) => crate::datetime::parse_date(s).map_err(Error::new),
        _ => {
            add_error_context(&format!("While converting {}:", v.to_string()));
            Err(Error::new(format!("Cannot convert {} to a date", v.label())))
        }
    }
}

/// `create_temp_account_from_path`: the first segment is found or made (temporary)
/// below the master account, the rest below it.
pub(super) fn temp_account_from_path(cx: &mut Ctx, path: &str) -> Result<AccountId> {
    let master = cx.journal.master;
    let mut account: Option<AccountId> = None;
    for name in path.split(':') {
        account = Some(match account {
            Some(a) => cx.journal.find_account_from(a, name, true)?.expect("auto-created"),
            None => match cx.journal.find_account_from(master, name, false)? {
                Some(a) => a,
                None => {
                    let a = cx.journal.find_account_from(master, name, true)?.expect("auto-created");
                    cx.journal.accounts[a].flags |= ACCOUNT_TEMP;
                    a
                }
            },
        });
    }
    Ok(account.expect("a path has a segment"))
}

impl TransferDetails {
    fn calc(&self, cx: &Ctx, expr: &Expr, post: PostId) -> Result<Value> {
        let mut env = cx.report.env(cx.journal);
        env.push_obj(ObjRef::Post(post));
        expr.calc(&mut env)
    }
}

impl PostHandler for TransferDetails {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let orig_xact = cx.journal.posts[post].xact.expect("posting in a transaction");
        let mut xact = cx.journal.xacts[orig_xact].clone();
        // The original's transaction copy starts without postings.
        xact.posts.clear();
        xact.item.flags |= ITEM_TEMP;
        xact.item.date = Some(cx.report.post_date(cx.journal, post));
        let xid = cx.journal.xacts.len();
        cx.journal.xacts.push(xact);

        let mut temp = cx.journal.posts[post].clone();
        temp.xact = Some(xid);
        temp.item.flags |= ITEM_TEMP;
        let account = temp.account;
        let tid = cx.journal.posts.len();
        cx.journal.posts.push(temp);
        cx.journal.xacts[xid].posts.push(tid);
        cx.journal.accounts[account].posts.push(tid);
        if cx.report.has_post_xdata(post) {
            let x = cx.report.post(post);
            cx.report.with_post(tid, |t| *t = x);
        }

        let substitute = self.calc(cx, &self.expr, tid)?;
        if !substitute.is_null() {
            match self.which {
                Element::Date => cx.journal.posts[tid].item.date = Some(value_to_date(&substitute)?),
                Element::Account | Element::AccountReplace => {
                    let mut name = substitute.to_string();
                    if let Some(prop) = name.strip_suffix(':').filter(|_| !name.is_empty()) {
                        let prop = prop.to_string();
                        let found = Expr::parse(&prop).and_then(|e| self.calc(cx, &e, tid));
                        crate::error::error_context();
                        if let Ok(v) = found {
                            if !v.is_null() {
                                let s = v.to_string();
                                if !s.is_empty() {
                                    name = format!("{}:{}", prop, s);
                                }
                            }
                        }
                    }
                    if !name.is_empty() && !name.ends_with(':') {
                        let prev = cx.journal.posts[tid].account;
                        cx.journal.accounts[prev].posts.retain(|&p| p != tid);
                        if self.which == Element::Account {
                            name = format!("{}:{}", name, cx.journal.fullname(prev));
                        }
                        let new_account = temp_account_from_path(cx, &name)?;
                        cx.journal.posts[tid].account = new_account;
                        cx.journal.accounts[new_account].posts.push(tid);
                        let flags = cx.journal.accounts[prev].flags;
                        cx.journal.accounts[new_account].flags |= flags;
                        let prev_x = cx.report.account(prev).flags;
                        cx.report.with_account(new_account, |a| a.flags |= prev_x);
                    }
                }
                Element::Payee => {
                    if let XactKind::Plain { payee, .. } = &mut cx.journal.xacts[xid].kind {
                        *payee = substitute.to_string();
                    }
                }
            }
        }
        self.next.handle(cx, tid)
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.next.flush(cx)
    }
}

/// `rewrite_posts` (`--payee-rewrite`, `--account-rewrite`): the first matching rule of
/// each kind gives a posting a copied transaction with the new payee and/or a temporary
/// account at the new path.
pub struct RewritePosts {
    next: Handler,
}

impl RewritePosts {
    pub fn new(next: Handler) -> RewritePosts {
        RewritePosts { next }
    }
}

impl PostHandler for RewritePosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let orig_xact = cx.journal.posts[post].xact.expect("posting in a transaction");
        let payee = cx.journal.xacts[orig_xact].payee().to_string();
        let new_payee =
            cx.journal.payee_rewrite_mappings.iter().find(|(m, _)| m.is_match(&payee)).map(|(_, r)| r.clone());
        let fullname = cx.journal.fullname(cx.journal.posts[post].account).to_string();
        let new_account =
            cx.journal.account_rewrite_mappings.iter().find(|(m, _)| m.is_match(&fullname)).map(|(_, r)| r.clone());
        let new_payee = new_payee.filter(|p| !p.is_empty());
        let new_account = new_account.filter(|a| !a.is_empty());
        if new_payee.is_none() && new_account.is_none() {
            return self.next.handle(cx, post);
        }

        let mut xact = cx.journal.xacts[orig_xact].clone();
        xact.posts.clear();
        xact.item.flags |= ITEM_TEMP;
        xact.item.date = Some(cx.report.post_date(cx.journal, post));
        if let (Some(p), XactKind::Plain { payee, .. }) = (&new_payee, &mut xact.kind) {
            *payee = p.clone();
        }
        let xid = cx.journal.xacts.len();
        cx.journal.xacts.push(xact);

        let mut temp = cx.journal.posts[post].clone();
        temp.xact = Some(xid);
        temp.item.flags |= ITEM_TEMP;
        let prev = temp.account;
        let tid = cx.journal.posts.len();
        cx.journal.posts.push(temp);
        cx.journal.xacts[xid].posts.push(tid);
        if cx.report.has_post_xdata(post) {
            let x = cx.report.post(post);
            cx.report.with_post(tid, |t| *t = x);
        }
        match new_account {
            Some(path) => {
                let account = temp_account_from_path(cx, &path)?;
                cx.journal.posts[tid].account = account;
                cx.journal.accounts[account].posts.push(tid);
                let flags = cx.journal.accounts[prev].flags;
                cx.journal.accounts[account].flags |= flags;
                if cx.report.has_account_xdata(prev) {
                    let prev_x = cx.report.account(prev).flags;
                    cx.report.with_account(account, |a| a.flags |= prev_x);
                }
            }
            None => cx.journal.accounts[prev].posts.push(tid),
        }
        self.next.handle(cx, tid)
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.next.flush(cx)
    }
}

/// `inject_posts` (`--inject TAG,...`): a posting or, once per transaction, its
/// transaction carrying a tag with a value is preceded by a generated posting of that
/// value to a temporary account named after the tag. As in the original, the generated
/// posting stays listed under the source posting's account.
pub struct InjectPosts {
    tags: Vec<(String, Option<AccountId>, std::collections::HashSet<crate::journal::XactId>)>,
    next: Handler,
}

impl InjectPosts {
    pub fn new(list: &str, next: Handler) -> InjectPosts {
        let tags = list.split(',').filter(|t| !t.is_empty()).map(|t| (t.to_string(), None, Default::default())).collect();
        InjectPosts { tags, next }
    }
}

impl PostHandler for InjectPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        for i in 0..self.tags.len() {
            if self.tags[i].1.is_none() {
                let account = temp_account_from_path(cx, &self.tags[i].0)?;
                cx.journal.accounts[account].flags |= ACCOUNT_GENERATED;
                self.tags[i].1 = Some(account);
            }
        }
        let orig_xact = cx.journal.posts[post].xact.expect("posting in a transaction");
        for (tag, account, seen) in &mut self.tags {
            let mut value = cx.journal.posts[post].item.get_tag(tag).and_then(|t| t.value.clone());
            if value.is_none() && !seen.contains(&orig_xact) {
                value = cx.journal.xacts[orig_xact].item.get_tag(tag).and_then(|t| t.value.clone());
                if value.is_some() {
                    seen.insert(orig_xact);
                }
            }
            let Some(value) = value else { continue };

            let mut xact = cx.journal.xacts[orig_xact].clone();
            xact.posts.clear();
            xact.item.flags |= ITEM_TEMP | ITEM_GENERATED;
            xact.item.date = Some(cx.report.post_date(cx.journal, post));
            let xid = cx.journal.xacts.len();
            cx.journal.xacts.push(xact);

            let mut temp = cx.journal.posts[post].clone();
            temp.xact = Some(xid);
            temp.item.flags |= ITEM_TEMP | ITEM_GENERATED;
            let source_account = temp.account;
            temp.account = account.expect("created above");
            temp.amount = Some(value.to_amount()?);
            let tid = cx.journal.posts.len();
            cx.journal.posts.push(temp);
            cx.journal.xacts[xid].posts.push(tid);
            cx.journal.accounts[source_account].posts.push(tid);
            self.next.handle(cx, tid)?;
        }
        self.next.handle(cx, post)
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.next.flush(cx)
    }
}

