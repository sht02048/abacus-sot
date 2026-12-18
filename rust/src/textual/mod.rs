mod directives;
mod timelog;
mod xacts;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::amount::Amount;
use crate::commodity::Commodity;
use crate::datetime::{self, DateTime};
use crate::error::{add_error_context, error_context, file_context, Error, Result};
use crate::journal::{AccountId, Journal, ParseLocation};

/// One `apply` entry; `Year` keeps the epoch to restore at `end apply`.
#[derive(Clone)]
pub enum ApplyValue {
    Year(Option<DateTime>),
    Account(AccountId),
    Tag(String),
    Fixed(Commodity, Amount),
}

#[derive(Clone)]
pub struct Application {
    pub label: String,
    pub value: ApplyValue,
    pub saved_year: Option<i32>,
}

/// Handles `--option` lines inside a journal; returns false for an unknown option.
pub type OptionHook<'h> = dyn FnMut(&mut Journal, &str, Option<&str>) -> Result<bool> + 'h;

pub struct ReadSettings<'h> {
    pub no_assertions: bool,
    pub option_hook: Option<&'h mut OptionHook<'h>>,
    /// `--master-account`: the account every posting is placed under.
    pub master: Option<AccountId>,
}

/// Counters shared with the original's `parse_context_t`.
#[derive(Default)]
struct Counts {
    errors: usize,
    count: usize,
    sequence: usize,
}

/// Parser state for one file (the original `instance_t`).
struct Instance<'a, 'h> {
    journal: &'a mut Journal,
    settings: &'a mut ReadSettings<'h>,
    data: Vec<u8>,
    pos: usize,
    pathname: Rc<str>,
    linenum: usize,
    line_beg_pos: u64,
    curr_pos: u64,
    counts: Counts,
    apply_stack: Vec<Application>,
    parent_apps: Vec<Application>,
    parents: Vec<String>,
    linebuf: timelog::LineBuffer,
    timelog: Vec<timelog::TimeEvent>,
}

pub enum ReadError {
    /// Parse errors were reported; the value is their count.
    Count(usize),
    Fatal(Error),
}

fn is_unicode_ws(c: char) -> bool {
    matches!(
        c as u32,
        0x85 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000
    )
}

pub(crate) fn skip_ws(s: &str) -> &str {
    s.trim_start_matches([' ', '\t', '\n'])
}

pub(crate) fn trim_ws(s: &str) -> &str {
    skip_ws(s.trim_end_matches([' ', '\t', '\n']))
}

/// Splits at the first space/tab (or, when `variable`, at a tab or two spaces); the rest
/// starts at the next non-blank. `None` when there is no separator.
pub(crate) fn next_element(s: &str, variable: bool) -> (&str, Option<&str>) {
    let b = s.as_bytes();
    for i in 0..b.len() {
        if b[i] != b' ' && b[i] != b'\t' {
            continue;
        }
        if !variable {
            return (&s[..i], Some(skip_ws(&s[i + 1..])));
        } else if b[i] == b'\t' {
            return (&s[..i], Some(skip_ws(&s[i + 1..])));
        } else if b.get(i + 1) == Some(&b' ') {
            return (&s[..i], Some(skip_ws(&s[i + 2..])));
        }
    }
    (s, None)
}

/// The working directory, spelled as `$PWD` when that names the same directory (macOS
/// resolves `/tmp` to `/private/tmp`; the recorded paths use the unresolved form).
pub fn current_dir() -> PathBuf {
    let real = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    if let Ok(pwd) = std::env::var("PWD") {
        let pwd = PathBuf::from(pwd);
        if pwd.is_absolute() && pwd.canonicalize().ok() == real.canonicalize().ok() {
            return pwd;
        }
    }
    real
}

