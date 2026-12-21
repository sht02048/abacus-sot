//! The report commands: `balance`, `register`, `csv`, `print` and the listings
//! `accounts`, `payees`, `tags`, `commodities`, and the price reports.

use std::io::Write;

use crate::datetime::DateTime;
use crate::error::{Error, Result};
use crate::options::{BUDGET_BUDGETED, BUDGET_WRAP_VALUES};
use crate::session::{lexical_cast_long, Session};

use super::accounts::{accounts_report, FormatAccounts};
use super::chain::{posts_report, posts_report_grouped, posts_report_quick, posts_report_quick_grouped, Ctx, Handler};
use super::lists::{ReportAccounts, ReportCommodities, ReportPayees, ReportTags};
use super::posts::FormatPosts;
use super::prices::{commodities_report, pricemap, restore_limit, strip_state_limit};
use super::emacs::FormatEmacsPosts;
use super::print::PrintXacts;
use super::select::Source;
use super::xml::FormatPtree;
use super::stats::ReportStatistics;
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

/// The command's output stream: `--output FILE`, else the pager, else stdout.
pub(crate) fn write_output(sess: &Session, text: &str) -> Result<()> {
    let prefix = sess.output_prefix.take();
    let text = &(prefix + text);
    if sess.opts.handled("output") {
        let path = sess.opts.value("output");
        if path != "-" {
            let mut f = std::fs::File::create(path).map_err(|e| Error::new(e.to_string()))?;
            let _ = f.write_all(text.as_bytes());
            return Ok(());
        }
    }
    if sess.opts.handled("pager") {
        pipe_to_pager(sess.opts.value("pager"), text);
        return Ok(());
    }
    if text.is_empty() {
        return Ok(());
    }
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes());
    let _ = out.flush();
    Ok(())
}

/// The original splits the pager on whitespace and `execvp`s it without a shell.
fn pipe_to_pager(pager: &str, text: &str) {
    let _ = std::io::stdout().flush();
    let parts: Vec<&str> = pager.split_whitespace().collect();
    let ok = match parts.split_first() {
        Some((prog, _)) if !crate::cli::program_in_path(prog) => {
            eprintln!("execvp: No such file or directory");
            false
        }
        Some((prog, args)) => match std::process::Command::new(prog).args(args).stdin(std::process::Stdio::piped()).spawn() {
            Ok(mut child) => {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                child.wait().map(|s| s.success()).unwrap_or(false)
            }
            Err(e) => {
                let msg = e.to_string();
                eprintln!("execvp: {}", msg.split(" (os error").next().unwrap_or(&msg));
                false
            }
        },
        None => false,
    };
    if !ok {
        eprintln!("Warning: pager process exited abnormally");
    }
}

/// The listing commands' handlers, which only see the outer chain.
fn quick_handler(name: &str) -> Handler {
    match name {
        "accounts" => Box::new(ReportAccounts::default()),
        "payees" => Box::new(ReportPayees::default()),
        "tags" => Box::new(ReportTags::default()),
        "commodities" => Box::new(ReportCommodities::default()),
        _ => Box::new(ReportStatistics::default()),
    }
}

enum Kind {
    Posts(FormatPosts),
    Commodities(FormatPosts),
    Accounts(FormatAccounts),
    Print(bool),
    Quick(Handler),
    Handler(Handler),
    Draft(crate::journal::XactId),
    Convert(Vec<String>),
}

