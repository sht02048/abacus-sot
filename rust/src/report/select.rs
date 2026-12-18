//! `select`: an SQL-like query (`select COLUMNS from SOURCE where EXPR ...`) turned into
//! report options and a generated format string (`select.cc`).

use std::rc::Rc;

use crate::error::Result;
use crate::expr::op::{Kind, Op};
use crate::expr::Expr;
use crate::session::{lexical_cast_long, Session};

/// The report a `from` clause picks, with the format built so far.
pub enum Source {
    Posts(String),
    Accounts(String),
    Commodities(String),
    Xacts,
}

const CLAUSES: &[&str] = &["select", "from", "where", "display", "collect", "group", "style"];

fn ws_len(b: &[u8], i: usize) -> usize {
    b[i..].iter().take_while(|c| c.is_ascii_whitespace()).count()
}

/// A clause keyword at `i` (`group\s+by` included), case-insensitively; its end.
fn keyword_at(b: &[u8], i: usize, with_select: bool) -> Option<usize> {
    for kw in CLAUSES.iter().filter(|k| with_select || **k != "select") {
        let end = i + kw.len();
        if end <= b.len() && b[i..end].eq_ignore_ascii_case(kw.as_bytes()) {
            if *kw != "group" {
                return Some(end);
            }
            let w = ws_len(b, end);
            if w > 0 && b[end + w..].len() >= 2 && b[end + w..end + w + 2].eq_ignore_ascii_case(b"by") {
                return Some(end + w + 2);
            }
        }
    }
    None
}

/// `(?=(\s+KEYWORD\s+|$))`
fn arg_ends_at(b: &[u8], p: usize) -> bool {
    if p == b.len() || b[p] == b'\n' {
        return true;
    }
    let w = ws_len(b, p);
    w > 0 && keyword_at(b, p + w, false).is_some_and(|e| ws_len(b, e) > 0)
}

/// The `(keyword, argument)` pairs `select_re` finds in `text`.
fn clauses(text: &str) -> Vec<(String, String)> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let found = keyword_at(b, i, true).and_then(|kw_end| {
            let w = ws_len(b, kw_end);
            if w == 0 {
                return None;
            }
            let start = kw_end + w;
            let mut p = start;
            loop {
                if p >= b.len() {
                    return None;
                }
                p += 1;
                while !text.is_char_boundary(p) {
                    p += 1;
                }
                if arg_ends_at(b, p) {
                    return Some((kw_end, start, p));
                }
            }
        });
        match found {
            Some((kw_end, start, end)) => {
                out.push((text[i..kw_end].to_string(), text[start..end].to_string()));
                i = end;
            }
            None => {
                i += 1;
                while i < b.len() && !text.is_char_boundary(i) {
                    i += 1;
                }
            }
        }
    }
    out
}

/// `split_cons_expr`: the members of a comma list.
fn split_cons(op: Option<Rc<Op>>) -> Vec<Rc<Op>> {
    let Some(op) = op else { return Vec::new() };
    if op.kind != Kind::Cons {
        return vec![op];
    }
    let mut out = Vec::new();
    if let Some(l) = &op.left {
        out.push(l.clone());
    }
    let mut next = op.right.clone();
    while let Some(n) = next {
        if n.kind == Kind::Cons {
            if let Some(l) = &n.left {
                out.push(l.clone());
            }
            next = n.right.clone();
        } else {
            out.push(n);
            next = None;
        }
    }
    out
}

/// `get_principal_identifiers`: the last well-known column name in the expression, and
/// (with `transform`) the expression with `account`/`amount`/`total` turned into their
/// display forms.
fn principal(op: &Rc<Op>, ident: &mut String, transform: bool) -> Rc<Op> {
    let mut new = (**op).clone();
    if op.is_ident() {
        let name = op.ident.as_str();
        match name {
            "date" | "aux_date" | "payee" => *ident = name.to_string(),
            "account" | "amount" | "total" => {
                *ident = name.to_string();
                if transform {
                    new.ident = format!("display_{}", name);
                }
            }
            _ => {}
        }
    }
    if op.kind.is_operator() || op.kind == Kind::Scope {
        if let Some(l) = &op.left {
            new.left = Some(principal(l, ident, transform));
            if !op.kind.is_unary() {
                if let Some(r) = &op.right {
                    new.right = Some(principal(r, ident, transform));
                }
            }
        }
    }
    Rc::new(new)
}

struct Widths {
    date: i64,
    payee: i64,
    account: i64,
    amount: i64,
    total: i64,
}

