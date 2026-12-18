//! `print`: the matching transactions written back as journal text (`print.cc`).

use std::collections::{HashMap, HashSet};

use crate::amount::{PRINT_NO_COMPUTED_ANNOTATIONS, PRINT_PRESERVE_TOTAL_COST, PRINT_RIGHT_JUSTIFY};
use crate::datetime::Date;
use crate::error::Result;
use crate::journal::item::{Item, State, ITEM_GENERATED, ITEM_NOTE_ON_NEXT_LINE, ITEM_TEMP};
use crate::journal::post::{
    POST_AMOUNT_USER_ANNOTATED, POST_ANONYMIZED, POST_CALCULATED, POST_COST_CALCULATED, POST_COST_FIXATED,
    POST_COST_IN_FULL, POST_COST_VIRTUAL, POST_MUST_BALANCE, POST_VIRTUAL,
};
use crate::journal::{Journal, Post, PostId, XactId};
use crate::session::lexical_cast_long;
use crate::unistring::{justify, length};
use crate::value::Value;

use super::chain::{Ctx, PostHandler};
use super::POST_EXT_DISPLAYED;

/// Writes the date the way print shows it: the journal form, or `--date-format`.
fn print_date(d: Date, custom: Option<&str>) -> String {
    match custom {
        Some(f) => d.format(f),
        None => d.written(),
    }
}

/// Bracketed dates in a note (`[date]`, `[=aux]`, `[date=aux]`) are rewritten in full.
fn rewrite_note_dates(note: &str, item: &Item, custom: Option<&str>) -> String {
    let Some(b) = note.find('[') else { return note.to_string() };
    let after = &note[b + 1..];
    match after.bytes().next() {
        Some(c) if c.is_ascii_digit() || c == b'=' => {}
        _ => return note.to_string(),
    }
    let Some(e) = after.find(']') else { return note.to_string() };
    let content = &after[..e];
    let mut result = format!("{}[", &note[..b]);
    if let Some(aux_text) = content.strip_prefix('=') {
        result.push('=');
        match item.date_aux {
            Some(d) => result.push_str(&print_date(d, custom)),
            None => result.push_str(aux_text),
        }
    } else if let Some(eq) = content.find('=') {
        match item.date {
            Some(d) => result.push_str(&print_date(d, custom)),
            None => result.push_str(&content[..eq]),
        }
        result.push('=');
        match item.date_aux {
            Some(d) => result.push_str(&print_date(d, custom)),
            None => result.push_str(&content[eq + 1..]),
        }
    } else {
        match item.date {
            Some(d) => result.push_str(&print_date(d, custom)),
            None => result.push_str(content),
        }
    }
    result.push(']');
    result.push_str(&after[e + 1..]);
    result
}

fn print_note(out: &mut String, note: &str, next_line: bool, columns: usize, prior_width: usize) {
    if next_line || (columns > 0 && (columns <= prior_width + 3 || note.len() > columns - (prior_width + 3))) {
        out.push_str("\n    ;");
    } else {
        out.push_str("  ;");
    }
    let mut need_separator = false;
    for c in note.chars() {
        if c == '\n' {
            need_separator = true;
        } else {
            if need_separator {
                out.push_str("\n    ;");
                need_separator = false;
            }
            out.push(c);
        }
    }
}

fn post_has_simple_amount(post: &Post) -> bool {
    !post.has_flags(POST_CALCULATED)
        && post.amount.is_some()
        && post.amount_expr.is_none()
        && post.assigned_amount.is_none()
        && !(post.cost.is_some() && !post.has_flags(POST_COST_CALCULATED))
}

fn account_name(j: &Journal, xact_state: State, post: &Post) -> String {
    let mut s = String::new();
    if xact_state == State::Uncleared {
        s.push_str(match post.item.state {
            State::Cleared => "* ",
            State::Pending => "! ",
            State::Uncleared => "",
        });
    }
    let virt = post.has_flags(POST_VIRTUAL);
    let balanced = post.has_flags(POST_MUST_BALANCE);
    if virt {
        s.push(if balanced { '[' } else { '(' });
    }
    s.push_str(j.fullname(post.account));
    if virt {
        s.push(if balanced { ']' } else { ')' });
    }
    s
}

struct Widths {
    columns: usize,
    account_width: Option<usize>,
    amount_width: usize,
    generated: bool,
    date_format: Option<String>,
}

