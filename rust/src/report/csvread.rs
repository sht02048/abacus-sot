//! `csv_reader`: CSV rows as two-posting transactions for `convert` (`csv.cc`). The
//! field reader follows the original's `istream` calls closely, stream flags included,
//! because quoting quirks (a `|` field is re-read, a missing closing quote repeats the
//! last character) come from them.

use crate::amount::{Amount, PARSE_NO_REDUCE};
use crate::cursor::Cursor;
use crate::datetime::{self, current_date};
use crate::error::{Error, Result};
use crate::journal::item::{Position, State};
use crate::journal::post::POST_COST_IN_FULL;
use crate::journal::{AccountId, Journal, Post, Xact, XactId, XactKind};
use crate::mask::Mask;
use crate::value::Value;

/// The first posting's account until `convert` picks one (the original leaves it null).
pub const NO_ACCOUNT: AccountId = usize::MAX;

/// The `std::istream` state the reader depends on.
struct Stream<'a> {
    b: &'a [u8],
    pos: usize,
    eof: bool,
    fail: bool,
}

impl<'a> Stream<'a> {
    fn new(b: &'a [u8]) -> Stream<'a> {
        Stream { b, pos: 0, eof: false, fail: false }
    }

    fn good(&self) -> bool {
        !self.eof && !self.fail
    }

    fn peek(&mut self) -> Option<u8> {
        if !self.good() {
            return None;
        }
        match self.b.get(self.pos) {
            Some(&c) => Some(c),
            None => {
                self.eof = true;
                None
            }
        }
    }

    fn get(&mut self) -> Option<u8> {
        if !self.good() {
            self.fail = true;
            return None;
        }
        match self.b.get(self.pos) {
            Some(&c) => {
                self.pos += 1;
                Some(c)
            }
            None => {
                self.eof = true;
                self.fail = true;
                None
            }
        }
    }

    fn unget(&mut self) {
        self.eof = false;
        if self.fail || self.pos == 0 {
            self.fail = true;
        } else {
            self.pos -= 1;
        }
    }

    fn getline(&mut self) -> Option<Vec<u8>> {
        if !self.good() {
            self.fail = true;
            return None;
        }
        let rest = &self.b[self.pos..];
        match rest.iter().position(|&c| c == b'\n') {
            Some(i) => {
                self.pos += i + 1;
                Some(rest[..i].to_vec())
            }
            None => {
                self.pos = self.b.len();
                self.eof = true;
                if rest.is_empty() {
                    self.fail = true;
                }
                Some(rest.to_vec())
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    DateAux,
    Date,
    Code,
    Payee,
    Credit,
    Debit,
    Cost,
    Total,
    Note,
    Unknown,
}

const MASKS: &[(&str, Field)] = &[
    ("^(aux([_ ]?date)?|posted( ?date)?)$", Field::DateAux),
    ("date", Field::Date),
    ("code", Field::Code),
    ("(payee|desc(ription)?|title)", Field::Payee),
    ("credit|amount", Field::Credit),
    ("debit", Field::Debit),
    ("cost", Field::Cost),
    ("total", Field::Total),
    ("note", Field::Note),
    ("", Field::Unknown),
];

fn trim(field: Vec<u8>) -> String {
    let s = String::from_utf8_lossy(&field).into_owned();
    s.trim_matches(|c: char| c.is_ascii_whitespace() || c == '\x0b').to_string()
}

pub struct CsvReader<'a> {
    file: Stream<'a>,
    separator: u8,
    pathname: String,
    names: Vec<String>,
    index: Vec<Field>,
    pub linenum: usize,
    pub last_line: String,
    sequence: usize,
}

impl<'a> CsvReader<'a> {
    pub fn new(data: &'a [u8], pathname: &str, separator: u8) -> Result<CsvReader<'a>> {
        let mut r = CsvReader {
            file: Stream::new(data),
            separator,
            pathname: pathname.to_string(),
            names: Vec::new(),
            index: Vec::new(),
            linenum: 0,
            last_line: String::new(),
            sequence: 0,
        };
        let masks: Vec<(Mask, Field)> = MASKS.iter().map(|(m, f)| Ok((Mask::new(m)?, *f))).collect::<Result<_>>()?;
        if let Some(line) = r.next_line() {
            let mut s = Stream::new(&line);
            while s.good() {
                let field = r.read_field(&mut s);
                if let Some((_, f)) = masks.iter().find(|(m, _)| m.is_match(&field)) {
                    r.index.push(*f);
                }
                r.names.push(field);
            }
        }
        Ok(r)
    }

    fn next_line(&mut self) -> Option<Vec<u8>> {
        while self.file.good() && self.file.peek() == Some(b'#') {
            if let Some(l) = self.file.getline() {
                self.last_line = String::from_utf8_lossy(&l).into_owned();
            }
        }
        if !self.file.good() || self.file.peek().is_none() {
            return None;
        }
        let line = self.file.getline()?;
        self.last_line = String::from_utf8_lossy(&line).into_owned();
        Some(line)
    }

    fn read_field(&self, s: &mut Stream) -> String {
        let mut field = Vec::new();
        if matches!(s.peek(), Some(b'"') | Some(b'|')) {
            let c = s.get().expect("peeked");
            // A failed get leaves the previous character in place.
            let mut x = 0u8;
            while s.good() {
                if let Some(v) = s.get() {
                    x = v;
                }
                if x == b'\\' {
                    if let Some(v) = s.get() {
                        x = v;
                    }
                } else if x == b'"' && s.peek() == Some(b'"') {
                    if let Some(v) = s.get() {
                        x = v;
                    }
                } else if x == c {
                    if x == b'|' {
                        s.unget();
                    } else if s.peek() == Some(self.separator) {
                        s.get();
                    }
                    break;
                }
                if x != 0 {
                    field.push(x);
                }
            }
        } else {
            while s.good() {
                if let Some(c) = s.get() {
                    if c == self.separator {
                        break;
                    }
                    if c != 0 {
                        field.push(c);
                    }
                }
            }
        }
        trim(field)
    }

    fn parse_amount(text: &str) -> Result<Amount> {
        let mut amt = Amount::parse(&mut Cursor::new(text), PARSE_NO_REDUCE)?.unwrap_or_else(Amount::zero);
        if !amt.has_commodity() {
            if let Some(c) = crate::pool::default_commodity() {
                amt.set_commodity(Some(c));
            }
        }
        Ok(amt)
    }

    fn position(&mut self) -> Position {
        let pos = Position {
            pathname: self.pathname.as_str().into(),
            beg_pos: self.file.pos as u64,
            beg_line: self.linenum,
            end_pos: self.file.pos as u64,
            end_line: self.linenum,
            sequence: self.sequence,
        };
        self.sequence += 1;
        pos
    }

    /// The next row as a transaction in the journal's arena (not yet added), or `None`.
    pub fn read_xact(&mut self, j: &mut Journal, master: AccountId, rich_data: bool) -> Result<Option<XactId>> {
        let Some(line) = self.next_line() else { return Ok(None) };
        if self.index.is_empty() {
            return Ok(None);
        }
        self.linenum += 1;

        let mut xact = Xact::plain();
        xact.item.state = State::Cleared;
        xact.item.pos = Some(self.position());
        let mut post = Post::new(master);
        post.item.pos = Some(self.position());
        post.item.state = State::Cleared;
        let mut post_account: Option<AccountId> = None;
        let mut code = None;
        let mut payee = String::new();

        let mut amt: Option<Amount> = None;
        let mut total = String::new();
        let mut s = Stream::new(&line);
        let mut n = 0;
        while s.good() && n < self.index.len() {
            let field = self.read_field(&mut s);
            match self.index[n] {
                Field::Date if !field.is_empty() => xact.item.date = Some(datetime::parse_date(&field).map_err(Error::new)?),
                Field::DateAux if !field.is_empty() => xact.item.date_aux = Some(datetime::parse_date(&field).map_err(Error::new)?),
                Field::Code if !field.is_empty() => code = Some(field),
                Field::Payee => {
                    payee = match j.payee_alias_mappings.iter().find(|(m, _)| m.is_match(&field)) {
                        Some((_, p)) => p.clone(),
                        None => field,
                    };
                }
                Field::Credit | Field::Debit if !field.is_empty() => {
                    let mut a = Self::parse_amount(&field)?;
                    if self.index[n] == Field::Debit && a.sign() > 0 {
                        a = a.negated();
                    }
                    if post.amount.is_some() {
                        return Err(Error::new("Only one of credit, debit, or amount may have a value per transaction"));
                    }
                    post.amount = Some(a.clone());
                    amt = Some(a);
                }
                Field::Cost if !field.is_empty() => {
                    let a = Self::parse_amount(&field)?;
                    post.cost = Some(a.clone());
                    post.given_cost = Some(a.clone());
                    post.item.flags |= POST_COST_IN_FULL;
                    amt = Some(a);
                }
                Field::Total => total = field,
                Field::Note if !field.is_empty() => xact.item.note = Some(field),
                Field::Unknown => {
                    if !self.names[n].is_empty() && !field.is_empty() {
                        xact.item.set_tag(&self.names[n], Some(Value::String(field)), true);
                    }
                }
                _ => {}
            }
            n += 1;
        }

        if xact.item.date.is_none() {
            return Err(Error::new("CSV line is missing a date field"));
        }
        if let (Some(cost), Some(a)) = (&post.cost, &post.amount) {
            if cost.commodity() == a.commodity() {
                post.cost = None;
                post.given_cost = None;
                post.item.flags &= !POST_COST_IN_FULL;
                amt = Some(a.clone());
            }
        }
        if rich_data {
            xact.item.set_tag("Imported", Some(Value::String(current_date().written())), true);
            xact.item.set_tag("CSV", Some(Value::String(String::from_utf8_lossy(&line).into_owned())), true);
        }
        if let Some((_, a)) = j.payees_for_unknown_accounts.iter().find(|(m, _)| m.is_match(&payee)) {
            post_account = Some(*a);
        }
        xact.kind = XactKind::Plain { code, payee };

        j.xacts.push(xact);
        let xid = j.xacts.len() - 1;
        post.xact = Some(xid);
        post.account = post_account.unwrap_or(NO_ACCOUNT);
        j.posts.push(post);
        let first = j.posts.len() - 1;
        j.xacts[xid].posts.push(first);

        let mut bal = Post::new(master);
        bal.xact = Some(xid);
        bal.item.pos = Some(self.position());
        bal.item.state = State::Cleared;
        bal.amount = amt.map(|a| a.negated());
        if !total.is_empty() {
            bal.assigned_amount = Some(Self::parse_amount(&total)?);
        }
        j.posts.push(bal);
        let second = j.posts.len() - 1;
        j.xacts[xid].posts.push(second);
        Ok(Some(xid))
    }
}
