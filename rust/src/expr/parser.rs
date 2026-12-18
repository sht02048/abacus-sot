use std::rc::Rc;

use crate::amount::{PARSE_NO_ASSIGN, PARSE_OP_CONTEXT, PARSE_PARTIAL, PARSE_SINGLE};
use crate::cursor::Cursor;
use crate::error::{add_error_context, line_context, Error, Result};
use crate::value::Value;

use super::op::{Kind, Op};
use super::token::{TokKind, Token};

const MAX_PARSE_DEPTH: usize = 256;

pub struct Parser {
    lookahead: Token,
    use_lookahead: bool,
    depth: usize,
}

type R = Result<Option<Rc<Op>>>;

fn not_followed(sym: &str) -> Error {
    Error::new(format!("{} operator not followed by argument", sym))
}

impl Parser {
    pub fn new() -> Parser {
        Parser { lookahead: Token::default(), use_lookahead: false, depth: 0 }
    }

    fn next_token(&mut self, cur: &mut Cursor, flags: u16, expecting: Option<TokKind>) -> Result<Token> {
        if self.use_lookahead {
            self.use_lookahead = false;
        } else {
            self.lookahead.next(cur, flags)?;
        }
        if let Some(k) = expecting {
            if self.lookahead.kind != k {
                return Err(self.lookahead.expected_kind(k));
            }
        }
        Ok(self.lookahead.clone())
    }

    fn push_token(&mut self) {
        self.use_lookahead = true;
    }

    fn value_term(&mut self, cur: &mut Cursor, flags: u16) -> R {
        let tok = self.next_token(cur, flags, None)?;
        Ok(match tok.kind {
            TokKind::Value => Some(Op::value(tok.value)),
            TokKind::Ident => Some(Op::ident(&tok.value.to_string())),
            TokKind::LParen => {
                self.depth += 1;
                if self.depth > MAX_PARSE_DEPTH {
                    return Err(Error::new("Expression nesting depth limit exceeded"));
                }
                let node = self.value_expr(cur, (flags | PARSE_PARTIAL) & !PARSE_SINGLE)?;
                self.depth -= 1;
                self.next_token(cur, flags, Some(TokKind::RParen))?;
                node
            }
            _ => {
                self.push_token();
                None
            }
        })
    }