pub(crate) fn absolute(path: &Path) -> PathBuf {
    if path.as_os_str().is_empty() {
        let mut dir = current_dir().into_os_string();
        dir.push("/");
        return dir.into();
    }
    let p = if path.is_absolute() {
        path.to_path_buf()
    } else {
        current_dir().join(path)
    };
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

impl<'a, 'h> Instance<'a, 'h> {
    fn location(&self) -> String {
        file_context(&self.pathname, self.linenum)
    }

    fn sync_location(&mut self) {
        self.journal.current = Some(ParseLocation { pathname: self.pathname.to_string(), linenum: self.linenum });
    }

    fn warning(&self, msg: &str) {
        crate::error::warning(&format!("{} {}", self.location(), msg));
    }

    fn eof(&self) -> bool {
        self.pos >= self.data.len()
    }

    fn peek(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    fn peek_whitespace_line(&self) -> bool {
        matches!(self.peek(), Some(b' ' | b'\t'))
    }

    fn peek_line_indent(&self) -> usize {
        let mut n = 0;
        while matches!(self.data.get(self.pos + n), Some(b' ' | b'\t')) {
            n += 1;
        }
        n
    }

    /// Reads one line (BOM on line 1 and trailing whitespace removed); None at EOF.
    fn read_line(&mut self) -> Option<String> {
        self.line_beg_pos = self.curr_pos;
        if self.eof() {
            return None;
        }
        let start = self.pos;
        let end = self.data[start..].iter().position(|&c| c == b'\n').map(|i| start + i);
        let (line_end, next) = match end {
            Some(e) => (e, e + 1),
            None => (self.data.len(), self.data.len()),
        };
        self.pos = next;
        self.linenum += 1;
        self.curr_pos = self.line_beg_pos + (line_end - start) as u64;
        if end.is_some() {
            self.curr_pos += 1;
        }
        let mut bytes = &self.data[start..line_end];
        if self.linenum == 1 && bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            bytes = &bytes[3..];
        }
        let mut line = String::from_utf8_lossy(bytes).into_owned();
        while line.ends_with(|c: char| c.is_ascii() && crate::cursor::is_space(c as u8)) {
            line.pop();
        }
        while line.ends_with(is_unicode_ws) {
            line.pop();
        }
        self.linebuf.store(bytes, line.len().min(bytes.len()));
        self.sync_location();
        Some(line)
    }

    fn applications(&self) -> impl Iterator<Item = &Application> {
        self.apply_stack.iter().rev().chain(self.parent_apps.iter().rev())
    }

    fn top_account(&self) -> AccountId {
        self.applications()
            .find_map(|a| match a.value {
                ApplyValue::Account(id) => Some(id),
                _ => None,
            })
            .unwrap_or(self.journal.master)
    }

    fn next_sequence(&mut self) -> usize {
        let s = self.counts.sequence;
        self.counts.sequence += 1;
        s
    }

    fn parse(&mut self) {
        self.linenum = 0;
        self.curr_pos = 0;
        let mut error_flag = false;
        while !self.eof() && self.peek() != Some(b'^') {
            if let Err(err) = self.read_next_directive(&mut error_flag) {
                error_flag = true;
                let current = error_context();
                for p in &self.parents {
                    add_error_context(&format!("In file included from {}", p));
                }
                add_error_context(&format!("While parsing file {}", self.location()));
                let ctx = error_context();
                let mut out = String::new();
                if !ctx.is_empty() {
                    out.push_str(&ctx);
                    out.push('\n');
                }
                if !current.is_empty() {
                    out.push_str(&current);
                    out.push('\n');
                }
                out.push_str("Error: ");
                out.push_str(&err.msg);
                out.push('\n');
                eprint!("{}", out);
                self.counts.errors += 1;
            }
        }
        if let Some(front) = self.apply_stack.last() {
            if let ApplyValue::Year(epoch) = front.value {
                datetime::set_epoch(epoch);
                datetime::set_year_directive(front.saved_year);
            }
        }
        if let Err(err) = self.timelog_close() {
            let _ = error_context();
            eprintln!("Error: {}", err.msg);
            self.counts.errors += 1;
        }
    }

    fn read_next_directive(&mut self, error_flag: &mut bool) -> Result<()> {
        let Some(line) = self.read_line() else { return Ok(()) };
        if line.is_empty() {
            return Ok(());
        }
        let first = line.as_bytes()[0];
        if !crate::cursor::is_space(first) {
            *error_flag = false;
        }
        match first {
            b' ' | b'\t' => {
                if !*error_flag {
                    return Err(Error::new("Unexpected whitespace at beginning of line"));
                }
            }
            b';' | b'#' | b'%' | b'*' | b'|' => {}
            b'-' => self.option_directive(&line)?,
            b'0'..=b'9' => self.xact_directive(&line)?,
            b'=' => self.automated_xact_directive(&line)?,
            b'~' => self.period_xact_directive(&line)?,
            _ => {
                let rest = if first == b'@' || first == b'!' { &line[1..] } else { &line[..] };
                if !self.general_directive(rest)? {
                    let c = rest.as_bytes().first().copied().unwrap_or(0);
                    match c {
                        b'A' => self.default_account_directive(&rest[1..])?,
                        b'C' => self.price_conversion_directive(rest)?,
                        b'D' => self.default_commodity_directive(rest)?,
                        b'N' => self.nomarket_directive(rest)?,
                        b'P' => self.price_xact_directive(rest)?,
                        b'Y' => {
                            if rest.len() == 1 {
                                return Err(Error::new(format!("Directive '{}' requires an argument", c as char)));
                            }
                            self.apply_year_directive(Some(&rest[1..]), false)?;
                        }
                        b'i' | b'I' => self.clock_in_directive(rest, c == b'I')?,
                        b'o' | b'O' => self.clock_out_directive(rest, c == b'O')?,
                        b'h' | b'b' => {}
                        _ => return Err(Error::new(format!("Unrecognized source line '{}'", rest))),
                    }
                }
            }
        }
        Ok(())
    }
}

/// Reads one journal file into `journal`. Parse errors are printed as they occur and
/// reported as `ReadError::Count`; an unreadable file is `ReadError::Fatal`.
pub fn read_journal_file(journal: &mut Journal, path: &str, settings: &mut ReadSettings) -> std::result::Result<usize, ReadError> {
    if path == "-" {
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut std::io::stdin(), &mut data).map_err(|e| ReadError::Fatal(Error::new(e.to_string())))?;
        return read_journal_data(journal, "", data, settings);
    }
    let abs = absolute(Path::new(path));
    if !abs.exists() || abs.is_dir() {
        return Err(ReadError::Fatal(Error::new(format!("Cannot read journal file \"{}\"", abs.display()))));
    }
    let data = std::fs::read(&abs).map_err(|e| ReadError::Fatal(Error::new(e.to_string())))?;
    read_journal_data(journal, &abs.to_string_lossy(), data, settings)
}

pub fn read_journal_data(
    journal: &mut Journal,
    pathname: &str,
    data: Vec<u8>,
    settings: &mut ReadSettings,
) -> std::result::Result<usize, ReadError> {
    let master = settings.master.unwrap_or(journal.master);
    let (errors, count) = {
        let mut inst = Instance {
            journal,
            settings,
            data,
            pos: 0,
            pathname: Rc::from(pathname),
            linenum: 0,
            line_beg_pos: 0,
            curr_pos: 0,
            counts: Counts { errors: 0, count: 0, sequence: 1 },
            apply_stack: vec![Application { label: "account".into(), value: ApplyValue::Account(master), saved_year: None }],
            parent_apps: Vec::new(),
            parents: Vec::new(),
            linebuf: Default::default(),
            timelog: Vec::new(),
        };
        inst.parse();
        (inst.counts.errors, inst.counts.count)
    };
    journal.current = None;
    if errors > 0 {
        return Err(ReadError::Count(errors));
    }
    Ok(count)
}

#[cfg(test)]
mod tests;