/// Runs `name` (canonical verb) with its query arguments; output written so far is
/// flushed even when the report fails midway.
pub fn run(sess: &mut Session, name: &str, args: &[String]) -> Result<bool> {
    let kind = match name {
        "balance" | "cleared" | "budget" => {
            let fmt = if name == "budget" {
                sess.option_on("amount", Some("#budget"), Some("(amount, 0)"))?;
                sess.report.budget_flags |= BUDGET_WRAP_VALUES;
                if sess.report.budget_flags & !BUDGET_WRAP_VALUES == 0 {
                    sess.report.budget_flags |= BUDGET_BUDGETED;
                }
                report_format(sess, "budget-format")
            } else if name == "cleared" {
                sess.option_on("amount", Some("#cleared"), Some("(amount, cleared ? amount : 0)"))?;
                report_format(sess, "cleared-format")
            } else {
                if !sess.opts.handled("amount-width") {
                    sess.opts.set_value("amount-width", "20");
                }
                report_format(sess, "balance-format")
            };
            Kind::Accounts(FormatAccounts::new(
                &fmt,
                maybe_format(sess, "prepend-format")?.as_deref(),
                prepend_width(sess)?,
                maybe_format(sess, "append-format")?.as_deref(),
            )?)
        }
        "register" | "csv" | "prices" | "pricedb" => {
            let option = match name {
                "csv" => "csv-format",
                "prices" => "prices-format",
                "pricedb" => "pricedb-format",
                _ => "register-format",
            };
            let fmt = report_format(sess, option);
            let h = FormatPosts::new(
                &fmt,
                maybe_format(sess, "prepend-format")?.as_deref(),
                prepend_width(sess)?,
                maybe_format(sess, "append-format")?.as_deref(),
            )?;
            if name.starts_with("price") {
                Kind::Commodities(h)
            } else {
                Kind::Posts(h)
            }
        }
        "pricemap" => {
            let moment = match args.first() {
                Some(a) => Some(DateTime::from_date(crate::datetime::parse_date(a).map_err(Error::new)?)),
                None => None,
            };
            let mut out = String::new();
            pricemap(&mut out, moment);
            write_output(sess, &out)?;
            return Ok(true);
        }
        "print" => Kind::Print(sess.opts.handled("raw")),
        "equity" => {
            sess.option_on("generated", Some("#equity"), None)?;
            Kind::Print(false)
        }
        "emacs" | "lisp" => Kind::Handler(Box::new(FormatEmacsPosts::default())),
        "xml" => Kind::Handler(Box::new(FormatPtree::default())),
        "select" => match super::select::prepare(sess, args)? {
            Source::Posts(fmt) => Kind::Posts(FormatPosts::new(&fmt, None, 0, None)?),
            Source::Commodities(fmt) => Kind::Commodities(FormatPosts::new(&fmt, None, 0, None)?),
            Source::Accounts(fmt) => Kind::Accounts(FormatAccounts::new(&fmt, None, 0, None)?),
            Source::Xacts => Kind::Print(sess.opts.handled("raw")),
        },
        "entry" | "xact" | "draft" => match super::draft::draft(&mut sess.journal, args)? {
            Some(xid) => {
                sess.option_on("limit", Some("#xact"), Some("actual"))?;
                Kind::Draft(xid)
            }
            None => return Ok(true),
        },
        "convert" => Kind::Convert(args.to_vec()),
        "echo" => {
            let first = args.first().ok_or_else(|| Error::new("Too few arguments to function"))?;
            write_output(sess, &format!("{}\n", first))?;
            return Ok(true);
        }
        "accounts" | "payees" | "tags" | "commodities" | "stats" => Kind::Quick(quick_handler(name)),
        _ => return Ok(false),
    };
    if !matches!(name, "select" | "entry" | "xact" | "draft" | "convert") {
        sess.parse_query_args(args, &format!("#{}", name))?;
    }
    let saved_limit = if matches!(kind, Kind::Commodities(_)) { strip_state_limit(&mut sess.opts) } else { None };

    let mut out = String::new();
    let result = {
        let mut report = Report::new(&sess.opts);
        report.terminus = sess.report.terminus;
        report.origin = sess.report.origin;
        report.budget_flags = sess.report.budget_flags;
        let mut cx = Ctx { journal: &mut sess.journal, report: &report, out: &mut out };
        let grouped = sess.opts.handled("group-by");
        match kind {
            Kind::Posts(h) if grouped => posts_report_grouped(&mut cx, Box::new(move || Box::new(h.clone()))),
            Kind::Quick(_) if grouped => {
                let name = name.to_string();
                posts_report_quick_grouped(&mut cx, Box::new(move || quick_handler(&name)))
            }
            Kind::Print(raw) if grouped => posts_report_grouped(&mut cx, Box::new(move || Box::new(PrintXacts::raw(raw)))),
            Kind::Posts(h) => posts_report(&mut cx, Box::new(h)),
            Kind::Handler(h) => posts_report(&mut cx, h),
            Kind::Convert(args) => super::convert::convert(&mut cx, &args),
            Kind::Draft(xid) => super::chain::xact_report(&mut cx, Box::new(PrintXacts::raw(false)), xid),
            Kind::Commodities(h) => commodities_report(&mut cx, Box::new(h)),
            Kind::Accounts(h) => accounts_report(&mut cx, h),
            Kind::Print(raw) => posts_report(&mut cx, Box::new(PrintXacts::raw(raw))),
            Kind::Quick(h) => posts_report_quick(&mut cx, h),
        }
    };
    restore_limit(&mut sess.opts, saved_limit);
    write_output(sess, &out)?;
    result.map(|_| true)
}
