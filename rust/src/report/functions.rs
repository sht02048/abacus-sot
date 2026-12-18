//! Report-level expression functions (`report_t::lookup`): formatting helpers used by
//! the default format strings, the display expressions and option values.

use std::rc::Rc;

use crate::amount::{PRINT_COLORIZE, PRINT_ELIDE_COMMODITY_QUOTES, PRINT_FIT_TO_WIDEST, PRINT_RIGHT_JUSTIFY, PRINT_SHOW_ZEROS};
use crate::datetime;
use crate::error::{Error, Result};
use crate::expr::eval::CallArgs;
use crate::expr::op::Op;
use crate::expr::Env;
use crate::format;
use crate::journal::ObjRef;
use crate::options::{defs, lookup_expr_option, Scope};
use crate::value::Value;

use super::{Report, POST_EXT_DISPLAY_TOTAL_CACHED, POST_EXT_VISITED};

const OPTION_PREFIX: &str = "option:";

const FUNCTIONS: &[&str] = &[
    "amount_expr", "ansify_if", "abs", "averaged_lots", "fifo_lots", "lifo_lots", "account_prefix", "account_suffix", "account_skip_prefix",
    "account_skip_suffix", "black", "blink", "blue", "bold", "cyan", "commodity", "ceiling", "display_amount",
    "display_total", "display_account", "date", "format_date", "format_datetime", "floor", "get_at", "green",
    "is_seq", "justify", "join", "market", "magenta", "nail_down", "null", "now", "options", "percent", "post", "quoted", "quoted_rfc",
    "quantity", "rounded", "roundto_commodity", "red", "round", "roundto", "scrub", "strip", "should_bold",
    "truncate", "truncated", "total_expr", "today", "trim", "to_boolean", "to_int", "to_amount", "to_string",
    "underline", "unround", "unrounded", "value_date", "white", "yellow",
];

/// The report's own names: one-letter aliases, functions, then option values.
pub fn lookup(name: &str) -> Option<Rc<Op>> {
    let func = |n: &str| Some(Op::function(n, Some(ObjRef::Report)));
    if name.chars().count() == 1 {
        return match name {
            "d" | "m" => func("now"),
            "P" => func("market"),
            "t" => func("display_amount"),
            "T" => func("display_total"),
            "U" => func("abs"),
            "S" => func("strip"),
            _ => None,
        };
    }
    if let Some(id) = lookup_expr_option(Scope::Session, name) {
        return func(&format!("{}{}", OPTION_PREFIX, id));
    }
    if FUNCTIONS.contains(&name) {
        return func(name);
    }
    lookup_expr_option(Scope::Report, name).and_then(|id| func(&format!("{}{}", OPTION_PREFIX, id)))
}

fn report<'a>(env: &Env<'a>) -> Result<&'a Report<'a>> {
    env.report.ok_or_else(|| Error::new("No report in scope"))
}

/// `std::stol`: leading blanks, a sign and digits; the rest is ignored.
fn stol(s: &str) -> Result<i64> {
    let t = s.trim_start();
    let (neg, rest) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let n = rest.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 {
        return Err(Error::new("stol"));
    }
    let v: i64 = rest[..n].parse().map_err(|_| Error::new("stol"))?;
    Ok(if neg { -v } else { v })
}

fn option_value(report: &Report, id: usize) -> Result<Value> {
    let def = &defs()[id];
    let st = report.opts.state(id);
    if !def.wants_arg {
        return Ok(Value::Bool(st.handled));
    }
    if def.int {
        return Ok(Value::Integer(if st.value.is_empty() { 0 } else { stol(&st.value)? }));
    }
    Ok(Value::String(st.value.clone()))
}

