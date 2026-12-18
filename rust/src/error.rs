use std::cell::RefCell;
use std::fmt;

use crate::amount::AmountError;

/// An error carrying the exact text printed after `Error: `. Context lines live in the
/// thread-local context buffer, like the original's `add_error_context`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub msg: String,
    /// The original threw a `calc_error` (format evaluation adds its own context for these).
    pub calc: bool,
}

impl Error {
    pub fn new(msg: impl Into<String>) -> Error {
        Error { msg: msg.into(), calc: false }
    }

    pub fn calc(msg: impl Into<String>) -> Error {
        Error { msg: msg.into(), calc: true }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl From<AmountError> for Error {
    fn from(e: AmountError) -> Error {
        Error { msg: e.msg, calc: false }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

thread_local! {
    static CONTEXT: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Appends a context line; an empty line is dropped when the buffer is still empty,
/// exactly as the original stream-position check does.
pub fn add_error_context(msg: &str) {
    CONTEXT.with(|c| {
        let mut c = c.borrow_mut();
        if !c.is_empty() {
            c.push('\n');
        }
        c.push_str(msg);
    });
}

/// Returns and clears the accumulated context.
pub fn error_context() -> String {
    CONTEXT.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

pub fn file_context(path: &str, line: usize) -> String {
    format!("\"{}\", line {}:", path, line)
}

pub fn line_context(line: &str, pos: usize, end_pos: usize) -> String {
    let mut buf = format!("  {}\n", line);
    if pos != 0 {
        buf.push_str("  ");
        if end_pos == 0 {
            buf.push_str(&" ".repeat(pos));
            buf.push('^');
        } else {
            for i in 0..end_pos {
                buf.push(if i >= pos { '^' } else { ' ' });
            }
        }
    }
    buf
}

/// Quotes the source bytes `[pos, end_pos)` of `file`, one prefixed line per non-empty line.
pub fn source_context(file: &str, pos: u64, end_pos: u64, prefix: &str) -> String {
    if end_pos <= pos || file.is_empty() {
        return "<no source context>".to_string();
    }
    const MAX: u64 = 4096;
    let len = end_pos - pos;
    let truncated = len > MAX;
    let read_len = len.min(MAX) as usize;
    let data = std::fs::read(file).unwrap_or_default();
    let start = (pos as usize).min(data.len());
    let end = (start + read_len).min(data.len());
    let content = String::from_utf8_lossy(&data[start..end]).into_owned();
    let mut out = String::new();
    let mut first = true;
    for line in content.split(['\r', '\n']) {
        if line.is_empty() {
            continue;
        }
        if !first {
            out.push('\n');
        }
        first = false;
        out.push_str(prefix);
        out.push_str(line);
    }
    if truncated {
        out.push('\n');
        out.push_str(prefix);
        out.push_str("...(context truncated)");
    }
    out
}

pub fn warning(msg: &str) {
    eprintln!("Warning: {}", msg);
}
