//! Posting and account functions whose value comes from report-time data (`xdata`):
//! running totals, compound values, display flags and the balance tree's layout.

use std::rc::Rc;

use crate::error::Result;
use crate::expr::builtins::simplified_or_zero;
use crate::expr::eval::CallArgs;
use crate::expr::op::Op;
use crate::expr::Env;
use crate::journal::post::{POST_MUST_BALANCE, POST_VIRTUAL};
use crate::journal::{AccountId, Journal, ObjRef, PostId};
use crate::value::Value;

use super::{Report, ACCOUNT_EXT_TO_DISPLAY, POST_EXT_COMPOUND, POST_EXT_DIRECT_AMT, POST_EXT_PAYEE_CHANGED, POST_EXT_VISITED};

/// `None` lets the plain journal function answer.
pub fn call(env: &mut Env, obj: ObjRef, name: &str, args: &mut CallArgs, locus: &mut Option<Rc<Op>>) -> Result<Option<Value>> {
    let Some(rep) = env.report else { return Ok(None) };
    let j = env.journal()?;
    match obj {
        ObjRef::Post(p) => post_fn(env, rep, j, p, name, args, locus),
        ObjRef::Account(a) => account_fn(rep, j, a, name, args, locus, env),
        _ => Ok(None),
    }
}

fn post_fn(
    env: &mut Env,
    rep: &Report,
    j: &Journal,
    p: PostId,
    name: &str,
    _args: &mut CallArgs,
    _locus: &mut Option<Rc<Op>>,
) -> Result<Option<Value>> {
    let has_x = rep.has_post_xdata(p);
    let x = rep.post(p);
    let amount = || j.posts[p].amount.clone().map(Value::Amount).unwrap_or(Value::Integer(0));
    Ok(Some(match name {
        "account" if x.account.is_some() && _args.is_empty() => {
            let a = x.account.expect("checked");
            if env.want_scope {
                Value::Scope(Some(ObjRef::Account(a)))
            } else {
                Value::String(j.fullname(a).to_string())
            }
        }
        "account_base" if x.account.is_some() => Value::String(j.accounts[x.account.expect("checked")].name.clone()),
        "depth" if x.account.is_some() => Value::Integer(j.accounts[x.account.expect("checked")].depth as i64),
        "a" | "amount" if x.flags & POST_EXT_COMPOUND != 0 => x.compound_value,
        "b" | "cost" if j.posts[p].cost.is_none() && x.flags & POST_EXT_COMPOUND != 0 => x.compound_value,
        "price"
            if j.posts[p].cost.is_none()
                && x.flags & POST_EXT_COMPOUND != 0
                && j.posts[p].amount.as_ref().is_some_and(|a| a.annotation().is_none_or(|ann| ann.price.is_none())) =>
        {
            x.compound_value
        }
        "commodity" if x.flags & POST_EXT_COMPOUND != 0 && !matches!(x.compound_value, Value::Sequence(_)) && _args.is_empty() => {
            match &x.compound_value {
                Value::Balance(b) if b.len() != 1 => return Ok(None),
                v => crate::expr::builtins::commodity_name(v)?,
            }
        }
        "total" | "O" => {
            if has_x && !x.total.is_null() {
                x.total
            } else {
                amount()
            }
        }
        "count" | "index" | "n" | "N" => Value::Integer(if has_x { x.count as i64 } else { 1 }),
        "payee_changed" => Value::Bool(x.flags & POST_EXT_PAYEE_CHANGED != 0),
        "use_direct_amount" => Value::Bool(x.flags & POST_EXT_DIRECT_AMT != 0),
        "value_date" => Value::Date(rep.post_value_date(j, p)),
        "d" | "date" => Value::Date(rep.post_date(j, p)),
        "datetime" => Value::DateTime(x.datetime.unwrap_or_else(|| crate::datetime::DateTime::from_date(rep.post_date(j, p)))),
        "display_account" => {
            let acct = rep.option_expr("display-account")?.calc(env)?;
            match acct {
                Value::String(s) => {
                    let post = &j.posts[p];
                    if post.has_flags(POST_VIRTUAL) {
                        if post.has_flags(POST_MUST_BALANCE) {
                            Value::String(format!("[{}]", s))
                        } else {
                            Value::String(format!("({})", s))
                        }
                    } else {
                        Value::String(s)
                    }
                }
                other => other,
            }
        }
        _ => return Ok(None),
    }))
}

