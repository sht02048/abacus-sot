pub mod builtins;
pub mod eval;
pub mod op;
pub mod parser;
pub mod token;

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::cursor::Cursor;
use crate::error::{add_error_context, error_context, Result};
use crate::value::Value;

pub use eval::Env;
use op::{op_context, Kind, Op};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckKind {
    General,
    Assertion,
    Check,
}

#[derive(Debug)]
struct Inner {
    op: Option<Rc<Op>>,
    compiled: bool,
}

/// A parsed value expression with its source text (the original `expr_t`). Clones share
/// the compiled tree.
#[derive(Clone)]
pub struct Expr {
    inner: Rc<RefCell<Inner>>,
    pub text: String,
    /// A merged option expression (`--amount`, `--total`, ...): its errors get no
    /// "While evaluating value expression" context, as in the original.
    pub merged: bool,
}

impl fmt::Debug for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Expr({:?})", self.text)
    }
}

impl Expr {
    pub fn from_op(op: Option<Rc<Op>>, text: &str) -> Expr {
        Expr { inner: Rc::new(RefCell::new(Inner { op, compiled: false })), text: text.to_string(), merged: false }
    }

    /// Parses a whole string; parse errors get the "While parsing value expression" caret.
    pub fn parse(text: &str) -> Result<Expr> {
        Self::parse_flags(text, 0)
    }

    pub fn parse_flags(text: &str, flags: u16) -> Result<Expr> {
        let mut cur = Cursor::new(text);
        let op = parser::Parser::new().parse(&mut cur, flags, Some(text))?;
        Ok(Expr::from_op(op, text))
    }

    /// Parses from a stream position (posting amount expressions); `cur` is left after it.
    pub fn parse_cursor(cur: &mut Cursor, flags: u16) -> Result<Expr> {
        let start = cur.pos;
        let op = parser::Parser::new().parse(cur, flags, None)?;
        let end = cur.pos.min(cur.buf.len());
        let text = if end > start { String::from_utf8_lossy(&cur.buf[start..end]).into_owned() } else { "<stream>".to_string() };
        Ok(Expr::from_op(op, &text))
    }

    pub fn op(&self) -> Option<Rc<Op>> {
        self.inner.borrow().op.clone()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.borrow().op.is_none()
    }

    /// Infix form of the (possibly compiled) tree, as error messages print it.
    pub fn print(&self) -> String {
        self.inner.borrow().op.as_ref().map(|o| o.to_text()).unwrap_or_default()
    }

    pub fn compile(&self) {
        let mut inner = self.inner.borrow_mut();
        if !inner.compiled {
            if let Some(op) = inner.op.take() {
                inner.op = Some(compile(&op));
            }
            inner.compiled = true;
        }
    }

    pub fn calc(&self, env: &mut Env) -> Result<Value> {
        self.compile();
        let Some(op) = self.op() else { return Ok(Value::Null) };
        let mut locus: Option<Rc<Op>> = None;
        match eval::calc(&op, env, &mut locus) {
            Ok(v) => Ok(v),
            Err(e) => {
                if let (Some(l), false) = (&locus, self.merged) {
                    let current = error_context();
                    add_error_context("While evaluating value expression:");
                    add_error_context(&op_context(&op, Some(l)));
                    if !current.is_empty() {
                        add_error_context(&current);
                    }
                }
                Err(e)
            }
        }
    }
}

/// Folds operators whose operands are all constants, like the original's compile pass.
fn compile(op: &Rc<Op>) -> Rc<Op> {
    match op.kind {
        Kind::Plug | Kind::Value | Kind::Ident | Kind::Function => op.clone(),
        Kind::Scope | Kind::Define | Kind::Lambda => op.clone(),
        _ => {
            let Some(left) = &op.left else { return op.clone() };
            let lhs = compile(left);
            let rhs = if op.kind.is_unary() {
                None
            } else if op.kind == Kind::Lookup {
                op.right.clone()
            } else {
                op.right.as_ref().map(compile)
            };
            let same = Rc::ptr_eq(&lhs, left)
                && match (&rhs, &op.right) {
                    (None, _) => true,
                    (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                    _ => false,
                };
            if same {
                return op.clone();
            }
            let mut node = (**op).clone();
            node.left = Some(lhs.clone());
            node.right = rhs.clone();
            let node = Rc::new(node);
            if lhs.is_value() && rhs.as_ref().is_none_or(|r| r.is_value()) {
                let mut env = Env::empty();
                let mut locus = None;
                if let Ok(v) = eval::calc(&node, &mut env, &mut locus) {
                    return Op::value(v);
                }
                let _ = error_context();
            }
            node
        }
    }
}

/// Price from a commodity's valuation expression (`((expr))` lots, `-H`): the expression's
/// value, or, when it yields a function, that function called with the commodity's
/// symbol, the moment and the target symbol.
pub fn valuation_price(
    text: &str,
    comm: &crate::commodity::Commodity,
    when: crate::datetime::DateTime,
    target: Option<&crate::commodity::Commodity>,
) -> Option<crate::amount::Amount> {
    let expr = Expr::parse(text).ok()?;
    let mut env = Env::empty();
    let mut result = expr.calc(&mut env).ok()?;
    if let Value::Expr(op) = &result {
        let mut args = vec![Value::String(comm.base_symbol().to_string()), Value::DateTime(when)];
        if let Some(t) = target {
            args.push(Value::String(t.base_symbol().to_string()));
        }
        let mut locus = None;
        result = eval::call_lambda(op, &mut env, &args, &mut locus).ok()?;
    }
    let _ = error_context();
    result.to_amount().ok()
}

