//! Reading journal, price-db and init files into the session's journal.

use std::path::{Path, PathBuf};

use crate::cli::msg;
use crate::error::{Error, Result};
use crate::journal::lots::LotPolicy;
use crate::journal::{AccountId, CheckingStyle, Journal};
use crate::options::{process_option, JOURNAL_SCOPES};
use crate::textual::{read_journal_data, read_journal_file, ReadError, ReadSettings};

use super::Session;

/// How a step failed: an ordinary error (reported, exit 1) or parse errors already printed
/// (the original's `error_count`, whose count becomes the exit status).
#[derive(Debug)]
pub enum Failure {
    Error(Error),
    Count(usize),
}

impl From<Error> for Failure {
    fn from(e: Error) -> Failure {
        Failure::Error(e)
    }
}

impl From<ReadError> for Failure {
    fn from(e: ReadError) -> Failure {
        match e {
            ReadError::Count(n) => Failure::Count(n),
            ReadError::Fatal(e) => Failure::Error(e),
        }
    }
}

/// `~` expansion and lexical normalization, as the original `resolve_path`.
fn resolve_path(p: &str) -> PathBuf {
    let expanded = match p.strip_prefix('~') {
        Some(rest) => format!("{}{}", std::env::var("HOME").unwrap_or_default(), rest),
        None => p.to_string(),
    };
    let mut out = PathBuf::new();
    for c in Path::new(&expanded).components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir if out.file_name().is_some() => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

impl Session {
    /// Reads one file (or stdin for `-` and `/dev/stdin`) with `--option` lines applied to
    /// this session. Returns the number of plain transactions read.
    pub fn read_file(&mut self, path: &str) -> std::result::Result<usize, ReadError> {
        self.read_file_under(path, None)
    }

    fn read_file_under(&mut self, path: &str, master: Option<AccountId>) -> std::result::Result<usize, ReadError> {
        let mut journal = std::mem::take(&mut self.journal);
        let no_assertions = journal.checking_style == CheckingStyle::Permissive;
        let result = {
            let this = &mut *self;
            // The journal is moved out while the parser holds it; option handlers expect it in
            // the session, so it is swapped back in for the duration of each handler.
            let mut hook = |j: &mut Journal, name: &str, value: Option<&str>| -> Result<bool> {
                let whence = j.current.as_ref().map(|c| c.pathname.clone()).unwrap_or_default();
                std::mem::swap(&mut this.journal, j);
                let r = process_option(this, &whence, name, JOURNAL_SCOPES, value, &format!("--{}", name));
                std::mem::swap(&mut this.journal, j);
                r
            };
            let mut settings = ReadSettings { no_assertions, option_hook: Some(&mut hook), master };
            if path == "-" || path == "/dev/stdin" {
                let mut data = Vec::new();
                std::io::Read::read_to_end(&mut std::io::stdin(), &mut data)
                    .map_err(|e| ReadError::Fatal(Error::new(e.to_string())))
                    .and_then(|_| read_journal_data(&mut journal, "", data, &mut settings))
            } else {
                read_journal_file(&mut journal, path, &mut settings)
            }
        };
        self.journal = journal;
        result
    }

    /// The original `session_t::read_data`: default `~/.abacus`, price database, then each
    /// `--file` in order, stopping at the first file with errors.
    pub fn read_journal_files(&mut self) -> std::result::Result<(), Failure> {
        let mut populated = false;
        if self.data_files.is_empty() {
            let file = std::env::var("HOME").ok().map(|h| Path::new(&h).join(".abacus"));
            match file {
                Some(f) if f.exists() => self.data_files.push(f.to_string_lossy().into_owned()),
                _ => return Err(Failure::Error(Error::new(msg::NO_JOURNAL))),
            }
            populated = true;
        }

        let master = if self.opts.handled("master-account") {
            let name = self.opts.str("master-account")?.to_string();
            Some(self.journal.find_account(&name)?)
        } else {
            None
        };

        let price_db = if self.opts.handled("price-db") {
            let p = resolve_path(self.opts.str("price-db")?);
            if !p.exists() {
                return Err(Failure::Error(Error::new(msg::price_db_not_found(&p.to_string_lossy()))));
            }
            p
        } else {
            match std::env::var("HOME") {
                Ok(h) => Path::new(&h).join(".pricedb"),
                Err(_) => PathBuf::from("./.abacusrc"),
            }
        };

        let o = &self.opts;
        let j = &mut self.journal;
        if o.handled("day-break") {
            j.day_break = true;
        }
        if o.handled("time-round") {
            let minutes = o.str("time-round")?.trim().parse::<i64>().map_err(|_| Error::new(msg::STOI))?;
            if minutes <= 0 || minutes > i32::MAX as i64 / 60 {
                return Err(Failure::Error(Error::new("time_round value too large")));
            }
            j.time_round = minutes * 60;
        }
        if o.handled("recursive-aliases") {
            j.recursive_aliases = true;
        }
        if o.handled("no-aliases") {
            j.no_aliases = true;
        }
        if o.handled("check-in-file-order") {
            j.check_in_file_order = true;
        }
        if o.handled("check-payees") {
            j.check_payees = true;
        }
        if o.handled("permissive") {
            j.checking_style = CheckingStyle::Permissive;
        } else if o.handled("pedantic") {
            j.checking_style = CheckingStyle::Error;
        } else if o.handled("strict") {
            j.checking_style = CheckingStyle::Warning;
        }
        if o.handled("pedantic-commodity") {
            j.commodity_checking_style = CheckingStyle::Error;
        } else if o.handled("strict-commodity") && j.commodity_checking_style != CheckingStyle::Error {
            j.commodity_checking_style = CheckingStyle::Warning;
        }
        if o.handled("lot-matching") {
            j.lot_matching = match o.value("lot-matching") {
                "fifo" => LotPolicy::Fifo,
                "lifo" => LotPolicy::Lifo,
                _ => LotPolicy::None,
            };
        }
        if o.handled("value-expr") {
            j.value_expr = Some(o.str("value-expr")?.to_string());
        }

        if price_db.exists() && self.read_file(&price_db.to_string_lossy())? > 0 {
            return Err(Failure::Error(Error::new(msg::TRANSACTIONS_IN_PRICE_DB)));
        }

        for f in self.data_files.clone() {
            self.read_file_under(&f, master)?;
        }
        if populated {
            self.data_files.clear();
        }
        Ok(())
    }
}
