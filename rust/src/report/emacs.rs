//! `emacs`/`lisp`: postings as Lisp s-expressions, one list per transaction
//! (`format_emacs_posts`).

use crate::datetime::current_date;
use crate::error::Result;
use crate::journal::item::State;
use crate::journal::{PostId, XactId};

use super::chain::{Ctx, PostHandler};
use super::POST_EXT_DISPLAYED;

#[derive(Default)]
pub struct FormatEmacsPosts {
    last_xact: Option<XactId>,
}

fn escape(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('"', "\\\"")
}

fn write_xact(cx: &mut Ctx, x: XactId) -> Result<()> {
    let j = &*cx.journal;
    let xact = &j.xacts[x];
    let mut s = match &xact.item.pos {
        Some(pos) => format!("\"{}\" {} ", escape(&pos.pathname), pos.beg_line),
        None => "\"\" -1 ".to_string(),
    };
    let date = if j.use_aux_date { xact.item.date_aux.or(xact.item.date) } else { xact.item.date };
    let date = date.unwrap_or_else(current_date);
    // mktime() of local midnight; the port has no time zones, so this is UTC.
    let secs = date.days_since_epoch() as i64 * 86400;
    if cx.report.handled("lisp-date-format") {
        let fmt = cx.report.opts.str("lisp-date-format")?;
        if fmt == "epoch" || fmt == "seconds" {
            s.push_str(&format!("{} ", secs));
        } else {
            s.push_str(&format!("\"{}\" ", date.format(fmt)));
        }
    } else {
        s.push_str(&format!("({} {} 0) ", secs / 65536, secs % 65536));
    }
    match xact.code() {
        Some(c) => s.push_str(&format!("\"{}\" ", escape(c))),
        None => s.push_str("nil "),
    }
    let payee = xact.payee();
    if payee.is_empty() {
        s.push_str("nil");
    } else {
        s.push_str(&format!("\"{}\"", escape(payee)));
    }
    s.push('\n');
    cx.out.push_str(&s);
    Ok(())
}

impl PostHandler for FormatEmacsPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        if cx.report.post_has(post, POST_EXT_DISPLAYED) {
            return Ok(());
        }
        let xact = cx.journal.posts[post].xact.expect("reported postings have a transaction");
        match self.last_xact {
            None => {
                cx.out.push_str("((");
                write_xact(cx, xact)?;
            }
            Some(last) if last != xact => {
                cx.out.push_str(")\n (");
                write_xact(cx, xact)?;
            }
            Some(_) => cx.out.push('\n'),
        }
        let j = &*cx.journal;
        let p = &j.posts[post];
        let line = p.item.pos.as_ref().map_or(-1, |pos| pos.beg_line as i64);
        let account = cx.report.reported_account(j, post);
        let amount = p.amount.as_ref().map(|a| a.to_string()).unwrap_or_default();
        let mut s = format!("  ({} \"{}\" \"{}\"", line, escape(j.fullname(account)), escape(&amount));
        s.push_str(match p.item.state {
            State::Uncleared => " nil",
            State::Cleared => " t",
            State::Pending => " pending",
        });
        if let Some(cost) = &p.cost {
            s.push_str(&format!(" \"{}\"", escape(&cost.to_string())));
        }
        if let Some(note) = &p.item.note {
            s.push_str(&format!(" \"{}\"", escape(note)));
        }
        s.push(')');
        cx.out.push_str(&s);
        self.last_xact = Some(xact);
        cx.report.with_post(post, |x| x.flags |= POST_EXT_DISPLAYED);
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        if self.last_xact.is_some() {
            cx.out.push_str("))\n");
        }
        Ok(())
    }
}
