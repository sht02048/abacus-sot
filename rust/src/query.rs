use std::collections::BTreeMap;
use std::rc::Rc;

use crate::error::{Error, Result};
use crate::expr::op::{Kind, Op};
use crate::expr::Expr;
use crate::mask::Mask;
use crate::value::Value;

const MAX_PARSE_DEPTH: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
enum TK {
    Unknown,
    LParen,
    RParen,
    Not,
    And,
    Or,
    Eq,
    EqEq,
    Code,
    Payee,
    Note,
    Account,
    Meta,
    Expr,
    Show,
    Only,
    Bold,
    For,
    Since,
    Until,
    Term(String),
    End,
}

impl TK {
    fn symbol(&self) -> &'static str {
        match self {
            TK::LParen => "(",
            TK::RParen => ")",
            TK::Not => "not",
            TK::And => "and",
            TK::Or => "or",
            TK::Eq => "=",
            TK::EqEq => "==",
            TK::Code => "code",
            TK::Payee => "payee",
            TK::Note => "note",
            TK::Account => "account",
            TK::Meta => "meta",
            TK::Expr => "expr",
            TK::Show => "show",
            TK::Only => "only",
            TK::Bold => "bold",
            TK::For => "for",
            TK::Since => "since",
            TK::Until => "until",
            TK::End => "<EOF>",
            TK::Term(_) => "<TERM>",
            TK::Unknown => "<UNKNOWN>",
        }
    }
}

/// Report query sections (`show`, `only`, `bold`, `for`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum QueryKind {
    Limit,
    Show,
    Only,
    Bold,
    For,
}

struct Lexer {
    args: Vec<Vec<char>>,
    arg: usize,
    i: usize,
    prev_i: usize,
    consume_whitespace: bool,
    consume_next_arg: bool,
    multiple_args: bool,
    cache: Option<TK>,
}

fn unbalanced_braces(s: &str) -> bool {
    let mut bal = 0i32;
    for c in s.chars() {
        if c == '(' {
            bal += 1;
        } else if c == ')' {
            bal -= 1;
            if bal < 0 {
                return true;
            }
        }
    }
    bal != 0
}

impl Lexer {
    fn cur(&self) -> &[char] {
        &self.args[self.arg]
    }

    fn scan_quoted(&mut self) -> Result<TK> {
        let closing = self.cur()[self.i];
        let is_regex = closing == '/';
        let mut pat = String::new();
        let mut found = false;
        self.i += 1;
        while self.i < self.cur().len() {
            let c = self.cur()[self.i];
            if c == '\\' {
                self.i += 1;
                if self.i >= self.cur().len() {
                    return Err(Error::new("Unexpected '\\' at end of pattern"));
                }
                let n = self.cur()[self.i];
                if is_regex && n != '\\' && n != closing {
                    pat.push('\\');
                }
                pat.push(n);
            } else if c == closing {
                self.i += 1;
                found = true;
                break;
            } else {
                pat.push(c);
            }
            self.i += 1;
        }
        if !found {
            return Err(Error::new(format!("Expected '{}' at end of pattern", closing)));
        }
        if pat.is_empty() {
            return Err(Error::new("Match pattern is empty"));
        }
        Ok(TK::Term(pat))
    }

    fn scan_identifier(&mut self, ctx: &TK, mut consume_next: bool) -> String {
        let mut ident = String::new();
        let mut hit = false;
        while self.i < self.cur().len() {
            let c = self.cur()[self.i];
            match c {
                ' ' | '\t' | '\n' | '\r' => {
                    if !self.multiple_args && !self.consume_whitespace && !self.consume_next_arg {
                        hit = true;
                    } else {
                        ident.push(c);
                    }
                }
                ')' => {
                    if unbalanced_braces(&ident) {
                        consume_next = true;
                    }
                    if !consume_next {
                        hit = true;
                    } else {
                        ident.push(c);
                    }
                }
                '(' | '&' | '|' | '!' | '@' | '#' | '%' | '=' => {
                    if !consume_next && *ctx != TK::Expr {
                        hit = true;
                    } else {
                        ident.push(c);
                    }
                }
                _ => ident.push(c),
            }
            if hit {
                break;
            }
            self.i += 1;
        }
        if !hit {
            self.consume_whitespace = false;
        }
        while ident.ends_with([' ', '\t', '\r', '\n']) {
            ident.pop();
        }
        ident
    }