fn color_code(name: &str) -> &'static str {
    match name {
        "black" => "\x1b[30m",
        "red" => "\x1b[31m",
        "green" => "\x1b[32m",
        "yellow" => "\x1b[33m",
        "blue" => "\x1b[34m",
        "magenta" => "\x1b[35m",
        "cyan" => "\x1b[36m",
        "white" => "\x1b[37m",
        "bold" => "\x1b[1m",
        "underline" => "\x1b[4m",
        "blink" => "\x1b[5m",
        _ => "",
    }
}

fn post_in_scope(env: &Env) -> Option<usize> {
    match env.find_obj(|o| matches!(o, ObjRef::Post(_))) {
        Some(ObjRef::Post(p)) => Some(p),
        _ => None,
    }
}

/// `--empty` gives an account's total a zero entry for every commodity its visited
/// postings used but which netted to nothing.
fn scrub(env: &Env, rep: &Report, result: Value) -> Result<Value> {
    if !rep.handled("empty") || rep.handled("exchange") || rep.handled("market") {
        return Ok(result);
    }
    let Some(ObjRef::Account(acct)) = env.find_obj(|o| matches!(o, ObjRef::Account(_))) else { return Ok(result) };
    let j = env.journal()?;
    let mut bal = match &result {
        Value::Balance(b) => b.clone(),
        Value::Amount(a) => {
            let mut b = crate::balance::Balance::new();
            b.add_amount(a).map_err(|e| Error::new(e.msg))?;
            b
        }
        _ => crate::balance::Balance::new(),
    };
    let keep = rep.what_to_keep();
    let reported = rep.account(acct).reported_posts;
    for &p in j.accounts[acct].posts.iter().chain(reported.iter()) {
        if !rep.post_has(p, POST_EXT_VISITED) {
            continue;
        }
        let Some(amt) = &j.posts[p].amount else { continue };
        let stripped = amt.strip_annotations(&keep);
        if stripped.has_commodity() {
            bal.insert_zero_for(&stripped);
        }
    }
    if !bal.is_empty() && matches!(result, Value::Balance(_) | Value::Amount(_) | Value::Null | Value::Integer(_)) {
        return Ok(Value::Balance(bal));
    }
    Ok(result)
}

fn split_account(name: &str) -> Vec<&str> {
    name.split(':').collect()
}

/// `-H`: fixes each amount's per-unit value at `market` with a calculated valuation
/// expression on its commodity, so later valuation returns that value.
fn nail_down(a0: &Value, a1: &Value) -> Result<Value> {
    match a0 {
        Value::Amount(tmp) => {
            let Some(comm) = tmp.commodity().filter(|_| !tmp.is_realzero()) else { return Ok(a0.clone()) };
            let price = match a1.strip_annotations() {
                Value::Balance(b) => match b.commodity_amount(Some(comm))? {
                    Some(a) => a,
                    None if b.amounts().count() == 1 => b.amounts().next().expect("one amount").clone(),
                    None => return Ok(a0.clone()),
                },
                other => other.to_amount()?,
            };
            let per_unit = price.unrounded().divided_by(&tmp.number())?;
            let mut details = crate::annotate::Annotation::default();
            details.value_expr = Some(Op::value(Value::Amount(per_unit)).to_text());
            details.add_flags(crate::annotate::VALUE_EXPR_CALCULATED);
            let base = comm.referent();
            Ok(Value::Amount(tmp.with_commodity(Some(crate::pool::find_or_create_annotated(&base, &details)))))
        }
        Value::Balance(b) => {
            let mut total = Value::Null;
            for a in b.amounts() {
                let v = nail_down(&Value::Amount(a.clone()), a1)?;
                super::add_or_set_value(&mut total, &v)?;
            }
            Ok(total)
        }
        Value::Sequence(items) => Ok(Value::Sequence(items.iter().map(|v| nail_down(v, a1)).collect::<Result<_>>()?)),
        other => Err(Error::new(format!("Attempting to nail down {}", other.label()))),
    }
}

