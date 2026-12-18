//! Report format strings (the original `format_t`): `%[-][min][.max]` directives with
//! `(expr)`, `{amount}`, one-letter shortcuts and `%$N` references, plus `\` escapes.

pub mod truncate;

use std::rc::Rc;

use crate::amount::PARSE_SINGLE;
use crate::cursor::Cursor;
use crate::error::{add_error_context, error_context, Error, Result};
use crate::expr::op::{Kind, Op};
use crate::expr::parser::Parser;
use crate::expr::{Env, Expr};
use crate::unistring::length;
use crate::value::Value;

pub use truncate::{truncate, Elision};

const SHORTCUTS: &[(u8, &str)] = &[
    (b'd', "aux_date ? format_date(date) + \"=\" + format_date(aux_date) : format_date(date)"),
    (b'D', "date"),
    (b'S', "filename"),
    (b'B', "beg_pos"),
    (b'b', "beg_line"),
    (b'E', "end_pos"),
    (b'e', "end_line"),
    (b'X', "\"* \" if cleared"),
    (b'Y', "\"* \" if xact.cleared"),
    (b'C', "\"(\" + code + \") \" if code"),
    (b'P', "payee"),
    (b'a', "account"),
    (b'A', "account"),
    (b't', "justify(scrub(display_amount), $min, $max, $left, color)"),
    (b'T', "justify(scrub(display_total), $min, $max, $left, color)"),
    (b'N', "note"),
];

#[derive(Clone)]
enum Data {
    Text(String),
    Expr(Expr),
}

#[derive(Clone)]
struct Element {
    data: Data,
    align_left: bool,
    min_width: usize,
    max_width: usize,
}

/// A parsed format string.
#[derive(Clone, Default)]
pub struct Format {
    elements: Vec<Element>,
}

fn format_error(msg: impl Into<String>) -> Error {
    Error::new(msg)
}

impl Format {
    pub fn parse(fmt: &str) -> Result<Format> {
        Self::parse_with(fmt, None)
    }