fn widths(sess: &Session, columns: &[Rc<Op>]) -> Result<Widths> {
    let o = &sess.opts;
    let cols = if o.handled("columns") {
        lexical_cast_long(o.value("columns"))?
    } else if let Ok(c) = std::env::var("COLUMNS") {
        lexical_cast_long(&c)?
    } else {
        crate::session::stdin_columns().unwrap_or(80)
    };
    let width = |name: &str| -> Result<Option<i64>> {
        if o.handled(name) {
            Ok(Some(lexical_cast_long(o.str(name)?)?))
        } else {
            Ok(None)
        }
    };
    let date = width("date-width")?.unwrap_or(crate::datetime::printed_date(crate::datetime::current_date()).len() as i64);
    let mut payee = match width("payee-width")? {
        Some(w) => w,
        None if o.handled("period") => date + 3,
        None => (cols as f64 * 0.263157) as i64,
    };
    let mut account = width("account-width")?.unwrap_or((cols as f64 * 0.302631) as i64);
    let amount = width("amount-width")?.unwrap_or((cols as f64 * 0.157894) as i64);
    let total = width("total-width")?.unwrap_or(amount);
    let meta = width("meta-width")?.unwrap_or(10);

    let mut saw_payee = false;
    let mut saw_account = false;
    let mut needed = 0;
    for c in columns {
        let mut ident = String::new();
        principal(c, &mut ident, false);
        needed += 1 + match ident.as_str() {
            "date" | "aux_date" => date,
            "payee" => {
                saw_payee = true;
                payee
            }
            "account" => {
                saw_account = true;
                account
            }
            "amount" => amount,
            "total" => total,
            _ => meta,
        };
    }
    let grow_payee = saw_payee && !o.handled("period");
    while (saw_account || grow_payee) && needed < cols {
        if saw_account && needed < cols {
            account += 1;
            needed += 1;
            if needed < cols {
                account += 1;
                needed += 1;
            }
        }
        if grow_payee && needed < cols {
            payee += 1;
            needed += 1;
        }
    }
    while (saw_account || saw_payee) && needed > cols && account > 5 && payee > 5 {
        if saw_account && needed > cols {
            account -= 1;
            needed -= 1;
            if needed > cols {
                account -= 1;
                needed -= 1;
            }
        }
        if saw_payee && needed > cols {
            payee -= 1;
            needed -= 1;
        }
    }
    Ok(Widths { date, payee, account, amount, total })
}

fn column_format(column: &Rc<Op>, accounts_report: bool, thus_far: &mut String) -> String {
    let mut ident = String::new();
    let expr = principal(column, &mut ident, true).to_text();
    let mut add = |s: &str| {
        if !thus_far.is_empty() {
            thus_far.push_str(" + ");
        }
        thus_far.push_str(s);
    };
    match ident.as_str() {
        "date" | "aux_date" => {
            add("int(date_width) + 1");
            format!(
                "ansify_if(ansify_if(justify(format_date({}), int(date_width)),green if color and date > today),bold if should_bold)",
                expr
            )
        }
        "payee" => {
            add("int(payee_width) + 1");
            format!(
                "ansify_if(ansify_if(justify(truncated({}, int(payee_width)), int(payee_width)),bold if color and !cleared and actual),bold if should_bold)",
                expr
            )
        }
        "account" => {
            if accounts_report {
                "ansify_if(ansify_if(partial_account(options.flat), blue if color), bold if should_bold)".to_string()
            } else {
                add("int(account_width) + 1");
                format!(
                    "ansify_if(justify(truncated({}, int(account_width), int(abbrev_len)),int(account_width), -1, false, color), bold if should_bold)",
                    expr
                )
            }
        }
        "amount" | "total" => {
            let w = if ident == "amount" { "int(amount_width)" } else { "int(total_width)" };
            add(w);
            let s = format!("ansify_if(justify(scrub({}), {},{}, true, color), bold if should_bold)", expr, w, thus_far);
            thus_far.push_str(" + 1");
            s
        }
        _ => {
            add("(int(meta_width) or 10) + 1");
            format!(
                "ansify_if(justify(truncated({}, int(meta_width or 10)), int(meta_width) or 10),bold if should_bold)",
                expr
            )
        }
    }
}

/// Applies the query's clauses to the session's options and returns the report to run.
pub fn prepare(sess: &mut Session, args: &[String]) -> Result<Source> {
    let text = format!("select {}", args.join(" "));
    let accounts_report = {
        let b = text.as_bytes();
        (0..b.len()).any(|i| {
            b[i..].starts_with(b"from") && {
                let w = ws_len(b, i + 4);
                w > 0 && b[i + 4 + w..].starts_with(b"accounts") && {
                    let e = i + 4 + w + 8;
                    e == b.len() || !(b[e].is_ascii_alphanumeric() || b[e] == b'_')
                }
            }
        })
    };

    let mut format = String::new();
    let mut source = None;
    for (keyword, arg) in clauses(&text) {
        match keyword.as_str() {
            "select" => {
                let columns = split_cons(Expr::parse(&arg)?.op());
                let w = widths(sess, &columns)?;
                for (name, v) in [
                    ("date-width", w.date),
                    ("payee-width", w.payee),
                    ("account-width", w.account),
                    ("amount-width", w.amount),
                    ("total-width", w.total),
                ] {
                    if !sess.opts.handled(name) {
                        sess.opts.set_value(name, &v.to_string());
                    }
                }
                let mut thus_far = String::new();
                let parts: Vec<String> = columns
                    .iter()
                    .map(|c| format!("%({})", column_format(c, accounts_report, &mut thus_far)))
                    .collect();
                format.push_str(&parts.join(" "));
                format.push_str("\\n");
            }
            "from" => match arg.as_str() {
                "xacts" | "txns" | "transactions" => source = Some(Source::Xacts),
                "posts" | "postings" => source = Some(Source::Posts(format.clone())),
                "accounts" => source = Some(Source::Accounts(format.clone())),
                "commodities" => source = Some(Source::Commodities(format.clone())),
                _ => {}
            },
            "where" => sess.option_on("limit", Some("#select"), Some(&arg))?,
            "display" => sess.option_on("display", Some("#select"), Some(&arg))?,
            "collect" => sess.option_on("amount", Some("#select"), Some(&arg))?,
            "group by" => sess.option_on("group-by", Some("#select"), Some(&arg))?,
            _ => {}
        }
    }
    Ok(source.unwrap_or(Source::Posts(format)))
}