/// `account_t::children_with_flags`: direct children that carry `flags` themselves or
/// through a descendant.
pub fn children_with_flags(rep: &Report, j: &Journal, a: AccountId, flags: u32) -> usize {
    j.accounts[a]
        .children
        .values()
        .filter(|&&c| rep.account_has(c, flags) || children_with_flags(rep, j, c, flags) > 0)
        .count()
}

/// Ancestors shown on their own line, which is how deep the account is indented.
fn display_depth(rep: &Report, j: &Journal, a: AccountId) -> usize {
    let mut depth = 0;
    let mut acct = j.accounts[a].parent;
    while let Some(id) = acct {
        if j.accounts[id].parent.is_none() {
            break;
        }
        if children_with_flags(rep, j, id, ACCOUNT_EXT_TO_DISPLAY) > 1 || rep.account_has(id, ACCOUNT_EXT_TO_DISPLAY) {
            depth += 1;
        }
        acct = j.accounts[id].parent;
    }
    depth
}

/// `account_t::partial_name`: the name with the elided (not displayed) parents prefixed.
pub fn partial_name(rep: &Report, j: &Journal, a: AccountId, flat: bool) -> String {
    let mut pname = j.accounts[a].name.clone();
    let mut acct = j.accounts[a].parent;
    while let Some(id) = acct {
        if j.accounts[id].parent.is_none() {
            break;
        }
        if !flat
            && (children_with_flags(rep, j, id, ACCOUNT_EXT_TO_DISPLAY) > 1 || rep.account_has(id, ACCOUNT_EXT_TO_DISPLAY))
        {
            break;
        }
        pname = format!("{}:{}", j.accounts[id].name, pname);
        acct = j.accounts[id].parent;
    }
    pname
}

fn account_fn(
    rep: &Report,
    j: &Journal,
    a: AccountId,
    name: &str,
    args: &mut CallArgs,
    locus: &mut Option<Rc<Op>>,
    env: &mut Env,
) -> Result<Option<Value>> {
    Ok(Some(match name {
        "total" => simplified_or_zero(rep.account_total(j, a)?),
        "amount" => simplified_or_zero(rep.account_amount(j, a)?),
        "date" | "d" => {
            fn family_latest(rep: &Report, j: &Journal, a: AccountId) -> Option<crate::datetime::Date> {
                let own = j.accounts[a].posts.iter().map(|&p| rep.post_date(j, p)).max();
                j.accounts[a].children.values().filter_map(|&c| family_latest(rep, j, c)).chain(own).max()
            }
            family_latest(rep, j, a).map(Value::Date).unwrap_or(Value::Null)
        }
        "latest_cleared" | "earliest" | "latest" => {
            let dates = j.accounts[a]
                .posts
                .iter()
                .filter(|&&p| name != "latest_cleared" || j.post_state(p) == crate::journal::item::State::Cleared)
                .map(|&p| rep.post_date(j, p));
            let date = if name == "earliest" { dates.min() } else { dates.max() };
            date.map(Value::Date).unwrap_or(Value::Null)
        }
        "depth_spacer" => Value::String("  ".repeat(display_depth(rep, j, a))),
        "depth_parent" => Value::Integer(display_depth(rep, j, a) as i64),
        "display_parent" => {
            let mut acct = j.accounts[a].parent;
            while let Some(id) = acct {
                if j.accounts[id].parent.is_none() {
                    break;
                }
                if children_with_flags(rep, j, id, ACCOUNT_EXT_TO_DISPLAY) > 1 || rep.account_has(id, ACCOUNT_EXT_TO_DISPLAY) {
                    return Ok(Some(Value::Scope(Some(ObjRef::Account(id)))));
                }
                acct = j.accounts[id].parent;
            }
            Value::Scope(j.accounts[a].parent.map(ObjRef::Account))
        }
        "has_children_to_display" => Value::Bool(children_with_flags(rep, j, a, ACCOUNT_EXT_TO_DISPLAY) > 0),
        "partial_account" => {
            let flat = args.has(env, 0, locus)? && args.get(env, 0, locus)?.to_boolean()?;
            Value::String(partial_name(rep, j, a, flat))
        }
        "subcount" => Value::Integer(visited_posts(rep, j, a) as i64),
        "count" => Value::Integer(family_count(rep, j, a) as i64),
        _ => return Ok(None),
    }))
}

fn visited_posts(rep: &Report, j: &Journal, a: AccountId) -> usize {
    j.accounts[a].posts.iter().filter(|&&p| rep.post_has(p, POST_EXT_VISITED)).count()
}

fn family_count(rep: &Report, j: &Journal, a: AccountId) -> usize {
    visited_posts(rep, j, a) + j.accounts[a].children.values().map(|&c| family_count(rep, j, c)).sum::<usize>()
}