    fn call_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        let mut node = self.value_term(cur, flags)?;
        if node.is_some() && flags & PARSE_SINGLE == 0 {
            loop {
                let tok = self.next_token(cur, flags | PARSE_OP_CONTEXT, None)?;
                if tok.kind == TokKind::LParen {
                    self.push_token();
                    let args = self.value_expr(cur, flags | PARSE_SINGLE)?;
                    node = Some(Op::node(Kind::Call, node, args));
                } else {
                    self.push_token();
                    break;
                }
            }
        }
        Ok(node)
    }

    fn dot_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        let mut node = self.call_expr(cur, flags)?;
        if node.is_some() && flags & PARSE_SINGLE == 0 {
            loop {
                let tok = self.next_token(cur, flags | PARSE_OP_CONTEXT, None)?;
                if tok.kind == TokKind::Dot {
                    let right = self.call_expr(cur, flags)?;
                    if right.is_none() {
                        return Err(not_followed(&tok.symbol));
                    }
                    node = Some(Op::node(Kind::Lookup, node, right));
                } else {
                    self.push_token();
                    break;
                }
            }
        }
        Ok(node)
    }

    fn unary_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        let tok = self.next_token(cur, flags, None)?;
        match tok.kind {
            TokKind::Exclam | TokKind::Minus => {
                let Some(term) = self.dot_expr(cur, flags)? else { return Err(not_followed(&tok.symbol)) };
                if term.kind == Kind::Value {
                    let v = if tok.kind == TokKind::Exclam { term.value.not()? } else { term.value.negated()? };
                    Ok(Some(Op::value(v)))
                } else {
                    let k = if tok.kind == TokKind::Exclam { Kind::Not } else { Kind::Neg };
                    Ok(Some(Op::node(k, Some(term), None)))
                }
            }
            _ => {
                self.push_token();
                self.dot_expr(cur, flags)
            }
        }
    }

    fn binary_loop(
        &mut self,
        cur: &mut Cursor,
        flags: u16,
        sub: fn(&mut Parser, &mut Cursor, u16) -> R,
        map: fn(TokKind) -> Option<Kind>,
    ) -> R {
        let mut node = sub(self, cur, flags)?;
        if node.is_some() && flags & PARSE_SINGLE == 0 {
            loop {
                let tok = self.next_token(cur, flags | PARSE_OP_CONTEXT, None)?;
                match map(tok.kind) {
                    Some(kind) => {
                        let right = sub(self, cur, flags)?;
                        if right.is_none() {
                            return Err(not_followed(&tok.symbol));
                        }
                        node = Some(Op::node(kind, node, right));
                    }
                    None => {
                        self.push_token();
                        break;
                    }
                }
            }
        }
        Ok(node)
    }

    fn mul_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        self.binary_loop(cur, flags, Parser::unary_expr, |k| match k {
            TokKind::Star => Some(Kind::Mul),
            TokKind::Slash | TokKind::KwDiv => Some(Kind::Div),
            _ => None,
        })
    }

    fn add_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        self.binary_loop(cur, flags, Parser::mul_expr, |k| match k {
            TokKind::Plus => Some(Kind::Add),
            TokKind::Minus => Some(Kind::Sub),
            _ => None,
        })
    }

    fn logic_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        let mut node = self.add_expr(cur, flags)?;
        if node.is_some() && flags & PARSE_SINGLE == 0 {
            loop {
                let tok = self.next_token(cur, flags | PARSE_OP_CONTEXT, None)?;
                let mut negate = false;
                let kind = match tok.kind {
                    TokKind::Equal => {
                        if flags & PARSE_NO_ASSIGN != 0 {
                            tok.rewind(cur);
                            None
                        } else {
                            Some(Kind::Eq)
                        }
                    }
                    TokKind::NEqual => {
                        negate = true;
                        Some(Kind::Eq)
                    }
                    TokKind::Match => Some(Kind::Match),
                    TokKind::NMatch => {
                        negate = true;
                        Some(Kind::Match)
                    }
                    TokKind::EMatch => Some(Kind::Ematch),
                    TokKind::Less => Some(Kind::Lt),
                    TokKind::LessEq => Some(Kind::Lte),
                    TokKind::Greater => Some(Kind::Gt),
                    TokKind::GreaterEq => Some(Kind::Gte),
                    _ => {
                        self.push_token();
                        break;
                    }
                };
                if let Some(kind) = kind {
                    let right = self.add_expr(cur, flags)?;
                    if right.is_none() {
                        return Err(not_followed(&tok.symbol));
                    }
                    node = Some(Op::node(kind, node, right));
                    if negate {
                        node = Some(Op::node(Kind::Not, node, None));
                    }
                }
            }
        }
        Ok(node)
    }

    fn and_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        self.binary_loop(cur, flags, Parser::logic_expr, |k| (k == TokKind::KwAnd).then_some(Kind::And))
    }

    fn or_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        self.binary_loop(cur, flags, Parser::and_expr, |k| (k == TokKind::KwOr).then_some(Kind::Or))
    }

    fn querycolon_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        let mut node = self.or_expr(cur, flags)?;
        if node.is_some() && flags & PARSE_SINGLE == 0 {
            let tok = self.next_token(cur, flags | PARSE_OP_CONTEXT, None)?;
            if tok.kind == TokKind::Query {
                let then = self.or_expr(cur, flags)?;
                if then.is_none() {
                    return Err(not_followed(&tok.symbol));
                }
                self.next_token(cur, flags | PARSE_OP_CONTEXT, Some(TokKind::Colon))?;
                let alt = self.or_expr(cur, flags)?;
                if alt.is_none() {
                    return Err(not_followed(&tok.symbol));
                }
                let colon = Op::node(Kind::Colon, then, alt);
                node = Some(Op::node(Kind::Query, node, Some(colon)));
            } else if tok.kind == TokKind::KwIf {
                let Some(cond) = self.or_expr(cur, flags)? else {
                    return Err(Error::new("'if' keyword not followed by argument"));
                };
                let tok = self.next_token(cur, flags | PARSE_OP_CONTEXT, None)?;
                let alt = if tok.kind == TokKind::KwElse {
                    let Some(e) = self.or_expr(cur, flags)? else {
                        return Err(Error::new("'else' keyword not followed by argument"));
                    };
                    e
                } else {
                    self.push_token();
                    Op::value(Value::Null)
                };
                let colon = Op::node(Kind::Colon, node, Some(alt));
                node = Some(Op::node(Kind::Query, Some(cond), Some(colon)));
            } else {
                self.push_token();
            }
        }
        Ok(node)
    }

    fn comma_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        let first = self.querycolon_expr(cur, flags)?;
        if first.is_none() || flags & PARSE_SINGLE != 0 {
            return Ok(first);
        }
        let mut items: Vec<Option<Rc<Op>>> = vec![first];
        let mut is_cons = false;
        loop {
            let tok = self.next_token(cur, flags | PARSE_OP_CONTEXT, None)?;
            if tok.kind == TokKind::Comma {
                is_cons = true;
                let ntok = self.next_token(cur, flags, None)?;
                self.push_token();
                if ntok.kind == TokKind::RParen {
                    break;
                }
                items.push(self.querycolon_expr(cur, flags)?);
            } else {
                self.push_token();
                break;
            }
        }
        if !is_cons {
            return Ok(items.pop().unwrap());
        }
        let mut tail: Option<Rc<Op>> = None;
        for (i, item) in items.into_iter().enumerate().rev() {
            if i == 0 {
                return Ok(Some(Op::node(Kind::Cons, item, tail)));
            }
            tail = Some(Op::node(Kind::Cons, item, tail));
        }
        unreachable!()
    }

    fn lambda_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        let mut node = self.comma_expr(cur, flags)?;
        if node.is_some() && flags & PARSE_SINGLE == 0 {
            let tok = self.next_token(cur, flags | PARSE_OP_CONTEXT, None)?;
            if tok.kind == TokKind::Arrow {
                let body = self.querycolon_expr(cur, flags)?;
                let scope = Op::node(Kind::Scope, body, None);
                node = Some(Op::node(Kind::Lambda, node, Some(scope)));
            } else {
                self.push_token();
            }
        }
        Ok(node)
    }

    fn assign_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        let mut node = self.lambda_expr(cur, flags)?;
        if node.is_some() && flags & PARSE_SINGLE == 0 {
            let tok = self.next_token(cur, flags | PARSE_OP_CONTEXT, None)?;
            if tok.kind == TokKind::Assign {
                let body = self.lambda_expr(cur, flags)?;
                let scope = Op::node(Kind::Scope, body, None);
                node = Some(Op::node(Kind::Define, node, Some(scope)));
            } else {
                self.push_token();
            }
        }
        Ok(node)
    }

    fn value_expr(&mut self, cur: &mut Cursor, flags: u16) -> R {
        let first = self.assign_expr(cur, flags)?;
        if first.is_none() || flags & PARSE_SINGLE != 0 {
            return Ok(first);
        }
        let mut items = vec![first];
        loop {
            let tok = self.next_token(cur, flags | PARSE_OP_CONTEXT, None)?;
            if tok.kind == TokKind::Semi {
                items.push(self.assign_expr(cur, flags)?);
            } else {
                self.push_token();
                break;
            }
        }
        if items.len() == 1 {
            return Ok(items.pop().unwrap());
        }
        let last = items.pop().unwrap();
        let mut tail = last;
        while items.len() > 1 {
            let item = items.pop().unwrap();
            tail = Some(Op::node(Kind::Seq, item, tail));
        }
        Ok(Some(Op::node(Kind::Seq, items.pop().unwrap(), tail)))
    }

    /// Parses from the cursor; a trailing unused token is pushed back into the input.
    pub fn parse(&mut self, cur: &mut Cursor, flags: u16, original: Option<&str>) -> R {
        let result = self.value_expr(cur, flags);
        match result {
            Ok(node) => {
                if self.use_lookahead {
                    self.use_lookahead = false;
                    self.lookahead.rewind(cur);
                }
                Ok(node)
            }
            Err(e) => {
                if let Some(orig) = original {
                    add_error_context("While parsing value expression:");
                    // The original reads the position only while the stream is good; a
                    // read that ran into the end leaves it 0, which drops the caret line.
                    let end_pos = if cur.eof() { 0 } else { cur.pos };
                    let pos = if end_pos > 0 { end_pos.saturating_sub(self.lookahead.length) } else { 0 };
                    add_error_context(&line_context(orig, pos, end_pos));
                }
                Err(e)
            }
        }
    }
}

impl Default for Parser {
    fn default() -> Parser {
        Parser::new()
    }
}
