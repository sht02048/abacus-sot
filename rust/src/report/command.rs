//! The report commands built on the format engine: `balance`, `register`, `print`.

use std::io::Write;

use crate::error::{Error, Result};
use crate::session::{lexical_cast_long, Session};

use super::accounts::{accounts_report, FormatAccounts};
use super::chain::{posts_report, Ctx};
use super::posts::FormatPosts;
use super::print::PrintXacts;
use super::Report;

/// `report_format`: `--format` when given, else the command's own format option.
fn report_format(sess: &Session, option: &str) -> String {
    if sess.opts.handled("format") {
        sess.opts.value("format").to_string()
    } else {
        sess.opts.value(option).to_string()
    }
}

fn maybe_format(sess: &Session, option: &str) -> Result<Option<String>> {
    if sess.opts.handled(option) {
        Ok(Some(sess.opts.str(option)?.to_string()))
    } else {
        Ok(None)
    }
}

fn prepend_width(sess: &Session) -> Result<usize> {
    if sess.opts.handled("prepend-width") {
        Ok(lexical_cast_long(sess.opts.str("prepend-width")?)? as usize)
    } else {
        Ok(0)
    }
}

fn write_output(sess: &Session, text: &str) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    if sess.opts.handled("output") {
        let path = sess.opts.value("output");
        if path != "-" {
            let mut f = std::fs::File::create(path).map_err(|e| Error::new(e.to_string()))?;
            let _ = f.write_all(text.as_bytes());
            return Ok(());
        }
    }
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
    Ok(())
}

enum Kind {
    Posts(FormatPosts),
    Accounts(FormatAccounts),
    Print,
}

/// Runs `name` (canonical verb) with its query arguments; output written so far is
/// flushed even when the report fails midway.
pub fn run(sess: &mut Session, name: &str, args: &[String]) -> Result<bool> {
    let kind = match name {
        "balance" => {
            if !sess.opts.handled("amount-width") {
                sess.opts.set_value("amount-width", "20");
            }
            let fmt = report_format(sess, "balance-format");
            Kind::Accounts(FormatAccounts::new(
                &fmt,
                maybe_format(sess, "prepend-format")?.as_deref(),
                prepend_width(sess)?,
                maybe_format(sess, "append-format")?.as_deref(),
            )?)
        }
        "register" | "csv" => {
            let fmt = report_format(sess, if name == "csv" { "csv-format" } else { "register-format" });
            Kind::Posts(FormatPosts::new(
                &fmt,
                maybe_format(sess, "prepend-format")?.as_deref(),
                prepend_width(sess)?,
                maybe_format(sess, "append-format")?.as_deref(),
            )?)
        }
        "print" => Kind::Print,
        _ => return Ok(false),
    };
    sess.parse_query_args(args, &format!("#{}", name))?;

    let mut out = String::new();
    let result = {
        let report = Report::new(&sess.opts);
        let mut cx = Ctx { journal: &mut sess.journal, report: &report, out: &mut out };
        match kind {
            Kind::Posts(h) => posts_report(&mut cx, Box::new(h)),
            Kind::Accounts(h) => accounts_report(&mut cx, h),
            Kind::Print => posts_report(&mut cx, Box::new(PrintXacts::new())),
        }
    };
    write_output(sess, &out)?;
    result.map(|_| true)
}