    fn match_keyword(&mut self, ident: String, start: usize) -> TK {
        if self.multiple_args && ident.len() > 4 && ident.starts_with("expr") && matches!(ident.as_bytes()[4], b' ' | b'\t') {
            self.i = start + 4;
            self.consume_next_arg = true;
            return TK::Expr;
        }
        match ident.as_str() {
            "and" => TK::And,
            "or" => TK::Or,
            "not" => TK::Not,
            "code" => TK::Code,
            "desc" | "payee" => TK::Payee,
            "note" => TK::Note,
            "tag" | "meta" | "data" => TK::Meta,
            "show" => TK::Show,
            "only" => TK::Only,
            "bold" => TK::Bold,
            "for" => TK::For,
            "since" => TK::Since,
            "until" => TK::Until,
            "expr" => {
                self.consume_next_arg = true;
                TK::Expr
            }
            _ => TK::Term(ident),
        }
    }

    fn next_token(&mut self, ctx: &TK) -> Result<TK> {
        if let Some(t) = self.cache.take() {
            return Ok(t);
        }
        loop {
            if self.i >= self.cur().len() {
                if self.arg + 1 >= self.args.len() {
                    return Ok(TK::End);
                }
                self.arg += 1;
                self.i = 0;
                continue;
            }
            let c = self.cur()[self.i];
            if c == '\'' || c == '"' || c == '/' {
                return self.scan_quoted();
            }
            if self.multiple_args && self.consume_next_arg {
                self.consume_next_arg = false;
                let t: String = self.cur()[self.i..].iter().collect();
                self.prev_i = self.i;
                self.i = self.cur().len();
                return Ok(TK::Term(t));
            }
            let mut consume_next = false;
            match c {
                ' ' | '\t' | '\r' | '\n' => {
                    self.i += 1;
                    continue;
                }
                '(' => {
                    self.i += 1;
                    if *ctx == TK::Expr {
                        self.consume_whitespace = true;
                    }
                    return Ok(TK::LParen);
                }
                ')' => {
                    self.i += 1;
                    if *ctx == TK::Expr {
                        self.consume_whitespace = false;
                    }
                    return Ok(TK::RParen);
                }
                '&' => {
                    self.i += 1;
                    return Ok(TK::And);
                }
                '|' => {
                    self.i += 1;
                    return Ok(TK::Or);
                }
                '!' => {
                    self.i += 1;
                    return Ok(TK::Not);
                }
                '@' => {
                    self.i += 1;
                    return Ok(TK::Payee);
                }
                '#' => {
                    self.i += 1;
                    return Ok(TK::Code);
                }
                '%' => {
                    self.i += 1;
                    return Ok(TK::Meta);
                }
                '=' => {
                    if self.i == 0 {
                        self.i += 1;
                        return Ok(TK::Note);
                    }
                    self.i += 1;
                    if self.i < self.cur().len() && self.cur()[self.i] == '=' {
                        self.i += 1;
                        return Ok(TK::EqEq);
                    }
                    return Ok(TK::Eq);
                }
                '\\' => {
                    consume_next = true;
                    self.i += 1;
                }
                _ => {}
            }
            let start = self.i;
            let ident = self.scan_identifier(ctx, consume_next);
            return Ok(self.match_keyword(ident, start));
        }
    }

    fn peek_token(&mut self, ctx: &TK) -> Result<TK> {
        if self.cache.is_none() {
            self.cache = Some(self.next_token(ctx)?);
        }
        Ok(self.cache.clone().unwrap())
    }

    fn push_token(&mut self, t: TK) {
        self.cache = Some(t);
    }
}

/// Parses report-style query arguments into a predicate expression (the original
/// `query_t`). `sections` collects the printed `show`/`only`/`bold` predicates and the
/// raw `for` period text.
pub struct Query {
    lexer: Lexer,
    depth: usize,
    pub sections: BTreeMap<QueryKind, String>,
}

fn mask_value(p: &str) -> Result<Rc<Op>> {
    Ok(Op::value(Value::Mask(Mask::new(p)?)))
}

