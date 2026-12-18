//! Line-at-a-time command execution: `--script FILE` and the REPL on stdin (`main.cc`).

use std::io::{BufRead, Write};

use crate::error::{Error, Result};
use crate::session::{Failure, Session};

use super::{execute_command_wrapper, msg, report_error};

/// The original `split_arguments`: whitespace-separated words, with `'…'`, `"…"` and
/// backslash escapes (none inside single quotes).
pub fn split_arguments(line: &str) -> Result<Vec<String>> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if quote.is_none() && c.is_ascii_whitespace() {
            if !cur.is_empty() {
                args.push(std::mem::take(&mut cur));
            }
        } else if quote != Some('\'') && c == '\\' {
            match chars.next() {
                Some(n) => cur.push(n),
                None => return Err(Error::new(msg::BAD_BACKSLASH)),
            }
        } else if quote != Some('"') && c == '\'' {
            quote = if quote == Some('\'') { None } else { Some('\'') };
        } else if quote != Some('\'') && c == '"' {
            quote = if quote == Some('"') { None } else { Some('"') };
        } else {
            cur.push(c);
        }
    }
    if let Some(q) = quote {
        return Err(Error::new(msg::unterminated_string(q)));
    }
    if !cur.is_empty() {
        args.push(cur);
    }
    Ok(args)
}

/// Words of a line worth executing: not blank and not a `#` comment.
fn command_line(line: &str) -> Option<&str> {
    let p = line.trim_start_matches([' ', '\t']);
    (!p.is_empty() && !p.starts_with('#')).then_some(p)
}

/// How a line run ended the whole program, if it did.
enum Stop {
    Count(usize),
    Error(Error),
}

fn run_line(sess: &mut Session, p: &str) -> std::result::Result<i32, Stop> {
    let args = split_arguments(p).map_err(Stop::Error)?;
    execute_command_wrapper(sess, args, true).map_err(Stop::Count)
}

fn stopped(stop: Stop, status: i32) -> i32 {
    match stop {
        Stop::Count(n) => n as i32,
        Stop::Error(e) => {
            report_error(&e);
            status
        }
    }
}

fn read_journal(sess: &mut Session) -> std::result::Result<(), i32> {
    match sess.read_journal_files() {
        Ok(()) => Ok(()),
        Err(Failure::Error(e)) => {
            report_error(&e);
            Err(1)
        }
        Err(Failure::Count(n)) => Err(n as i32),
    }
}

/// `--script FILE`: every line in turn, stopping at the first that fails.
pub fn run_script(sess: &mut Session, path: &str) -> i32 {
    if let Err(code) = read_journal(sess) {
        return code;
    }
    let data = std::fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&data);
    let mut status = 0;
    for line in text.split('\n') {
        if status != 0 {
            break;
        }
        if let Some(p) = command_line(line) {
            status = match run_line(sess, p) {
                Ok(s) => s,
                Err(stop) => return stopped(stop, status),
            };
        }
    }
    status
}

/// No command given: the version banner, the journal, then one command per stdin line
/// until end of input or a line starting with `quit`. No prompt is shown, as with the
/// original's line editor when stdin is not a terminal.
pub fn run_repl(sess: &mut Session) -> i32 {
    let mut out = std::io::stdout();
    let _ = out.write_all(msg::VERSION_BANNER.as_bytes());
    let _ = out.flush();
    if let Err(code) = read_journal(sess) {
        return code;
    }
    let stdin = std::io::stdin();
    let mut buf = Vec::new();
    let mut input = stdin.lock();
    loop {
        buf.clear();
        match input.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let line = String::from_utf8_lossy(&buf);
        let line = line.strip_suffix('\n').unwrap_or(&line);
        if let Some(p) = command_line(line) {
            if p.starts_with("quit") {
                break;
            }
            if let Err(stop) = run_line(sess, p) {
                return stopped(stop, 1);
            }
        }
    }
    0
}
