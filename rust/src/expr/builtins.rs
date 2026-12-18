use std::rc::Rc;

use crate::datetime::{current_date, current_time};
use crate::error::{Error, Result};
use crate::journal::item::{Item, State, ITEM_GENERATED};
use crate::journal::post::{POST_CALCULATED, POST_COST_CALCULATED, POST_MUST_BALANCE, POST_VIRTUAL};
use crate::journal::{AccountId, Journal, ObjRef};
use crate::value::{add_or_set, Value};

use super::eval::{calc, CallArgs, Env, Frame};
use super::op::{Func, Op};

const POST_NAMES: &[&str] = &[
    "a", "amount", "account", "account_base", "any", "all", "b", "code", "cost", "calculated", "commodity", "d",
    "date", "depth", "has_cost", "note", "p", "payee", "post", "price", "real", "virtual", "xact", "generated",
    "total", "count", "index", "n", "N", "O", "R", "payee_changed", "display_account", "value_date", "use_direct_amount", "datetime",
];
const XACT_NAMES: &[&str] = &["p", "payee", "code", "magnitude", "any", "all", "d", "date", "note"];
const ITEM_NAMES: &[&str] = &[
    "actual", "aux_date", "beg_line", "beg_pos", "cleared", "end_line", "end_pos", "effective_date", "filename",
    "has_tag", "has_meta", "meta", "pending", "primary_date", "status", "state", "seq", "tag", "uncleared", "uuid",
    "comment", "note", "date", "d",
];
const ACCOUNT_NAMES: &[&str] = &[
    "amount", "account", "account_base", "depth", "has_tag", "has_meta", "meta", "tag", "note", "parent", "total",
    "count", "subcount", "is_account", "depth_spacer", "depth_parent", "partial_account", "has_children_to_display",
    "display_parent", "use_direct_amount", "latest_cleared", "earliest", "latest",
];
const GLOBAL_NAMES: &[&str] = &[
    "account", "min", "max", "abs", "now", "today", "str", "int", "quantity", "roundto", "floor", "ceiling",
    "strip", "is_seq", "to_amount", "to_string", "to_int", "to_boolean", "to_date",
];

/// `commodity(x)`: the base symbol (unquoted) of a single-commodity value; a
/// balance of several commodities gives an empty name. The original returns a
/// commodity value whose string form is this symbol.
pub fn commodity_name(v: &Value) -> Result<Value> {
    let name = match v {
        Value::Balance(b) if b.len() == 1 => b.amounts().next().and_then(|a| a.commodity()).map(|c| c.base_symbol().to_string()),
        Value::Balance(_) => None,
        other => other.to_amount()?.commodity().map(|c| c.base_symbol().to_string()),
    };
    Ok(Value::String(name.unwrap_or_default()))
}

pub fn lookup_obj(env: &Env, obj: ObjRef, name: &str) -> Option<Rc<Op>> {
    let known = match obj {
        ObjRef::Post(_) => POST_NAMES.contains(&name) || ITEM_NAMES.contains(&name),
        ObjRef::Xact(x) => {
            let plain = env.journal.is_some_and(|j| j.xacts[x].is_plain());
            (plain && XACT_NAMES.contains(&name)) || ITEM_NAMES.contains(&name)
        }
        ObjRef::Account(_) => ACCOUNT_NAMES.contains(&name),
        ObjRef::Report => false,
    };
    known.then(|| Op::function(name, Some(obj)))
}

pub fn lookup_global(name: &str) -> Option<Rc<Op>> {
    GLOBAL_NAMES.contains(&name).then(|| Op::function(name, None))
}

fn arg(env: &mut Env, args: &mut CallArgs, i: usize, locus: &mut Option<Rc<Op>>) -> Result<Value> {
    args.opt(env, i, locus)
}

pub fn simplified_or_zero(v: Value) -> Value {
    match v {
        Value::Null => Value::Integer(0),
        Value::Balance(b) => match b.len() {
            0 => Value::Integer(0),
            1 => Value::Amount(b.amounts().next().unwrap().clone()),
            _ => Value::Balance(b),
        },
        other => other,
    }
}

pub fn account_amount(j: &Journal, id: AccountId) -> Result<Value> {
    let mut total = Value::Null;
    for &pid in &j.accounts[id].posts {
        if let Some(a) = &j.posts[pid].amount {
            add_or_set(&mut total, a)?;
        }
    }
    Ok(total)
}