impl Query {
    pub fn new(args: &[String], multiple_args: bool) -> Query {
        let args: Vec<Vec<char>> =
            if args.is_empty() { vec![Vec::new()] } else { args.iter().map(|a| a.chars().collect()).collect() };
        Query {
            lexer: Lexer {
                args,
                arg: 0,
                i: 0,
                prev_i: 0,
                consume_whitespace: false,
                consume_next_arg: false,
                multiple_args,
                cache: None,
            },
            depth: 0,
            sections: BTreeMap::new(),
        }
    }

    pub fn parse(&mut self, subexpression: bool) -> Result<Option<Rc<Op>>> {
        self.query_expr(&TK::Account, subexpression)
    }

    pub fn tokens_remaining(&mut self) -> Result<bool> {
        Ok(self.lexer.peek_token(&TK::Unknown)? != TK::End)
    }

    fn meta_node(&mut self, pattern: &str, ctx: &TK) -> Result<Rc<Op>> {
        let mask = mask_value(pattern)?;
        let tok = self.lexer.peek_token(ctx)?;
        if tok == TK::EqEq {
            self.lexer.next_token(ctx)?;
            let TK::Term(v) = self.lexer.next_token(ctx)? else {
                return Err(Error::new("Metadata equality operator not followed by term"));
            };
            let call = Op::node(Kind::Call, Some(Op::ident("tag")), Some(mask));
            return Ok(Op::node(Kind::Eq, Some(call), Some(Op::value(Value::String(v)))));
        }
        let args = if tok == TK::Eq {
            self.lexer.next_token(ctx)?;
            let TK::Term(v) = self.lexer.next_token(ctx)? else {
                return Err(Error::new("Metadata equality operator not followed by term"));
            };
            Op::node(Kind::Cons, Some(mask), Some(mask_value(&v)?))
        } else {
            mask
        };
        Ok(Op::node(Kind::Call, Some(Op::ident("has_tag")), Some(args)))
    }

    fn try_comparison(&mut self, term: &str, ctx: &TK) -> Result<Option<Rc<Op>>> {
        let ends_cmp = term.ends_with('>') || term.ends_with('<');
        if ends_cmp && self.lexer.peek_token(ctx)? == TK::Eq {
            self.lexer.next_token(ctx)?;
            if let TK::Term(rhs) = self.lexer.next_token(ctx)? {
                return Ok(Expr::parse(&format!("{}={}", term, rhs)).ok().and_then(|e| e.op()));
            }
        } else if !ends_cmp && (term.contains(">[") || term.contains("<[")) {
            let r = Expr::parse(term).ok().and_then(|e| e.op());
            let _ = crate::error::error_context();
            return Ok(r);
        }
        Ok(None)
    }

    fn match_node(ctx: &TK, pattern: &str) -> Result<Rc<Op>> {
        let ident = match ctx {
            TK::Payee => "payee",
            TK::Code => "code",
            TK::Note => "note",
            _ => "account",
        };
        Ok(Op::node(Kind::Match, Some(Op::ident(ident)), Some(mask_value(pattern)?)))
    }

    fn query_term(&mut self, ctx: &TK) -> Result<Option<Rc<Op>>> {
        let tok = self.lexer.next_token(ctx)?;
        Ok(match tok {
            TK::Show | TK::Only | TK::Bold | TK::For | TK::Since | TK::Until | TK::End => {
                self.lexer.push_token(tok);
                None
            }
            TK::Code | TK::Payee | TK::Note | TK::Account | TK::Meta | TK::Expr => {
                let node = self.query_term(&tok)?;
                if node.is_none() {
                    return Err(Error::new(format!("{} operator not followed by argument", tok.symbol())));
                }
                node
            }
            TK::Term(v) => match ctx {
                TK::Expr => Expr::parse(&v)?.op(),
                TK::Meta => Some(self.meta_node(&v, ctx)?),
                _ => match self.try_comparison(&v, ctx)? {
                    Some(n) => Some(n),
                    None => Some(Self::match_node(ctx, &v)?),
                },
            },
            TK::LParen => {
                self.depth += 1;
                if self.depth > MAX_PARSE_DEPTH {
                    return Err(Error::new("Query expression nested too deeply"));
                }
                let node = if *ctx == TK::Meta {
                    let TK::Term(name) = self.lexer.next_token(ctx)? else {
                        return Err(Error::new("Expected metadata tag name inside parentheses"));
                    };
                    if self.lexer.next_token(ctx)? != TK::RParen {
                        return Err(Error::new("Missing ')'"));
                    }
                    Some(self.meta_node(&name, ctx)?)
                } else {
                    let n = self.query_expr(ctx, true)?;
                    if self.lexer.next_token(ctx)? != TK::RParen {
                        return Err(Error::new("Missing ')'"));
                    }
                    n
                };
                self.depth -= 1;
                node
            }
            other => {
                self.lexer.push_token(other);
                None
            }
        })
    }