fn print_xact(out: &mut String, j: &Journal, w: &Widths, xid: XactId) {
    let xact = &j.xacts[xid];
    let custom = w.date_format.as_deref();
    let mut leader = String::new();
    let primary = xact.item.date.unwrap_or_else(crate::datetime::current_date);
    if j.use_aux_date {
        leader.push_str(&print_date(xact.item.date_aux.unwrap_or(primary), custom));
    } else {
        leader.push_str(&print_date(primary, custom));
        if let Some(aux) = xact.item.date_aux {
            leader.push('=');
            leader.push_str(&print_date(aux, custom));
        }
    }
    leader.push(' ');
    leader.push_str(match xact.item.state {
        State::Cleared => "* ",
        State::Pending => "! ",
        State::Uncleared => "",
    });
    if let Some(code) = xact.code() {
        leader.push_str(&format!("({}) ", code));
    }
    leader.push_str(xact.payee());
    out.push_str(&leader);
    if let Some(note) = &xact.item.note {
        let note = rewrite_note_dates(note, &xact.item, custom);
        print_note(out, &note, xact.item.has_flags(ITEM_NOTE_ON_NEXT_LINE), w.columns, length(&leader));
    }
    out.push('\n');

    if let Some(md) = &xact.item.metadata {
        for (key, data) in md.iter() {
            if !data.from_note {
                out.push_str("    ; ");
                match &data.value {
                    Some(v) => out.push_str(&format!("{}: {}", key, v.print(-1, -1, 0))),
                    None => out.push_str(&format!(":{}:", key)),
                }
                out.push('\n');
            }
        }
    }

    let count = xact.posts.len();
    let mut account_width = w.account_width.unwrap_or(36);
    for &p in &xact.posts {
        let n = length(&account_name(j, xact.item.state, &j.posts[p]));
        if account_width < n {
            account_width = n;
        }
    }

    for (i, &p) in xact.posts.iter().enumerate() {
        let index = i + 1;
        let post = &j.posts[p];
        if !w.generated && post.item.has_any(ITEM_TEMP | ITEM_GENERATED) && !post.has_flags(POST_ANONYMIZED) {
            continue;
        }
        out.push_str("    ");
        let name = account_name(j, xact.item.state, post);
        let is_balance_assignment = post.has_flags(POST_CALCULATED) && post.assigned_amount.is_some();
        if !post.has_flags(POST_CALCULATED) || is_balance_assignment || w.generated {
            out.push_str(&name);
            let slip = account_width.wrapping_sub(length(&name));
            let first = &j.posts[xact.posts[0]];
            let amt = if is_balance_assignment {
                let s = format!(" = {}", Value::Amount(post.assigned_amount.clone().unwrap()).print(-1, -1, 0));
                let padding = w.amount_width as i64 - length(&s) as i64;
                if padding > 0 {
                    format!("{}{}", " ".repeat(padding as usize), s)
                } else {
                    s
                }
            } else if let Some(e) = &post.amount_expr {
                justify(&e.text, w.amount_width as i32, true, false)
            } else if count == 2
                && index == 2
                && post_has_simple_amount(post)
                && post_has_simple_amount(first)
                && post.must_balance()
                && first.must_balance()
                && first.amount.as_ref().and_then(|a| a.commodity().cloned()) == post.amount.as_ref().and_then(|a| a.commodity().cloned())
            {
                String::new()
            } else {
                let suppress_computed = !w.generated && !post.has_flags(POST_AMOUNT_USER_ANNOTATED);
                let mut flags = PRINT_RIGHT_JUSTIFY;
                if suppress_computed {
                    flags |= PRINT_NO_COMPUTED_ANNOTATIONS;
                }
                if post.has_flags(POST_AMOUNT_USER_ANNOTATED) {
                    flags |= PRINT_PRESERVE_TOTAL_COST;
                }
                match &post.amount {
                    Some(a) if a.is_zero() => justify(&a.print(flags), w.amount_width as i32, true, false),
                    Some(a) => Value::Amount(a.clone()).print(w.amount_width as i32, -1, flags),
                    None => Value::Null.print(w.amount_width as i32, -1, flags),
                }
            };
            let amt_slip = amt.len() - amt.trim_start().len();
            let mut trailer = String::new();
            if slip.wrapping_add(amt_slip) < 2 {
                trailer.push_str(&" ".repeat(2 - (slip + amt_slip)));
            }
            trailer.push_str(&amt);
            if let Some(cost) = &post.given_cost {
                if !post.item.has_any(POST_CALCULATED | POST_COST_CALCULATED) {
                    let mut op = if post.has_flags(POST_COST_IN_FULL) { "@@".to_string() } else { "@".to_string() };
                    if post.has_flags(POST_COST_VIRTUAL) {
                        op = format!("({})", op);
                    }
                    if post.has_flags(POST_COST_FIXATED) {
                        op.push('=');
                    }
                    let shown = if post.has_flags(POST_COST_IN_FULL) {
                        cost.abs()
                    } else {
                        match post.amount.as_ref().map(|a| cost.divided_by(a)) {
                            Some(Ok(per)) => per.abs(),
                            _ => cost.abs(),
                        }
                    };
                    trailer.push_str(&format!(" {} {}", op, shown));
                }
            }
            if let Some(assigned) = &post.assigned_amount {
                if !is_balance_assignment {
                    trailer.push_str(&format!(" = {}", assigned));
                }
            }
            if !trailer.is_empty() {
                if slip > 0 {
                    out.push_str(&" ".repeat(slip));
                }
                out.push_str(&trailer);
            }
        } else {
            out.push_str(&name);
        }
        if let Some(note) = &post.item.note {
            let note = rewrite_note_dates(note, &post.item, custom);
            print_note(out, &note, post.item.has_flags(ITEM_NOTE_ON_NEXT_LINE), w.columns, 4 + account_width);
        }
        out.push('\n');
    }
}