    /// Parses `fmt`; `%$N` copies the N-th expression element of `tmpl`.
    pub fn parse_with(fmt: &str, tmpl: Option<&Format>) -> Result<Format> {
        let b = fmt.as_bytes();
        let mut elements: Vec<Element> = Vec::new();
        let mut literal: Vec<u8> = Vec::new();
        let new_elem = || Element { data: Data::Text(String::new()), align_left: false, min_width: 0, max_width: 0 };
        let mut p = 0usize;
        while p < b.len() {
            if b[p] != b'%' && b[p] != b'\\' {
                literal.push(b[p]);
                p += 1;
                continue;
            }
            if !literal.is_empty() {
                let mut e = new_elem();
                e.data = Data::Text(String::from_utf8_lossy(&std::mem::take(&mut literal)).into_owned());
                elements.push(e);
            }
            let mut cur = new_elem();
            if b[p] == b'\\' {
                p += 1;
                let text = match b.get(p) {
                    Some(b'b') => "\x08".to_string(),
                    Some(b'f') => "\x0c".to_string(),
                    Some(b'n') => "\n".to_string(),
                    Some(b'r') => "\r".to_string(),
                    Some(b't') => "\t".to_string(),
                    Some(b'v') => "\x0b".to_string(),
                    Some(b'\\') => "\\".to_string(),
                    Some(&c) => String::from_utf8_lossy(&[c]).into_owned(),
                    None => String::new(),
                };
                cur.data = Data::Text(text);
                elements.push(cur);
                if p >= b.len() {
                    break;
                }
                p += 1;
                continue;
            }

            p += 1;
            while b.get(p) == Some(&b'-') {
                cur.align_left = true;
                p += 1;
            }
            let mut num = 0usize;
            while let Some(c) = b.get(p).filter(|c| c.is_ascii_digit()) {
                num = num * 10 + (c - b'0') as usize;
                p += 1;
            }
            cur.min_width = num;
            if b.get(p) == Some(&b'.') {
                p += 1;
                num = 0;
                while let Some(c) = b.get(p).filter(|c| c.is_ascii_digit()) {
                    num = num * 10 + (c - b'0') as usize;
                    p += 1;
                }
                cur.max_width = num;
                if cur.min_width == 0 {
                    cur.min_width = cur.max_width;
                }
            }

            let c = b.get(p).copied().unwrap_or(0);
            if c.is_ascii_alphabetic() {
                let Some(&(_, tmpl_expr)) = SHORTCUTS.iter().find(|(l, _)| *l == c) else {
                    return Err(format_error(format!("Unrecognized formatting character: {}", c as char)));
                };
                let text = tmpl_expr
                    .replace("$min", &if cur.min_width > 0 { cur.min_width.to_string() } else { "-1".into() })
                    .replace("$max", &if cur.max_width > 0 { cur.max_width.to_string() } else { "-1".into() })
                    .replace("$left", if cur.align_left { "false" } else { "true" });
                cur.data = Data::Expr(Expr::parse(&text)?);
                p += 1;
            } else {
                match c {
                    b'%' => {
                        cur.data = Data::Text("%".into());
                        p += 1;
                    }
                    b'$' => {
                        let Some(tmpl) = tmpl else {
                            return Err(format_error("Prior field reference, but no template"));
                        };
                        p += 1;
                        let d = b.get(p).copied().unwrap_or(0);
                        if d == b'0' || (!d.is_ascii_digit() && !(b'A'..=b'F').contains(&d)) {
                            return Err(format_error("%$ field reference must be a digit from 1-9"));
                        }
                        let index = if d.is_ascii_digit() { (d - b'0') as usize } else { (d - b'A' + 10) as usize };
                        let mut it = tmpl.elements.iter();
                        let mut found = it.next();
                        for _ in 1..index {
                            if found.is_none() {
                                break;
                            }
                            found = it.next();
                            while found.is_some_and(|e| matches!(e.data, Data::Text(_))) {
                                found = it.next();
                            }
                        }
                        let Some(elem) = found else {
                            return Err(format_error("%$ reference to a non-existent prior field"));
                        };
                        cur = elem.clone();
                        p += 1;
                    }
                    b'(' | b'{' => {
                        let (expr, next) = parse_single_expression(fmt, p)?;
                        p = next;
                        if c == b'(' {
                            cur.data = Data::Expr(expr);
                        } else {
                            cur.data = Data::Expr(wrap_amount(&expr, &cur));
                            cur.min_width = 0;
                            cur.max_width = 0;
                        }
                    }
                    _ => {
                        let shown = fmt[p..].chars().next().unwrap_or('\0');
                        return Err(format_error(format!("Unrecognized formatting character: {}", shown)));
                    }
                }
            }
            elements.push(cur);
        }
        if !literal.is_empty() {
            let mut e = new_elem();
            e.data = Data::Text(String::from_utf8_lossy(&literal).into_owned());
            elements.push(e);
        }
        Ok(Format { elements })
    }

    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// The `format` command's element listing.
    pub fn dump(&self) -> String {
        let mut out = String::new();
        for e in &self.elements {
            let kind = match e.data {
                Data::Text(_) => " STRING",
                Data::Expr(_) => "   EXPR",
            };
            out.push_str(&format!(
                "Element: {}  flags: 0x{:x}  min: {:>2}  max: {:>2}",
                kind,
                e.align_left as u8,
                e.min_width,
                e.max_width
            ));
            match &e.data {
                Data::Text(s) => out.push_str(&format!("   str: '{}'\n", s)),
                Data::Expr(x) => out.push_str(&format!("  expr: {}\n", x.print())),
            }
        }
        out
    }

