//! Program flow of the original `main`: early argv scan, session setup (environment and
//! init file), command-line options, then one command, a script or the REPL.

pub mod msg;

use std::io::Write;

use crate::commands;
use crate::datetime::{self, DateTime};
use crate::error::{error_context, Error};
use crate::options::{process_arguments, CLI_SCOPES};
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

pub fn read_command_arguments(sess: &mut Session, args: Vec<String>) -> Result<Vec<String>, Error> {
    prescan_now(&args)?;
    process_arguments(sess, args, CLI_SCOPES)
}

fn execute_command(sess: &mut Session, args: Vec<String>) -> Result<(), Failure> {
    sess.flush_on_next_data_file = true;
    let verb = args[0].as_str();
    if let Some(pre) = commands::lookup_precommand(verb) {
        return commands::run_precommand(sess, pre, &args[1..]);
    }
    sess.journal.use_aux_date = sess.opts.handled("aux-date") && !sess.opts.handled("primary-date");
    sess.read_journal_files()?;
    sess.normalize_options(verb)?;
    let Some(name) = commands::lookup_command(verb) else {
        return Err(Failure::Error(Error::new(msg::unrecognized_command(verb))));
    };
    commands::run_command(sess, name, &args[1..])
}

/// Runs one command line: ordinary errors are reported and give 1; parse-error counts
/// pass through to become the exit status.
pub fn execute_command_wrapper(sess: &mut Session, args: Vec<String>) -> Result<i32, usize> {
    match execute_command(sess, args) {
        Ok(()) => Ok(0),
        Err(Failure::Error(e)) => {
            report_error(&e);
            Ok(1)
        }
        Err(Failure::Count(n)) => Err(n),
    }
}

pub fn run(args: Vec<String>) -> i32 {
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

    let remaining = match read_command_arguments(&mut sess, args) {
        Ok(r) => r,
        Err(e) => {
            report_error(&e);
            return 1;
        }
    };

    if sess.opts.handled("script") {
        return match sess.read_journal_files() {
            Ok(()) => 0,
            Err(Failure::Error(e)) => {
                report_error(&e);
                1
            }
            Err(Failure::Count(n)) => n as i32,
        };
    }
    if remaining.is_empty() {
        return 0;
    }
    let status = match execute_command_wrapper(&mut sess, remaining) {
        Ok(code) => code,
        Err(n) => n as i32,
    };
    let _ = std::io::stdout().flush();
    status
}
