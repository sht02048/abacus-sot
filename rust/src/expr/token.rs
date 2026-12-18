use crate::amount::{Amount, PARSE_NO_ANNOT, PARSE_NO_MIGRATE, PARSE_NO_REDUCE, PARSE_OP_CONTEXT, PARSE_SOFT_FAIL};
use crate::cursor::Cursor;
use crate::error::{Error, Result};
use crate::mask::Mask;
use crate::value::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokKind {
    Error,
    Value,
    Ident,
    Mask,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Equal,
    NEqual,
    Less,
    LessEq,
    Greater,
    GreaterEq,
    Assign,
    Match,
    NMatch,
    EMatch,
    Minus,
    Plus,
    Star,
    Slash,
    Arrow,
    KwDiv,
    Exclam,
    KwAnd,
    KwOr,
    KwMod,
    KwIf,
    KwElse,
    Query,
    Colon,
    Dot,
    Comma,
    Semi,
    Eof,
    Unknown,
}

impl TokKind {
    pub fn text(self) -> &'static str {
        match self {
            TokKind::Error => "<error token>",
            TokKind::Value => "<value>",
            TokKind::Ident => "<identifier>",
            TokKind::Mask => "<regex mask>",
            TokKind::LParen => "(",
            TokKind::RParen => ")",
            TokKind::LBrace => "{",
            TokKind::RBrace => "}",
            TokKind::Equal => "==",
            TokKind::NEqual => "!=",
            TokKind::Less => "<",
            TokKind::LessEq => "<=",
            TokKind::Greater => ">",
            TokKind::GreaterEq => ">=",
            TokKind::Assign => "=",
            TokKind::Match => "=~",
            TokKind::NMatch => "!~",
            TokKind::EMatch => "==~",
            TokKind::Minus => "-",
            TokKind::Plus => "+",
            TokKind::Star => "*",
            TokKind::Slash => "/",
            TokKind::Arrow => "->",
            TokKind::KwDiv => "div",
            TokKind::Exclam => "!",
            TokKind::KwAnd => "and",
            TokKind::KwOr => "or",
            TokKind::KwMod => "mod",
            TokKind::KwIf => "if",
            TokKind::KwElse => "else",
            TokKind::Query => "?",
            TokKind::Colon => ":",
            TokKind::Dot => ".",
            TokKind::Comma => ",",
            TokKind::Semi => ";",
            TokKind::Eof => "<end of input>",
            TokKind::Unknown => "<unknown>",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: TokKind,
    pub value: Value,
    pub symbol: String,
    pub length: usize,
}

impl Default for Token {
    fn default() -> Token {
        Token { kind: TokKind::Unknown, value: Value::Null, symbol: String::new(), length: 0 }
    }
}

fn perr(msg: impl Into<String>) -> Error {
    Error::new(msg)
}

fn expected(wanted: Option<char>, c: Option<u8>) -> Error {
    match (c, wanted) {
        (None, None) => perr("Unexpected end"),
        (None, Some(w)) => perr(format!("Missing '{}'", w)),
        (Some(c), None) => perr(format!("Invalid char '{}'", c as char)),
        (Some(c), Some(w)) => perr(format!("Invalid char '{}' (wanted '{}')", c as char, w)),
    }
}

impl Token {
    pub fn display(&self) -> String {
        match self.kind {
            TokKind::Value => format!("<value '{}'>", self.value.to_string()),
            TokKind::Ident => format!("<ident '{}'>", self.value.to_string()),
            TokKind::Mask => format!("<mask '{}'>", self.value.to_string()),
            k => k.text().to_string(),
        }
    }

    pub fn rewind(&self, cur: &mut Cursor) {
        cur.pos = cur.pos.saturating_sub(self.length);
    }

    pub fn expected_kind(&mut self, wanted: TokKind) -> Error {
        let e = if wanted == TokKind::Error || wanted == TokKind::Unknown {
            perr(format!("Invalid token '{}'", self.display()))
        } else {
            perr(format!("Invalid token '{}' (wanted '{}')", self.display(), wanted.text()))
        };
        self.kind = TokKind::Error;
        e
    }

    fn set(&mut self, kind: TokKind, sym: &str, len: usize) {
        self.kind = kind;
        self.symbol = sym.to_string();
        self.length = len;
    }

    fn parse_reserved_word(&mut self, cur: &mut Cursor) -> i32 {
        let Some(c) = cur.peek() else { return -1 };
        if !matches!(c, b'a' | b'd' | b'e' | b'f' | b'i' | b'o' | b'n' | b't') {
            return -1;
        }
        let start = cur.pos;
        let mut buf = Vec::new();
        cur.read_into(&mut buf, |c| c.is_ascii_alphabetic());
        self.length = cur.pos - start;
        let word = String::from_utf8_lossy(&buf).into_owned();
        let len = self.length;
        match word.as_str() {
            "and" => self.set(TokKind::KwAnd, "&", len),
            "div" => self.set(TokKind::KwDiv, "/", len),
            "else" => self.set(TokKind::KwElse, "else", len),
            "false" => {
                self.set(TokKind::Value, "false", len);
                self.value = Value::Bool(false);
            }
            "if" => self.set(TokKind::KwIf, "if", len),
            "or" => self.set(TokKind::KwOr, "|", len),
            "not" => self.set(TokKind::Exclam, "!", len),
            "true" => {
                self.set(TokKind::Value, "true", len);
                self.value = Value::Bool(true);
            }
            _ => return 0,
        }
        1
    }

