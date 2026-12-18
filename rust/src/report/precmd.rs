//! Diagnostic pre-commands, run without reading the journal (`precmd.cc`, and
//! `template_command` from `draft.cc`): eval, parse/expr, format, period, args/query,
//! template.

use crate::commodity;
use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::format::Format;
use crate::journal::{ObjRef, PostId};
use crate::query::{Query, QueryKind};
use crate::session::Session;
use crate::textual::{read_journal_data, ReadSettings};
use crate::times::{show_period_tokens, DateInterval};
use crate::value::Value;

use super::Report;

const SAMPLE_XACT: &str = "2004/05/27 Book Store
    ; This note applies to all postings. :SecondTag:
    Expenses:Books                 20 BOOK @ $10
    ; Metadata: Some Value
    ; Typed:: $100 + $200
    ; :ExampleTag:
    ; Here follows a note describing the posting.
    Liabilities:MasterCard        $-200.00
";

fn report_of(sess: &Session) -> Report<'_> {
    let mut report = Report::new(&sess.opts);
    report.terminus = sess.report.terminus;
    report.origin = sess.report.origin;
    report.budget_flags = sess.report.budget_flags;
    report
}

/// Parses the sample transaction into the session journal and returns the first posting
/// of the journal's first transaction (the sample, unless a journal is already loaded).
fn sample_post(sess: &mut Session, out: &mut String) -> Result<PostId> {
    out.push_str("--- Context is first posting of the following transaction ---\n");
    out.push_str(SAMPLE_XACT);
    out.push('\n');
    let saved_comma = commodity::decimal_comma_by_default();
    commodity::set_decimal_comma_by_default(false);
    let mut settings = ReadSettings { no_assertions: false, option_hook: None, master: None };
    let read = read_journal_data(&mut sess.journal, "", SAMPLE_XACT.as_bytes().to_vec(), &mut settings);
    commodity::set_decimal_comma_by_default(saved_comma);
    if let Err(crate::textual::ReadError::Fatal(e)) = read {
        return Err(e);
    }
    let j = &sess.journal;
    j.xact_list.first().and_then(|&x| j.xacts[x].posts.first().copied()).ok_or_else(|| Error::new("No sample posting"))
}

fn usage(name: &str) -> Error {
    Error::new(format!("Usage: {} TEXT", name))
}

pub fn eval(sess: &Session, args: &[String], out: &mut String) -> Result<()> {
    let expr = Expr::parse(&args.join(" "))?;
    let report = report_of(sess);
    let mut env = report.env(&sess.journal);
    let result = expr.calc(&mut env)?.strip_annotations_keeping(&report.what_to_keep());
    if !result.is_null() {
        out.push_str(&result.print(-1, -1, 0));
        out.push('\n');
    }
    Ok(())
}

/// `parse`/`expr`: every stage of an expression. Node addresses cannot match the
/// original; they are this process's own.
pub fn parse(sess: &mut Session, arg: &str, out: &mut String) -> Result<()> {
    if arg.is_empty() {
        return Err(usage("parse"));
    }
    let post = sample_post(sess, out)?;
    out.push_str("--- Input expression ---\n");
    out.push_str(arg);
    out.push('\n');
    out.push_str("\n--- Text as parsed ---\n");
    let expr = Expr::parse(arg)?;
    out.push_str(&expr.print());
    out.push('\n');
    out.push_str("\n--- Expression tree ---\n");
    if let Some(op) = expr.op() {
        op.dump(out, 0, &|_| None);
    }
    let report = report_of(sess);
    let mut env = report.env(&sess.journal);
    env.push_obj(ObjRef::Post(post));
    expr.compile();
    out.push_str("\n--- Compiled tree ---\n");
    if let Some(op) = expr.op() {
        op.dump(out, 0, &|name| env.lookup(name));
    }
    out.push_str("\n--- Calculated value ---\n");
    let result = expr.calc(&mut env)?;
    out.push_str(&result.strip_annotations_keeping(&report.what_to_keep()).dump(true));
    out.push('\n');
    Ok(())
}

pub fn format(sess: &mut Session, args: &[String], out: &mut String) -> Result<()> {
    let arg = args.join(" ");
    if arg.is_empty() {
        return Err(usage("format"));
    }
    let post = sample_post(sess, out)?;
    out.push_str("--- Input format string ---\n");
    out.push_str(&arg);
    out.push_str("\n\n");
    out.push_str("--- Format elements ---\n");
    let fmt = Format::parse(&arg)?;
    out.push_str(&fmt.dump());
    out.push_str("\n--- Formatted string ---\n");
    let report = report_of(sess);
    let mut env = report.env(&sess.journal);
    env.push_obj(ObjRef::Post(post));
    out.push('"');
    out.push_str(&fmt.calc(&mut env)?);
    out.push_str("\"\n");
    Ok(())
}

pub fn period(args: &[String], out: &mut String) -> Result<()> {
    let arg = args.join(" ");
    if arg.is_empty() {
        return Err(usage("period"));
    }
    show_period_tokens(&arg, out)?;
    out.push('\n');
    let mut interval = DateInterval::parse(&arg)?;
    interval.dump(out)
}

fn dump_args(args: &[String], out: &mut String) {
    out.push_str("--- Input arguments ---\n");
    if args.is_empty() {
        out.push_str("null");
    } else {
        let seq = Value::Sequence(args.iter().map(|a| Value::String(a.clone())).collect());
        out.push_str(&seq.dump(true));
    }
    out.push_str("\n\n");
}

/// `args`/`query`: the limit and display predicates a report would get, each shown as by
/// `parse`.
pub fn query(sess: &mut Session, args: &[String], out: &mut String) -> Result<()> {
    dump_args(args, out);
    if args.is_empty() {
        return Ok(());
    }
    let mut q = Query::new(args, !sess.opts.handled("collapse"));
    q.parse(false)?;
    if let Some(limit) = q.sections.get(&QueryKind::Limit).cloned() {
        parse(sess, &limit, out)?;
    }
    if let Some(show) = q.sections.get(&QueryKind::Show).cloned() {
        out.push_str("\n====== Display predicate ======\n\n");
        parse(sess, &show, out)?;
    }
    Ok(())
}

pub fn template(args: &[String], out: &mut String) -> Result<()> {
    dump_args(args, out);
    super::draft::template(args, out)
}