/// `print_xacts`: collects each displayed posting's transaction once, prints at flush.
/// `raw` (`print --raw`) copies each transaction's source text instead.
pub struct PrintXacts {
    xacts: Vec<XactId>,
    seen: HashSet<XactId>,
    raw: bool,
}

impl PrintXacts {
    pub fn new() -> PrintXacts {
        PrintXacts { xacts: Vec::new(), seen: HashSet::new(), raw: false }
    }

    pub fn raw(raw: bool) -> PrintXacts {
        PrintXacts { raw, ..PrintXacts::new() }
    }
}

/// `print_item` without a prefix: the item's bytes from its source file, trailing line
/// ends dropped.
fn print_raw_item(out: &mut String, item: &Item, files: &mut HashMap<String, Option<Vec<u8>>>) {
    let Some(pos) = &item.pos else { return };
    if pos.pathname.is_empty() || pos.end_pos <= pos.beg_pos {
        return;
    }
    let data = files.entry(pos.pathname.to_string()).or_insert_with(|| std::fs::read(&*pos.pathname).ok());
    let Some(data) = data else { return };
    let beg = (pos.beg_pos as usize).min(data.len());
    let mut end = (pos.end_pos as usize).min(data.len());
    while end > beg && matches!(data[end - 1], b'\n' | b'\r') {
        end -= 1;
    }
    out.push_str(&String::from_utf8_lossy(&data[beg..end]));
}

impl Default for PrintXacts {
    fn default() -> Self {
        Self::new()
    }
}

impl PostHandler for PrintXacts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        if !cx.report.post_has(post, POST_EXT_DISPLAYED) {
            if let Some(x) = cx.journal.posts[post].xact {
                if self.seen.insert(x) {
                    self.xacts.push(x);
                }
            }
            cx.report.with_post(post, |x| x.flags |= POST_EXT_DISPLAYED);
        }
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        let rep = cx.report;
        if rep.group_title.borrow_mut().take().is_some() && !rep.first_group_title.replace(false) {
            cx.out.push('\n');
        }
        let width = |name: &str| -> Result<Option<usize>> {
            if rep.handled(name) {
                Ok(Some(lexical_cast_long(rep.opts.str(name)?)? as usize))
            } else {
                Ok(None)
            }
        };
        let w = Widths {
            columns: width("columns")?.unwrap_or(80),
            account_width: width("account-width")?,
            amount_width: width("amount-width")?.unwrap_or(12),
            generated: rep.handled("generated"),
            date_format: rep.handled("date-format").then(|| rep.opts.value("date-format").to_string()),
        };
        let mut files = HashMap::new();
        for (i, &x) in self.xacts.iter().enumerate() {
            if i > 0 {
                cx.out.push('\n');
            }
            if self.raw {
                print_raw_item(cx.out, &cx.journal.xacts[x].item, &mut files);
                cx.out.push('\n');
            } else {
                print_xact(cx.out, cx.journal, &w, x);
            }
        }
        Ok(())
    }
}