    /// Evaluates every element in `env` and joins the results.
    pub fn calc(&self, env: &mut Env) -> Result<String> {
        let mut out = String::new();
        for elem in &self.elements {
            let right = !elem.align_left;
            let text = match &elem.data {
                Data::Text(s) => {
                    if elem.min_width > 0 {
                        pad_bytes(s, elem.min_width, right)
                    } else {
                        s.clone()
                    }
                }
                Data::Expr(expr) => {
                    let value = match expr.calc(env) {
                        Ok(v) => v,
                        Err(e) => {
                            if e.calc {
                                let current = error_context();
                                add_error_context("While calculating format expression:");
                                add_error_context(&expr_context(expr));
                                if !current.is_empty() {
                                    add_error_context(&current);
                                }
                            }
                            return Err(e);
                        }
                    };
                    if elem.min_width > 0 {
                        let flags = if right { crate::amount::PRINT_RIGHT_JUSTIFY } else { 0 };
                        value.print(elem.min_width as i32, -1, flags)
                    } else {
                        value.to_string()
                    }
                }
            };
            if elem.max_width > 0 || elem.min_width > 0 {
                let len = length(&text);
                if elem.max_width > 0 && elem.max_width < len {
                    out.push_str(&truncate(&text, elem.max_width, 0));
                } else {
                    out.push_str(&text);
                    if elem.min_width > len {
                        out.push_str(&" ".repeat(elem.min_width - len));
                    }
                }
            } else {
                out.push_str(&text);
            }
        }
        Ok(out)
    }
}

/// `std::setw` on a string: pads by bytes.
fn pad_bytes(s: &str, width: usize, right: bool) -> String {
    if s.len() >= width {
        return s.to_string();
    }
    let pad = " ".repeat(width - s.len());
    if right {
        pad + s
    } else {
        s.to_string() + &pad
    }
}

/// `expr_t::context_to_str`: the expression text, two-space indented.
fn expr_context(expr: &Expr) -> String {
    match expr.op() {
        Some(op) => crate::expr::op::op_context(&op, None),
        None => "  <empty expression>".to_string(),
    }
}

/// Parses one `( … )` or `{ … }` term starting at byte `start`; returns the expression
/// and the index to continue scanning from (a consumed trailing blank is given back).
fn parse_single_expression(fmt: &str, start: usize) -> Result<(Expr, usize)> {
    let rest = &fmt[start..];
    let mut cur = Cursor::new(rest);
    let op = Parser::new().parse(&mut cur, PARSE_SINGLE, Some(rest))?;
    if cur.pos >= rest.len() {
        return Ok((Expr::from_op(op, rest), fmt.len()));
    }
    let text = &rest[..cur.pos];
    let mut next = start + cur.pos;
    if cur.pos > 0 && rest.as_bytes()[cur.pos - 1].is_ascii_whitespace() {
        next -= 1;
    }
    Ok((Expr::from_op(op, text), next))
}

/// `%{expr}` and `%{expr, color}`: `justify(scrub(expr), min, max, !left)`, colored with
/// `ansify_if` when a second item is given.
fn wrap_amount(expr: &Expr, elem: &Element) -> Expr {
    let Some(op) = expr.op() else { return expr.clone() };
    let (value_op, color_op) = if op.kind == Kind::Cons { (op.left.clone(), op.right.clone()) } else { (Some(op.clone()), None) };
    let scrub = Op::node(Kind::Call, Some(Op::ident("scrub")), value_op);
    let width = |w: usize| Op::value(Value::Integer(if w > 0 { w as i64 } else { -1 }));
    let args = Op::node(
        Kind::Cons,
        Some(scrub),
        Some(Op::node(
            Kind::Cons,
            Some(width(elem.min_width)),
            Some(Op::node(Kind::Cons, Some(width(elem.max_width)), Some(Op::value(Value::Bool(!elem.align_left))))),
        )),
    );
    let justify = Op::node(Kind::Call, Some(Op::ident("justify")), Some(args));
    let top: Rc<Op> = match color_op {
        Some(color) => Op::node(Kind::Call, Some(Op::ident("ansify_if")), Some(Op::node(Kind::Cons, Some(justify), Some(color)))),
        None => justify,
    };
    Expr::from_op(Some(top), &expr.text)
}