pub fn call(env: &mut Env, name: &str, args: &mut CallArgs, locus: &mut Option<Rc<Op>>) -> Result<Value> {
    let rep = report(env)?;
    if let Some(id) = name.strip_prefix(OPTION_PREFIX) {
        let id: usize = id.parse().expect("option id");
        if !args.is_empty() {
            return Ok(Value::Null);
        }
        return option_value(rep, id);
    }
    Ok(match name {
        "now" | "value_date" => Value::DateTime(rep.terminus),
        "today" | "date" => Value::Date(rep.terminus.date()),
        "options" => Value::Scope(Some(ObjRef::Report)),
        "post" => Value::Bool(false),
        "null" => Value::Null,
        "black" | "blink" | "blue" | "bold" | "cyan" | "green" | "magenta" | "red" | "underline" | "white"
        | "yellow" => Value::String(name.to_string()),
        "amount_expr" => rep.option_expr("amount")?.calc(env)?,
        "total_expr" => rep.option_expr("total")?.calc(env)?,
        "display_amount" => rep.option_expr("display-amount")?.calc(env)?,
        "display_account" => rep.option_expr("display-account")?.calc(env)?,
        "display_total" => {
            if let Some(p) = post_in_scope(env) {
                if rep.post_has(p, POST_EXT_DISPLAY_TOTAL_CACHED) {
                    return Ok(rep.post(p).display_total);
                }
            }
            rep.option_expr("display-total")?.calc(env)?
        }
        "should_bold" => {
            if rep.handled("bold-if") {
                rep.value_expr("bold-if")?.calc(env)?
            } else {
                Value::Bool(false)
            }
        }
        "scrub" => {
            let v = args.get(env, 0, locus)?;
            scrub(env, rep, rep.display_value(&v))?
        }
        "strip" => args.get(env, 0, locus)?.strip_annotations(),
        "justify" => {
            let mut flags = PRINT_ELIDE_COMMODITY_QUOTES;
            if args.has(env, 3, locus)? && args.get(env, 3, locus)?.to_boolean()? {
                flags |= PRINT_RIGHT_JUSTIFY;
            }
            if args.has(env, 4, locus)? && args.get(env, 4, locus)?.to_boolean()? {
                flags |= PRINT_COLORIZE;
            }
            if rep.handled("empty") {
                flags |= PRINT_SHOW_ZEROS;
            }
            if args.has(env, 5, locus)? && args.get(env, 5, locus)?.to_boolean()? {
                flags |= PRINT_FIT_TO_WIDEST;
            }
            // The original evaluates the call's arguments right to left (GCC), after the
            // value being printed: the latter width before the first width.
            let value = args.get(env, 0, locus)?;
            let latter = if args.has(env, 2, locus)? { args.get(env, 2, locus)?.to_long()? as i32 } else { -1 };
            let first = args.get(env, 1, locus)?.to_long()? as i32;
            Value::String(value.print(first, latter, flags))
        }
        "ansify_if" => {
            if args.has(env, 1, locus)? {
                let color = args.get(env, 1, locus)?.to_string();
                let v = args.get(env, 0, locus)?;
                Value::String(format!("{}{}\x1b[0m", color_code(&color), v.print(-1, -1, 0)))
            } else {
                args.get(env, 0, locus)?
            }
        }
        "truncated" => {
            let val = args.get(env, 0, locus)?;
            if args.len() < 2 || !args.has(env, 1, locus)? {
                match &val {
                    Value::Amount(a) => return Ok(Value::Amount(a.truncated())),
                    Value::Balance(b) => return Ok(Value::Balance(b.map(|a| a.truncated()))),
                    Value::Integer(_) => return Ok(val),
                    _ => {}
                }
            }
            let width = if args.has(env, 1, locus)? { args.get(env, 1, locus)?.to_long()? } else { 0 };
            let abbrev = if args.has(env, 2, locus)? { args.get(env, 2, locus)?.to_long()? } else { 0 };
            Value::String(format::truncate(
                &val.to_string(),
                if width > 0 { width as usize } else { 0 },
                if abbrev > 0 { abbrev as usize } else { 0 },
            ))
        }
        "truncate" => match args.get(env, 0, locus)? {
            Value::Amount(a) => Value::Amount(a.truncated()),
            Value::Balance(b) => Value::Balance(b.map(|a| a.truncated())),
            other => other,
        },
        "format_date" => {
            let d = match args.get(env, 0, locus)? {
                Value::Date(d) => d,
                Value::DateTime(t) => t.date(),
                other => datetime::parse_date(&other.to_string()).map_err(Error::new)?,
            };
            if args.has(env, 1, locus)? {
                Value::String(d.format(&args.get(env, 1, locus)?.to_string()))
            } else {
                Value::String(datetime::printed_date(d))
            }
        }
        "format_datetime" => {
            let t = match args.get(env, 0, locus)? {
                Value::DateTime(t) => t,
                Value::Date(d) => crate::datetime::DateTime::from_date(d),
                other => datetime::parse_datetime(&other.to_string()).map_err(Error::new)?,
            };
            if args.has(env, 1, locus)? {
                Value::String(t.format(&args.get(env, 1, locus)?.to_string()))
            } else {
                Value::String(datetime::printed_datetime(t))
            }
        }
        "get_at" => {
            let index = args.get(env, 1, locus)?.to_long()?;
            match args.get(env, 0, locus)? {
                Value::Sequence(items) => items.get(index as usize).cloned().unwrap_or(Value::Null),
                v if index == 0 => v,
                _ => Value::Null,
            }
        }
        "is_seq" => Value::Bool(args.len() > 1 || matches!(args.opt(env, 0, locus)?, Value::Sequence(_))),
        "quoted" | "quoted_rfc" => {
            let s = args.get(env, 0, locus)?.to_string();
            let esc = if name == "quoted" { "\\\"" } else { "\"\"" };
            Value::String(format!("\"{}\"", s.replace('"', esc)))
        }
        "join" => Value::String(args.get(env, 0, locus)?.to_string().replace('\n', "\\n")),
        "trim" => Value::String(args.opt(env, 0, locus)?.to_string().trim_matches([' ', '\t', '\n', '\r', '\x0c', '\x0b']).to_string()),
        "commodity" => crate::expr::builtins::commodity_name(&args.get(env, 0, locus)?)?,
        "quantity" => match args.get(env, 0, locus)? {
            Value::Balance(b) if b.len() == 1 => Value::Amount(b.amounts().next().unwrap().number()),
            Value::Balance(_) => Value::Integer(0),
            other => Value::Amount(other.to_amount()?.number()),
        },
        "abs" => match args.get(env, 0, locus)? {
            Value::Integer(i) => Value::Integer(i.abs()),
            Value::Amount(a) => Value::Amount(a.abs()),
            Value::Balance(b) => Value::Balance(b.map(|a| a.abs())),
            other => other,
        },
        "rounded" | "round" | "roundto_commodity" => match args.get(env, 0, locus)? {
            Value::Amount(a) => Value::Amount(if name == "roundto_commodity" { a.rounded_to_commodity_precision() } else { a.rounded() }),
            Value::Balance(b) => Value::Balance(b.map(|a| a.rounded())),
            other => other,
        },
        "unrounded" | "unround" => match args.get(env, 0, locus)? {
            Value::Amount(a) => Value::Amount(a.unrounded()),
            Value::Balance(b) => Value::Balance(b.map(|a| a.unrounded())),
            other => other,
        },
        "roundto" => {
            let places = args.get(env, 1, locus)?.to_long()? as i32;
            match args.get(env, 0, locus)? {
                Value::Amount(a) => Value::Amount(a.roundto(places)),
                other => other,
            }
        }
        "floor" => match args.get(env, 0, locus)? {
            Value::Amount(a) => Value::Amount(a.floored()),
            other => other,
        },
        "ceiling" => match args.get(env, 0, locus)? {
            Value::Amount(a) => Value::Amount(a.ceilinged()),
            other => other,
        },
        "averaged_lots" | "fifo_lots" | "lifo_lots" => {
            let v = args.get(env, 0, locus)?;
            if v.is_null() {
                v
            } else {
                let mut b = v.to_balance()?;
                match name {
                    "averaged_lots" => b = b.average_lot_prices()?,
                    "fifo_lots" => b.lot_order = crate::balance::LotOrder::Fifo,
                    _ => b.lot_order = crate::balance::LotOrder::Lifo,
                }
                Value::Balance(b)
            }
        }
        "nail_down" => {
            let a0 = args.get(env, 0, locus)?;
            let a1 = args.get(env, 1, locus)?;
            nail_down(&a0, &a1)?
        }
        "market" => {
            let mut v = args.get(env, 0, locus)?;
            let moment = match args.opt(env, 1, locus)? {
                Value::DateTime(t) => Some(t),
                Value::Date(d) => Some(crate::datetime::DateTime::from_date(d)),
                _ => None,
            };
            if let Value::String(s) = &v {
                v = Value::Amount(crate::amount::Amount::from_i64(1).with_commodity(Some(crate::pool::find_or_create(s))));
            }
            let target = match args.opt(env, 2, locus)? {
                Value::Null => String::new(),
                t => t.to_string(),
            };
            let convert = |e: &Value| -> Result<Value> {
                if target.is_empty() {
                    e.market_value(moment, None)
                } else {
                    e.exchange_commodities(&target, false, moment)
                }
            };
            if let Value::Sequence(items) = &v {
                let mut out = Vec::new();
                for e in items {
                    let r = convert(e)?;
                    out.push(if r.is_null() && !matches!(e, Value::Integer(_)) { e.clone() } else { r });
                }
                return Ok(Value::Sequence(out));
            }
            let mut result = convert(&v)?;
            if result.is_null() && !target.is_empty() {
                if let Value::Amount(a) = &v {
                    if let Some(price) = a.annotation().and_then(|ann| ann.price.clone()) {
                        if let Some(t) = crate::pool::find(&target) {
                            if price.commodity_or_null().referent() == t.referent() {
                                let stripped = a.strip_annotations(&crate::annotate::KeepDetails::default());
                                result = Value::Amount(price.times(&stripped.number()));
                            }
                        }
                    }
                }
            }
            if result.is_null() {
                v
            } else {
                result
            }
        }
        "percent" => {
            // GCC evaluates the divisor first.
            let b = args.get(env, 1, locus)?.to_amount()?.reduced();
            let a = args.get(env, 0, locus)?.to_amount()?.reduced();
            let ratio = a.divided_by(&b).map_err(|e| Error::new(e.msg))?.number();
            let hundred = crate::amount::Amount::parse_str("100.00%", 0).map_err(|e| Error::new(e.msg))?;
            Value::Amount(hundred.times(&ratio))
        }
        "to_boolean" => Value::Bool(args.get(env, 0, locus)?.to_boolean()?),
        "to_int" => Value::Integer(args.get(env, 0, locus)?.to_long()?),
        "to_amount" => Value::Amount(args.get(env, 0, locus)?.to_amount()?),
        "to_string" => Value::String(args.get(env, 0, locus)?.to_string()),
        "account_prefix" | "account_suffix" | "account_skip_prefix" | "account_skip_suffix" => {
            let full = args.get(env, 0, locus)?.to_string();
            let n = args.get(env, 1, locus)?.to_long()?.max(0) as usize;
            let parts = split_account(&full);
            let n = n.min(parts.len());
            let (b, e) = match name {
                "account_prefix" => (0, n),
                "account_suffix" => (parts.len() - n, parts.len()),
                "account_skip_prefix" => (n, parts.len()),
                _ => (0, parts.len() - n),
            };
            Value::String(parts[b..e].join(":"))
        }
        _ => return Err(Error::calc(format!("Unknown identifier '{}'", name))),
    })
}