pub fn account_total(j: &Journal, id: AccountId) -> Result<Value> {
    let mut total = Value::Null;
    for &child in j.accounts[id].children.values() {
        let t = account_total(j, child)?;
        if !t.is_null() {
            total = if total.is_null() { t } else { total.add(&t)? };
        }
    }
    let own = account_amount(j, id)?;
    if !own.is_null() {
        total = if total.is_null() { own } else { total.add(&own)? };
    }
    Ok(total)
}

fn state_value(s: State) -> Value {
    Value::Integer(match s {
        State::Uncleared => 0,
        State::Cleared => 1,
        State::Pending => 2,
    })
}

fn tag_args(env: &mut Env, args: &mut CallArgs, locus: &mut Option<Rc<Op>>) -> Result<(Value, Value)> {
    if args.is_empty() {
        return Err(Error::calc("Too few arguments to function"));
    }
    if args.len() > 2 {
        return Err(Error::calc("Too many arguments to function"));
    }
    Ok((arg(env, args, 0, locus)?, arg(env, args, 1, locus)?))
}

fn item_tag(item: &Item, name: &Value, val: &Value) -> Result<Option<Option<Value>>> {
    let Some(md) = &item.metadata else { return Ok(None) };
    match (name, val) {
        (Value::String(s), Value::Null) => Ok(md.get(s).map(|t| t.value.clone())),
        (Value::Mask(m), v) => {
            for (k, t) in md.iter() {
                if m.is_match(k) {
                    match v {
                        Value::Null => return Ok(Some(t.value.clone())),
                        Value::Mask(vm) => {
                            if t.value.as_ref().is_some_and(|x| vm.is_match(&x.to_string())) {
                                return Ok(Some(t.value.clone()));
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(None)
        }
        (Value::String(_), _) => Err(Error::new(format!(
            "Expected masks for arguments 1 and 2, but received {} and {}",
            name.label(),
            val.label()
        ))),
        _ => Err(Error::new(format!("Expected string or mask for argument 1, but received {}", name.label()))),
    }
}

fn find_tag(j: &Journal, obj: ObjRef, name: &Value, val: &Value) -> Result<Option<Option<Value>>> {
    match obj {
        ObjRef::Post(p) => {
            if let Some(t) = item_tag(&j.posts[p].item, name, val)? {
                return Ok(Some(t));
            }
            match j.posts[p].xact {
                Some(x) => item_tag(&j.xacts[x].item, name, val),
                None => Ok(None),
            }
        }
        ObjRef::Xact(x) => item_tag(&j.xacts[x].item, name, val),
        ObjRef::Account(a) => match &j.accounts[a].metadata {
            Some(_) => {
                let item = Item { metadata: j.accounts[a].metadata.clone(), ..Item::default() };
                item_tag(&item, name, val)
            }
            None => Ok(None),
        },
        ObjRef::Report => Ok(None),
    }
}

fn any_all(env: &mut Env, obj: ObjRef, args: &mut CallArgs, locus: &mut Option<Rc<Op>>, want_any: bool) -> Result<Value> {
    let j = env.journal()?;
    let xid = match obj {
        ObjRef::Post(p) => j.posts[p].xact,
        ObjRef::Xact(x) => Some(x),
        _ => None,
    };
    let Some(xid) = xid else { return Ok(Value::Bool(!want_any)) };
    let Some(expr) = args.op(0).cloned() else { return Err(Error::calc("Too few arguments to function")) };
    let expr = match calc(&expr, env, locus)? {
        Value::Expr(e) => e,
        _ => expr,
    };
    for pid in j.xacts[xid].posts.clone() {
        env.frames.push(Frame::Obj(ObjRef::Post(pid)));
        let r = calc(&expr, env, locus);
        env.frames.pop();
        if r?.to_boolean()? == want_any {
            return Ok(Value::Bool(want_any));
        }
    }
    Ok(Value::Bool(!want_any))
}

pub fn call(env: &mut Env, f: &Func, args: &mut CallArgs, locus: &mut Option<Rc<Op>>) -> Result<Value> {
    match f.ctx {
        Some(obj) => call_obj(env, obj, &f.name, args, locus),
        None => call_global(env, &f.name, args, locus),
    }
}

fn call_obj(env: &mut Env, obj: ObjRef, name: &str, args: &mut CallArgs, locus: &mut Option<Rc<Op>>) -> Result<Value> {
    if obj == ObjRef::Report {
        return crate::report::functions::call(env, name, args, locus);
    }
    if let Some(v) = crate::report::scoped::call(env, obj, name, args, locus)? {
        return Ok(v);
    }
    let j = env.journal()?;
    match name {
        "any" => return any_all(env, obj, args, locus, true),
        "all" => return any_all(env, obj, args, locus, false),
        "has_tag" | "has_meta" => {
            let (n, v) = tag_args(env, args, locus)?;
            return Ok(Value::Bool(find_tag(j, obj, &n, &v)?.is_some()));
        }
        "tag" | "meta" => {
            let (n, v) = tag_args(env, args, locus)?;
            return Ok(find_tag(j, obj, &n, &v)?.flatten().unwrap_or(Value::Null));
        }
        "commodity" if matches!(obj, ObjRef::Post(_)) && args.has(env, 0, locus)? => {
            return commodity_name(&args.get(env, 0, locus)?);
        }
        _ => {}
    }
    match obj {
        ObjRef::Post(pid) => {
            let post = &j.posts[pid];
            Ok(match name {
                "a" | "amount" => post.amount.clone().map(Value::Amount).unwrap_or(Value::Integer(0)),
                "b" | "cost" => post_cost(post),
                "has_cost" => Value::Bool(post.cost.is_some()),
                "price" => match &post.amount {
                    None => Value::Integer(0),
                    Some(a) => match a.annotation().filter(|ann| ann.price.is_some()) {
                        Some(ann) => {
                            let calculated = ann.has_flags(crate::annotate::PRICE_CALCULATED);
                            match (&post.given_cost, &post.cost) {
                                (Some(g), _) if !calculated => Value::Amount(g.clone()),
                                (_, Some(c)) if calculated => Value::Amount(c.clone()),
                                _ => a.price().map(Value::Amount).unwrap_or(Value::Integer(0)),
                            }
                        }
                        None => post_cost(post),
                    },
                },
                "account" => {
                    if args.is_empty() {
                        if env.want_scope {
                            Value::Scope(Some(ObjRef::Account(post.account)))
                        } else {
                            Value::String(j.fullname(post.account).to_string())
                        }
                    } else {
                        let a = arg(env, args, 0, locus)?;
                        let found = match &a {
                            Value::String(s) => j.lookup_account(s),
                            Value::Mask(m) => find_account_re(j, j.master, m),
                            Value::Integer(_) | Value::Amount(_) => {
                                return Ok(Value::String(j.fullname(post.account).to_string()))
                            }
                            other => {
                                return Err(Error::new(format!(
                                    "Expected string or mask for argument 1, but received {}",
                                    other.label()
                                )))
                            }
                        };
                        match found {
                            Some(id) => Value::Scope(Some(ObjRef::Account(id))),
                            None => {
                                return Err(Error::new(format!(
                                    "Could not find an account matching '{}'",
                                    a.to_string()
                                )))
                            }
                        }
                    }
                }
                "account_base" => Value::String(j.accounts[post.account].name.clone()),
                "code" => post.xact.and_then(|x| j.xacts[x].code()).map(|c| Value::String(c.to_string())).unwrap_or(Value::Null),
                "commodity" => Value::String(post.amount.as_ref().and_then(|a| a.commodity()).map(|c| c.base_symbol().to_string()).unwrap_or_default()),
                "calculated" => Value::Bool(post.has_flags(POST_CALCULATED)),
                "generated" => Value::Bool(post.has_flags(ITEM_GENERATED)),
                "depth" => Value::Integer(j.accounts[post.account].depth as i64),
                "p" | "payee" => Value::String(j.post_payee(pid)),
                "post" => Value::Scope(Some(obj)),
                "real" => Value::Bool(!post.has_flags(POST_VIRTUAL)),
                "virtual" => Value::Bool(post.has_flags(POST_VIRTUAL) && !post.has_flags(POST_MUST_BALANCE)),
                "xact" => Value::Scope(post.xact.map(ObjRef::Xact)),
                "d" | "date" => Value::Date(j.post_date(pid)),
                "datetime" => Value::DateTime(crate::datetime::DateTime::from_date(j.post_date(pid))),
                "primary_date" | "actual_date" => Value::Date(j.post_primary_date(pid)),
                "aux_date" | "effective_date" => j.post_aux_date(pid).map(Value::Date).unwrap_or(Value::Null),
                "note" => {
                    let xnote = post.xact.and_then(|x| j.xacts[x].item.note.clone());
                    match (&post.item.note, xnote) {
                        (None, None) => Value::Null,
                        (own, xnote) => {
                            let mut note = own.clone().unwrap_or_default();
                            if let Some(x) = xnote {
                                if !note.is_empty() {
                                    note.push('\n');
                                }
                                note.push_str(&x);
                            }
                            Value::String(note)
                        }
                    }
                }
                "total" => post.amount.clone().map(Value::Amount).unwrap_or(Value::Integer(0)),
                "count" | "index" | "n" | "N" => Value::Integer(1),
                "O" => post.amount.clone().map(Value::Amount).unwrap_or(Value::Integer(0)),
                "R" => Value::Bool(!post.has_flags(POST_VIRTUAL)),
                "payee_changed" => Value::Bool(false),
                "value_date" => Value::Date(j.post_date(pid)),
                "display_account" => {
                    let name = j.fullname(post.account).to_string();
                    if post.has_flags(POST_VIRTUAL) {
                        if post.has_flags(POST_MUST_BALANCE) {
                            Value::String(format!("[{}]", name))
                        } else {
                            Value::String(format!("({})", name))
                        }
                    } else {
                        Value::String(name)
                    }
                }
                _ => return item_fn(j, &post.item, name),
            })
        }
        ObjRef::Xact(xid) => {
            let x = &j.xacts[xid];
            Ok(match name {
                "p" | "payee" => Value::String(x.payee().to_string()),
                "code" => x.code().map(|c| Value::String(c.to_string())).unwrap_or(Value::Null),
                "magnitude" => j.magnitude(xid)?,
                "d" | "date" => x.item.date.map(Value::Date).unwrap_or(Value::Null),
                _ => return item_fn(j, &x.item, name),
            })
        }
        ObjRef::Account(aid) => {
            let a = &j.accounts[aid];
            Ok(match name {
                "total" => simplified_or_zero(account_total(j, aid)?),
                "amount" => simplified_or_zero(account_amount(j, aid)?),
                "account" => Value::String(a.fullname.clone()),
                "account_base" => Value::String(a.name.clone()),
                "depth" => Value::Integer(a.depth as i64),
                "note" => a.note.clone().map(Value::String).unwrap_or(Value::Null),
                "parent" => Value::Scope(a.parent.map(ObjRef::Account)),
                "count" | "subcount" => Value::Integer(a.posts.len() as i64),
                "is_account" => Value::Bool(true),
                "use_direct_amount" => Value::Bool(false),
                _ => Value::Null,
            })
        }
        ObjRef::Report => Ok(Value::Null),
    }
}

/// `get_cost`: the cost, or for a posting without one its lot price times the amount,
/// else the amount.
fn post_cost(post: &crate::journal::Post) -> Value {
    match (&post.cost, &post.amount) {
        (Some(c), Some(a))
            if post.has_flags(POST_COST_CALCULATED)
                && a.annotation().is_some_and(|ann| ann.price.is_some())
                && c.commodity_or_null().referent() == a.commodity_or_null().referent() =>
        {
            a.price().map(Value::Amount).unwrap_or(Value::Integer(0))
        }
        (Some(c), _) => Value::Amount(c.clone()),
        (None, None) => Value::Integer(0),
        (None, Some(a)) => Value::Amount(a.price().unwrap_or_else(|| a.clone())),
    }
}

pub(crate) fn find_account_re(j: &Journal, id: AccountId, m: &crate::mask::Mask) -> Option<AccountId> {
    if m.is_match(j.fullname(id)) {
        return Some(id);
    }
    for &c in j.accounts[id].children.values() {
        if let Some(r) = find_account_re(j, c, m) {
            return Some(r);
        }
    }
    None
}

fn item_fn(_j: &Journal, item: &Item, name: &str) -> Result<Value> {
    Ok(match name {
        "cleared" => Value::Bool(item.state == State::Cleared),
        "pending" => Value::Bool(item.state == State::Pending),
        "uncleared" => Value::Bool(item.state == State::Uncleared),
        "status" | "state" => state_value(item.state),
        "actual" => Value::Bool(!item.has_any(crate::journal::post::POST_VIRTUAL)),
        "note" | "comment" => item.note.clone().map(Value::String).unwrap_or(Value::Null),
        "d" | "date" | "primary_date" => item.date.map(Value::Date).unwrap_or(Value::Null),
        "aux_date" | "effective_date" => item.date_aux.map(Value::Date).unwrap_or(Value::Null),
        "beg_line" => Value::Integer(item.pos.as_ref().map(|p| p.beg_line as i64).unwrap_or(0)),
        "end_line" => Value::Integer(item.pos.as_ref().map(|p| p.end_line as i64).unwrap_or(0)),
        "beg_pos" => Value::Integer(item.pos.as_ref().map(|p| p.beg_pos as i64).unwrap_or(0)),
        "end_pos" => Value::Integer(item.pos.as_ref().map(|p| p.end_pos as i64).unwrap_or(0)),
        "seq" => Value::Integer(item.pos.as_ref().map(|p| p.sequence as i64).unwrap_or(0)),
        "filename" => item.pos.as_ref().map(|p| Value::String(p.pathname.to_string())).unwrap_or(Value::Null),
        "uuid" => item
            .metadata
            .as_ref()
            .and_then(|m| m.get("UUID"))
            .and_then(|t| t.value.clone())
            .unwrap_or(Value::Null),
        _ => Value::Null,
    })
}

fn call_global(env: &mut Env, name: &str, args: &mut CallArgs, locus: &mut Option<Rc<Op>>) -> Result<Value> {
    let a0 = arg(env, args, 0, locus)?;
    Ok(match name {
        "account" => {
            let j = env.journal()?;
            match &a0 {
                Value::String(s) => Value::Scope(j.lookup_account(s).map(ObjRef::Account)),
                Value::Mask(m) => Value::Scope(find_account_re(j, j.master, m).map(ObjRef::Account)),
                _ => Value::Null,
            }
        }
        "min" | "max" => {
            let a1 = arg(env, args, 1, locus)?;
            if a0.is_null() {
                return Ok(a1);
            }
            if a1.is_null() {
                return Ok(a0);
            }
            let less = a1.is_less_than(&a0)?;
            if (name == "min") == less {
                a1
            } else {
                a0
            }
        }
        "abs" => match a0 {
            Value::Integer(i) => Value::Integer(i.abs()),
            Value::Amount(a) => Value::Amount(a.abs()),
            Value::Balance(b) => Value::Balance(b.map(|a| a.abs())),
            other => other,
        },
        "now" => Value::DateTime(current_time()),
        "today" => Value::Date(current_date()),
        "str" | "to_string" => Value::String(a0.to_string()),
        "int" | "to_int" => Value::Integer(a0.to_long()?),
        "to_amount" => Value::Amount(a0.to_amount()?),
        "to_boolean" => Value::Bool(a0.to_boolean()?),
        "to_date" => match a0 {
            Value::Date(d) => Value::Date(d),
            Value::DateTime(d) => Value::Date(d.date()),
            other => Value::Date(crate::datetime::parse_date(&other.to_string()).map_err(Error::new)?),
        },
        "quantity" => match a0 {
            Value::Amount(a) => Value::Amount(a.number()),
            Value::Balance(b) => Value::Amount(b.to_amount()?.number()),
            other => other,
        },
        "roundto" => {
            let places = arg(env, args, 1, locus)?.to_long()? as i32;
            match a0 {
                Value::Amount(a) => Value::Amount(a.roundto(places)),
                other => other,
            }
        }
        "floor" => match a0 {
            Value::Amount(a) => Value::Amount(a.floored()),
            other => other,
        },
        "ceiling" => match a0 {
            Value::Amount(a) => Value::Amount(a.ceilinged()),
            other => other,
        },
        "strip" => a0.strip_annotations(),
        "is_seq" => Value::Bool(matches!(a0, Value::Sequence(_))),
        _ => return Err(Error::calc(format!("Unknown identifier '{}'", name))),
    })
}