    fn parse_ident(&mut self, cur: &mut Cursor) {
        self.kind = TokKind::Ident;
        let start = cur.pos;
        let mut buf = Vec::new();
        cur.read_into(&mut buf, |c| c.is_ascii_alphabetic() || c == b'_');
        self.length = cur.pos - start;
        self.value = Value::String(String::from_utf8_lossy(&buf).into_owned());
    }

    fn amount_flags(pflags: u16) -> u16 {
        PARSE_NO_ANNOT | (pflags & (PARSE_NO_MIGRATE | PARSE_NO_REDUCE)) | PARSE_SOFT_FAIL
    }

    pub fn next(&mut self, cur: &mut Cursor, pflags: u16) -> Result<()> {
        self.value = Value::Null;
        if cur.eof() {
            self.kind = TokKind::Eof;
            return Ok(());
        }
        let Some(c) = cur.peek_next_nonws() else {
            self.kind = TokKind::Eof;
            return Ok(());
        };
        self.symbol = (c as char).to_string();
        self.length = 1;
        let two = |t: &mut Token, cur: &mut Cursor, k: TokKind, sym: &str| {
            cur.get();
            t.set(k, sym, 2);
        };
        match c {
            b'&' => {
                cur.get();
                if cur.peek() == Some(b'&') {
                    two(self, cur, TokKind::KwAnd, "&");
                } else {
                    self.kind = TokKind::KwAnd;
                }
            }
            b'|' => {
                cur.get();
                if cur.peek() == Some(b'|') {
                    two(self, cur, TokKind::KwOr, "|");
                } else {
                    self.kind = TokKind::KwOr;
                }
            }
            b'(' => {
                cur.get();
                self.kind = TokKind::LParen;
            }
            b')' => {
                cur.get();
                self.kind = TokKind::RParen;
            }
            b'[' => {
                cur.get();
                let start = cur.pos;
                let mut buf = Vec::new();
                let c = cur.read_into(&mut buf, |c| c != b']');
                if c != Some(b']') {
                    return Err(expected(Some(']'), c));
                }
                cur.get();
                self.length = cur.pos - start + 1;
                let text = String::from_utf8_lossy(&buf).into_owned();
                let interval = crate::times::DateInterval::parse(&text)?;
                let Some(begin) = interval.begin() else {
                    return Err(perr("Date specifier does not refer to a starting date"));
                };
                self.kind = TokKind::Value;
                self.value = Value::Date(begin);
            }
            b'\'' => {
                cur.get();
                let start = cur.pos;
                let mut buf = Vec::new();
                let c = cur.read_into(&mut buf, |c| c != b'\'');
                if c != Some(b'\'') {
                    return Err(expected(Some('\''), c));
                }
                cur.get();
                self.length = cur.pos - start + 1;
                self.kind = TokKind::Value;
                self.value = Value::String(String::from_utf8_lossy(&buf).into_owned());
            }
            b'"' => {
                let pos = cur.pos;
                if let Ok(Some(a)) = Amount::parse(cur, Self::amount_flags(pflags)) {
                    self.kind = TokKind::Value;
                    self.value = Value::Amount(a);
                    self.length = cur.pos - pos;
                    return Ok(());
                }
                cur.pos = pos;
                cur.get();
                let mut buf = Vec::new();
                let c = cur.read_into(&mut buf, |c| c != b'"');
                if c != Some(b'"') {
                    return Err(expected(Some('"'), c));
                }
                cur.get();
                self.length = cur.pos - pos;
                self.kind = TokKind::Value;
                self.value = Value::String(String::from_utf8_lossy(&buf).into_owned());
            }
            b'{' => {
                let pos = cur.pos;
                cur.get();
                let a = Amount::parse(cur, PARSE_NO_MIGRATE)?.unwrap_or_else(Amount::zero);
                let c = cur.get();
                if c != Some(b'}') {
                    return Err(expected(Some('}'), c));
                }
                self.length = cur.pos - pos;
                self.kind = TokKind::Value;
                self.value = Value::Amount(a);
            }
            b'!' => {
                cur.get();
                match cur.peek() {
                    Some(b'=') => two(self, cur, TokKind::NEqual, "!="),
                    Some(b'~') => two(self, cur, TokKind::NMatch, "!~"),
                    _ => self.kind = TokKind::Exclam,
                }
            }
            b'-' => {
                cur.get();
                if cur.peek() == Some(b'>') {
                    two(self, cur, TokKind::Arrow, "->");
                } else {
                    self.kind = TokKind::Minus;
                }
            }
            b'+' => {
                cur.get();
                self.kind = TokKind::Plus;
            }
            b'*' => {
                cur.get();
                self.kind = TokKind::Star;
            }
            b'?' => {
                cur.get();
                self.kind = TokKind::Query;
            }
            b':' => {
                cur.get();
                self.kind = TokKind::Colon;
            }
            b'/' => {
                cur.get();
                if pflags & PARSE_OP_CONTEXT != 0 {
                    self.kind = TokKind::Slash;
                } else {
                    let mut pat = Vec::new();
                    let mut found = false;
                    let mut last = None;
                    while let Some(ch) = cur.get() {
                        self.length += 1;
                        last = Some(ch);
                        if ch == b'\\' {
                            match cur.peek() {
                                Some(b'/') => {
                                    cur.get();
                                    self.length += 1;
                                    pat.push(b'/');
                                }
                                Some(b'\\') => {
                                    cur.get();
                                    self.length += 1;
                                    pat.push(b'\\');
                                }
                                _ => pat.push(b'\\'),
                            }
                        } else if ch == b'/' {
                            found = true;
                            break;
                        } else {
                            pat.push(ch);
                        }
                    }
                    if !found {
                        return Err(expected(Some('/'), if cur.eof() { None } else { last }));
                    }
                    self.kind = TokKind::Value;
                    self.value = Value::Mask(Mask::new(&String::from_utf8_lossy(&pat))?);
                }
            }
            b'=' => {
                cur.get();
                match cur.peek() {
                    Some(b'~') => two(self, cur, TokKind::Match, "=~"),
                    Some(b'=') => {
                        cur.get();
                        if cur.peek() == Some(b'~') {
                            cur.get();
                            self.set(TokKind::EMatch, "==~", 3);
                        } else {
                            self.set(TokKind::Equal, "==", 2);
                        }
                    }
                    _ => self.kind = TokKind::Assign,
                }
            }
            b'<' => {
                cur.get();
                if cur.peek() == Some(b'=') {
                    two(self, cur, TokKind::LessEq, "<=");
                } else {
                    self.kind = TokKind::Less;
                }
            }
            b'>' => {
                cur.get();
                if cur.peek() == Some(b'=') {
                    two(self, cur, TokKind::GreaterEq, ">=");
                } else {
                    self.kind = TokKind::Greater;
                }
            }
            b'.' => {
                cur.get();
                self.kind = TokKind::Dot;
            }
            b',' => {
                cur.get();
                self.kind = TokKind::Comma;
            }
            b';' => {
                cur.get();
                self.kind = TokKind::Semi;
            }
            _ => {
                let pos = cur.pos;
                let result = self.parse_reserved_word(cur);
                if c.is_ascii_alphabetic() && result == 1 {
                    return Ok(());
                }
                cur.pos = pos;
                match Amount::parse(cur, Self::amount_flags(pflags)) {
                    Ok(Some(a)) => {
                        self.kind = TokKind::Value;
                        self.value = Value::Amount(a);
                        self.length = cur.pos - pos;
                    }
                    Ok(None) => {
                        cur.pos = pos;
                        match cur.peek() {
                            Some(c) => {
                                if !c.is_ascii_alphabetic() && c != b'_' {
                                    self.kind = TokKind::Error;
                                    self.length = cur.pos - pos;
                                    return Err(expected(None, Some(c)));
                                }
                                self.parse_ident(cur);
                            }
                            None => return Err(perr("Unexpected EOF")),
                        }
                        if !matches!(&self.value, Value::String(s) if !s.is_empty()) {
                            self.kind = TokKind::Error;
                            self.symbol = (c as char).to_string();
                            return Err(perr("Failed to parse identifier"));
                        }
                    }
                    Err(e) => {
                        self.kind = TokKind::Error;
                        self.length = cur.pos - pos;
                        return Err(e.into());
                    }
                }
            }
        }
        Ok(())
    }

    pub fn unexpected(&mut self, wanted: Option<char>) -> Error {
        let prev = self.kind;
        self.kind = TokKind::Error;
        match wanted {
            None => match prev {
                TokKind::Eof => perr("Unexpected end of expression"),
                TokKind::Ident => perr(format!("Unexpected symbol '{}'", self.value.to_string())),
                TokKind::Value => perr(format!("Unexpected value '{}'", self.value.to_string())),
                _ => perr(format!("Unexpected expression token '{}'", self.symbol)),
            },
            Some(w) => match prev {
                TokKind::Eof => perr(format!("Unexpected end of expression (wanted '{}')", w)),
                TokKind::Ident => perr(format!("Unexpected symbol '{}' (wanted '{}')", self.value.to_string(), w)),
                TokKind::Value => perr(format!("Unexpected value '{}' (wanted '{}')", self.value.to_string(), w)),
                _ => perr(format!("Unexpected expression token '{}' (wanted '{}')", self.symbol, w)),
            },
        }
    }
}
