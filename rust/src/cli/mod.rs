//! Program flow of the original `main`: early argv scan, session setup (environment and
//! init file), command-line options, then one command, a script or the REPL.

pub mod msg;
mod repl;

use std::io::Write;

use crate::commands;
use crate::datetime::{self, DateTime};
use crate::error::{error_context, Error};
use crate::options::{process_arguments, Scope, CLI_SCOPES, REPL_SCOPES};
use crate::session::{Failure, Session};
use crate::times::DateInterval;

/// What `handle_debug_options` takes from argv before anything else: only exact tokens.
#[derive(Default)]
struct Early {
    args_only: bool,
    init_file: Option<String>,
}

fn handle_debug_options(args: &[String]) -> Early {
    let mut e = Early::default();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--args-only" {
            e.args_only = true;
        } else if i + 1 < args.len() && a == "--init-file" {
            e.init_file = Some(args[i + 1].clone());
            i += 1;
        } else if i + 1 < args.len() && (a == "--debug" || a == "--trace") {
            i += 1;
        }
        i += 1;
    }
    e
}

pub fn program_in_path(prog: &str) -> bool {
    if prog.contains('/') {
        return std::path::Path::new(prog).is_file();
    }
    let path = std::env::var("PATH").unwrap_or_else(|_| "/bin:/usr/bin".to_string());
    path.split(':').any(|d| {
        let d = if d.is_empty() { "." } else { d };
        std::path::Path::new(d).join(prog).is_file()
    })
}

/// `--help`: shows `man 1 abacus` and exits 0 whatever happens. A missing `man` is
/// reported the way the original's forked child does, with `perror("execlp: man")`.
pub fn visit_man_page() -> ! {
    let _ = std::io::stdout().flush();
    if !program_in_path("man") {
        let _ = writeln!(std::io::stderr(), "execlp: man: No such file or directory");
    } else {
        let _ = std::process::Command::new("man").args(["1", "abacus"]).status();
    }
    std::process::exit(0)
}

/// Prints pending context lines and the message, after flushing stdout.
pub fn report_error(e: &Error) {
    let _ = std::io::stdout().flush();
    let ctx = error_context();
    let mut err = std::io::stderr().lock();
    if !ctx.is_empty() {
        let _ = writeln!(err, "{}", ctx);
    }
    let _ = writeln!(err, "{}{}", msg::ERROR_PREFIX, e.msg);
}

/// `--now` takes effect before any other option so `--begin` and friends see it.
fn prescan_now(args: &[String]) -> Result<(), Error> {
    for (i, a) in args.iter().enumerate() {
        let Some(rest) = a.strip_prefix("--") else { continue };
        let value = if rest == "now" {
            args.get(i + 1).map(String::as_str)
        } else {
            rest.strip_prefix("now=")
        };
        if let Some(v) = value {
            if let Some(b) = DateInterval::parse(v)?.begin() {
                datetime::set_epoch(Some(DateTime::from_date(b)));
            }
            break;
        }
    }
    Ok(())
}

pub fn read_command_arguments(sess: &mut Session, args: Vec<String>, scopes: &[Scope]) -> Result<Vec<String>, Error> {
    prescan_now(&args)?;
    process_arguments(sess, args, scopes)
}

/// One command; at the REPL (or in a script) the line's own options are read first and
/// the journal, already loaded, is not read again.
fn execute_command(sess: &mut Session, args: Vec<String>, at_repl: bool) -> Result<(), Failure> {
    sess.flush_on_next_data_file = true;
    let args = if at_repl { read_command_arguments(sess, args, REPL_SCOPES)? } else { args };
    let Some(verb) = args.first().map(String::as_str) else { return Ok(()) };
    if let Some(pre) = commands::lookup_precommand(verb) {
        start_output(sess);
        let result = commands::run_precommand(sess, pre, &args[1..]);
        return finish_output(sess, result);
    }
    if !at_repl {
        sess.journal.use_aux_date = sess.opts.handled("aux-date") && !sess.opts.handled("primary-date");
        sess.read_journal_files()?;
    }
    sess.normalize_options(verb)?;
    let Some(name) = commands::lookup_command(verb) else {
        return Err(Failure::Error(Error::new(msg::unrecognized_command(verb))));
    };
    start_output(sess);
    let result = commands::run_command(sess, name, &args[1..]);
    finish_output(sess, result)
}

/// The output stream opens before the command runs; `--options` is written first.
fn start_output(sess: &Session) {
    if sess.opts.handled("options") {
        *sess.output_prefix.borrow_mut() = crate::options::report_options(&sess.opts);
    }
}

/// A command that wrote nothing still shows what `--options` put on the stream.
fn finish_output(sess: &Session, result: Result<(), Failure>) -> Result<(), Failure> {
    if !sess.output_prefix.borrow().is_empty() {
        let _ = crate::report::command::write_output(sess, "");
    }
    result
}

/// Runs one command line: ordinary errors are reported and give 1; parse-error counts
/// pass through to become the exit status. At the REPL each line gets its own copy of
/// the report state.
pub fn execute_command_wrapper(sess: &mut Session, args: Vec<String>, at_repl: bool) -> Result<i32, usize> {
    if at_repl {
        sess.push_report();
    }
    let mut result = execute_command(sess, args, at_repl);
    if at_repl {
        if let Err(e) = sess.pop_report() {
            if result.is_ok() {
                result = Err(Failure::Error(e));
            }
        }
    }
    match result {
        Ok(()) => Ok(0),
        Err(Failure::Error(e)) => {
            report_error(&e);
            Ok(1)
        }
        Err(Failure::Count(n)) => Err(n),
    }
}

pub fn run(args: Vec<String>) -> i32 {
    crate::pool::set_value_expr_hook(Some(std::rc::Rc::new(crate::expr::valuation_price)));
    let early = handle_debug_options(&args);
    let env: Vec<(String, String)> = std::env::vars_os()
        .map(|(k, v)| (k.to_string_lossy().into_owned(), v.to_string_lossy().into_owned()))
        .collect();
    let mut sess = match Session::initialize(early.init_file.as_deref(), early.args_only, &env) {
        Ok(s) => s,
        Err(Failure::Error(e)) => {
            let _ = writeln!(std::io::stderr(), "{}{}", msg::INIT_EXCEPTION_PREFIX, e.msg);
            return 1;
        }
        Err(Failure::Count(n)) => return n as i32,
    };
    sess.flush_on_next_data_file = true;

    let remaining = match read_command_arguments(&mut sess, args, CLI_SCOPES) {
        Ok(r) => r,
        Err(e) => {
            report_error(&e);
            return 1;
        }
    };

    if sess.opts.handled("script") {
        let path = sess.opts.value("script").to_string();
        return repl::run_script(&mut sess, &path);
    }
    if remaining.is_empty() {
        return repl::run_repl(&mut sess);
    }
    let status = match execute_command_wrapper(&mut sess, remaining, false) {
        Ok(code) => code,
        Err(n) => n as i32,
    };
    let _ = std::io::stdout().flush();
    status
}