    fn unary_expr(&mut self, ctx: &TK) -> Result<Option<Rc<Op>>> {
        let tok = self.lexer.next_token(ctx)?;
        if tok == TK::Not {
            let Some(term) = self.query_term(ctx)? else {
                return Err(Error::new(format!("{} operator not followed by argument", tok.symbol())));
            };
            return Ok(Some(Op::node(Kind::Not, Some(term), None)));
        }
        self.lexer.push_token(tok);
        self.query_term(ctx)
    }

    fn chain(&mut self, ctx: &TK, op: TK, kind: Kind, sub: fn(&mut Query, &TK) -> Result<Option<Rc<Op>>>) -> Result<Option<Rc<Op>>> {
        let Some(mut node) = sub(self, ctx)? else { return Ok(None) };
        loop {
            let tok = self.lexer.next_token(ctx)?;
            if tok == op {
                let Some(right) = sub(self, ctx)? else {
                    return Err(Error::new(format!("{} operator not followed by argument", tok.symbol())));
                };
                node = Op::node(kind, Some(node), Some(right));
            } else {
                self.lexer.push_token(tok);
                break;
            }
        }
        Ok(Some(node))
    }

    fn and_expr(&mut self, ctx: &TK) -> Result<Option<Rc<Op>>> {
        self.chain(ctx, TK::And, Kind::And, Query::unary_expr)
    }

    fn or_expr(&mut self, ctx: &TK) -> Result<Option<Rc<Op>>> {
        self.chain(ctx, TK::Or, Kind::Or, Query::and_expr)
    }

    fn or_list(&mut self, ctx: &TK) -> Result<Option<Rc<Op>>> {
        let mut node: Option<Rc<Op>> = None;
        while let Some(next) = self.or_expr(ctx)? {
            node = Some(match node {
                None => next,
                Some(prev) => Op::node(Kind::Or, Some(prev), Some(next)),
            });
        }
        Ok(node)
    }

    fn query_expr(&mut self, ctx: &TK, subexpression: bool) -> Result<Option<Rc<Op>>> {
        let limiter = self.or_list(ctx)?;
        if !subexpression {
            if let Some(l) = &limiter {
                self.sections.insert(QueryKind::Limit, l.to_text());
            }
            let mut tok = self.lexer.peek_token(ctx)?;
            loop {
                match tok {
                    TK::End => break,
                    TK::Show | TK::Only | TK::Bold => {
                        self.lexer.next_token(ctx)?;
                        let kind = match tok {
                            TK::Show => QueryKind::Show,
                            TK::Only => QueryKind::Only,
                            _ => QueryKind::Bold,
                        };
                        if let Some(n) = self.or_list(ctx)? {
                            self.sections.insert(kind, n.to_text());
                        }
                    }
                    TK::For | TK::Since | TK::Until => {
                        let t = self.lexer.next_token(ctx)?;
                        let mut for_string = match t {
                            TK::Since => "since".to_string(),
                            TK::Until => "until".to_string(),
                            _ => String::new(),
                        };
                        self.lexer.consume_next_arg = true;
                        let mut tk = self.lexer.peek_token(ctx)?;
                        while tk != TK::End {
                            let TK::Term(v) = self.lexer.next_token(ctx)? else {
                                return Err(Error::new("Unexpected token in date range expression"));
                            };
                            if matches!(v.as_str(), "show" | "bold" | "for" | "since" | "until") {
                                self.lexer.cache = None;
                                self.lexer.i = self.lexer.prev_i;
                                self.lexer.consume_next_arg = false;
                                break;
                            }
                            if !for_string.is_empty() {
                                for_string.push(' ');
                            }
                            for_string.push_str(&v);
                            self.lexer.consume_next_arg = true;
                            tk = self.lexer.peek_token(ctx)?;
                        }
                        if !for_string.is_empty() {
                            self.sections.insert(QueryKind::For, for_string);
                        }
                    }
                    _ => break,
                }
                tok = self.lexer.peek_token(ctx)?;
            }
        }
        Ok(limiter)
    }
}
