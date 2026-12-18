use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::error::{add_error_context, Error, Result};
use crate::journal::{Journal, ObjRef};
use crate::value::Value;

use super::builtins;
use super::op::{Kind, Op};

pub enum Frame {
    Obj(ObjRef),
    Symbols(HashMap<String, Rc<Op>>),
    Value(Value),
}

thread_local! {
    static GLOBALS: RefCell<HashMap<String, Rc<Op>>> = RefCell::new(HashMap::new());
}

pub fn define_global(name: &str, def: Rc<Op>) {
    GLOBALS.with(|g| g.borrow_mut().insert(name.to_string(), def));
}

pub fn reset_globals() {
    GLOBALS.with(|g| g.borrow_mut().clear());
}

/// Evaluation scope chain: innermost frame last, then user definitions, then the
/// session-level built-ins.
pub struct Env<'a> {
    pub journal: Option<&'a Journal>,
    /// The running report, when evaluating inside a report command.
    pub report: Option<&'a crate::report::Report<'a>>,
    pub frames: Vec<Frame>,
    /// Set while evaluating the left side of `.`: `account` then yields the object.
    pub want_scope: bool,
    depth: usize,
}

impl<'a> Env<'a> {
    pub fn new(journal: &'a Journal) -> Env<'a> {
        Env { journal: Some(journal), report: None, frames: Vec::new(), want_scope: false, depth: 0 }
    }

    pub fn empty() -> Env<'static> {
        Env { journal: None, report: None, frames: Vec::new(), want_scope: false, depth: 0 }
    }

    pub fn push_obj(&mut self, obj: ObjRef) {
        self.frames.push(Frame::Obj(obj));
    }

    pub fn push_value(&mut self, v: Value) {
        self.frames.push(Frame::Value(v));
    }

    pub fn journal(&self) -> Result<&'a Journal> {
        self.journal.ok_or_else(|| Error::new("No journal in scope"))
    }

    /// The innermost bound object of the given sort.
    pub fn find_obj(&self, want: fn(&ObjRef) -> bool) -> Option<ObjRef> {
        self.frames.iter().rev().find_map(|f| match f {
            Frame::Obj(o) if want(o) => Some(*o),
            _ => None,
        })
    }

    pub fn lookup(&self, name: &str) -> Option<Rc<Op>> {
        for f in self.frames.iter().rev() {
            match f {
                Frame::Symbols(m) => {
                    if let Some(d) = m.get(name) {
                        return Some(d.clone());
                    }
                }
                Frame::Obj(ObjRef::Report) => {
                    if let Some(d) = GLOBALS.with(|g| g.borrow().get(name).cloned()) {
                        return Some(d);
                    }
                    if let Some(d) = builtins::lookup_global(name) {
                        return Some(d);
                    }
                    if let Some(d) = crate::report::functions::lookup(name) {
                        return Some(d);
                    }
                }
                Frame::Obj(o) => {
                    if let Some(d) = builtins::lookup_obj(self, *o, name) {
                        return Some(d);
                    }
                }
                Frame::Value(v) => {
                    if name == "value" {
                        return Some(Op::value(v.clone()));
                    }
                }
            }
        }
        if let Some(d) = GLOBALS.with(|g| g.borrow().get(name).cloned()) {
            return Some(d);
        }
        builtins::lookup_global(name)
    }

    fn define(&mut self, name: &str, def: Rc<Op>) {
        for f in self.frames.iter_mut().rev() {
            if let Frame::Symbols(m) = f {
                m.insert(name.to_string(), def);
                return;
            }
        }
        define_global(name, def);
    }
}

fn lookup_ident(op: &Rc<Op>, env: &Env) -> Result<Rc<Op>> {
    match env.lookup(&op.ident) {
        Some(d) if d.kind == Kind::Plug => Ok(Op::value(Value::Null)),
        Some(d) => Ok(d),
        None => Err(Error::calc(format!("Unknown identifier '{}'", op.ident))),
    }
}

fn side<'o>(s: &'o Option<Rc<Op>>) -> Result<&'o Rc<Op>> {
    s.as_ref().ok_or_else(|| Error::new("Syntax error"))
}

pub fn calc(op: &Rc<Op>, env: &mut Env, locus: &mut Option<Rc<Op>>) -> Result<Value> {
    env.depth += 1;
    let r = calc_inner(op, env, locus);
    env.depth -= 1;
    if r.is_err() && locus.is_none() {
        *locus = Some(op.clone());
    }
    r
}

fn calc_inner(op: &Rc<Op>, env: &mut Env, locus: &mut Option<Rc<Op>>) -> Result<Value> {
    if env.depth > 1024 {
        return Err(Error::new("Expression evaluation depth limit exceeded"));
    }
    let l = |env: &mut Env, locus: &mut Option<Rc<Op>>| calc(side(&op.left)?, env, locus);
    let r = |env: &mut Env, locus: &mut Option<Rc<Op>>| calc(side(&op.right)?, env, locus);
    Ok(match op.kind {
        Kind::Plug => Value::Null,
        Kind::Value => op.value.clone(),
        Kind::Ident => {
            let def = lookup_ident(op, env)?;
            calc(&def, env, locus)?
        }
        Kind::Function => builtins::call(env, op.func.as_ref().unwrap(), &mut CallArgs::empty(), locus)?,
        Kind::Scope => {
            env.frames.push(Frame::Symbols(HashMap::new()));
            let v = calc(side(&op.left)?, env, locus);
            env.frames.pop();
            v?
        }
        Kind::Define => {
            let left = side(&op.left)?;
            match left.kind {
                Kind::Ident => {
                    let rhs = r(env, locus)?;
                    env.define(&left.ident, Op::value(rhs));
                }
                Kind::Call if left.left.as_ref().is_some_and(|f| f.is_ident()) => {
                    let name = left.left.as_ref().unwrap().ident.clone();
                    let lambda = Op::node(Kind::Lambda, left.right.clone(), op.right.clone());
                    env.define(&name, lambda);
                }
                _ => return Err(Error::new("Invalid function definition")),
            }
            Value::Null
        }
        Kind::Lookup => {
            let saved = env.want_scope;
            env.want_scope = true;
            let obj = l(env, locus);
            env.want_scope = saved;
            let obj = obj?;
            match obj {
                Value::Scope(Some(o)) => {
                    env.frames.push(Frame::Obj(o));
                    let v = calc(side(&op.right)?, env, locus);
                    env.frames.pop();
                    v?
                }
                _ => return Err(Error::new("Left operand does not evaluate to an object")),
            }
        }
        Kind::Call => calc_call(op, env, locus)?,
        Kind::Lambda => Value::Expr(op.clone()),
        Kind::Match => {
            let mask = r(env, locus)?;
            let text = l(env, locus)?.to_string();
            match mask {
                Value::Mask(m) => Value::Bool(m.is_match(&text)),
                other => return Err(Error::new(format!("Cannot convert {} to a regexp", other.label()))),
            }
        }
        Kind::Ematch => {
            let mask = r(env, locus)?;
            let text = l(env, locus)?.to_string();
            let Value::Mask(m) = mask else { return Err(Error::new("Cannot convert to a regexp")) };
            match m.match_groups(&text) {
                None => Value::Bool(false),
                Some(groups) if m.group_count() == 0 => Value::String(groups[0].clone().unwrap_or_default()),
                Some(groups) => Value::Sequence(groups.into_iter().map(|g| Value::String(g.unwrap_or_default())).collect()),
            }
        }
        Kind::Eq => {
            let a = l(env, locus)?;
            let b = r(env, locus)?;
            Value::Bool(a.is_equal_to(&b)?)
        }
        Kind::Lt => {
            let a = l(env, locus)?;
            let b = r(env, locus)?;
            Value::Bool(a.is_less_than(&b)?)
        }
        Kind::Lte => {
            let a = l(env, locus)?;
            let b = r(env, locus)?;
            Value::Bool(!a.is_greater_than(&b)?)
        }
        Kind::Gt => {
            let a = l(env, locus)?;
            let b = r(env, locus)?;
            Value::Bool(a.is_greater_than(&b)?)
        }
        Kind::Gte => {
            let a = l(env, locus)?;
            let b = r(env, locus)?;
            Value::Bool(!a.is_less_than(&b)?)
        }
        Kind::Add => {
            let a = l(env, locus)?;
            a.add(&r(env, locus)?)?
        }
        Kind::Sub => {
            let a = l(env, locus)?;
            a.sub(&r(env, locus)?)?
        }
        Kind::Mul => {
            let a = l(env, locus)?;
            a.mul(&r(env, locus)?)?
        }
        Kind::Div => {
            let a = l(env, locus)?;
            a.div(&r(env, locus)?)?
        }
        Kind::Neg => l(env, locus)?.negated()?,
        Kind::Not => l(env, locus)?.not()?,
        Kind::And => {
            if l(env, locus)?.to_boolean()? {
                r(env, locus)?
            } else {
                Value::Bool(false)
            }
        }
        Kind::Or => {
            let t = l(env, locus)?;
            if t.to_boolean()? {
                t
            } else {
                r(env, locus)?
            }
        }
        Kind::Query => {
            let colon = side(&op.right)?;
            if l(env, locus)?.to_boolean()? {
                calc(side(&colon.left)?, env, locus)?
            } else {
                calc(side(&colon.right)?, env, locus)?
            }
        }
        Kind::Colon => return Err(Error::new("We should never calculate an O_COLON operator")),
        Kind::Cons => {
            let first = l(env, locus)?;
            if op.right.is_none() {
                first
            } else {
                let mut seq = vec![first];
                let mut next = op.right.clone();
                while let Some(n) = next {
                    if n.kind == Kind::Cons {
                        seq.push(calc(side(&n.left)?, env, locus)?);
                        next = n.right.clone();
                    } else {
                        seq.push(calc(&n, env, locus)?);
                        next = None;
                    }
                }
                Value::Sequence(seq)
            }
        }
        Kind::Seq => {
            let mut result = l(env, locus)?;
            let mut next = op.right.clone();
            while let Some(n) = next {
                if n.kind == Kind::Seq {
                    result = calc(side(&n.left)?, env, locus)?;
                    next = n.right.clone();
                } else {
                    result = calc(&n, env, locus)?;
                    next = None;
                }
            }
            result
        }
    })
}

/// Flattens a call's argument list into separate (unevaluated) expressions.
pub fn split_args(op: &Option<Rc<Op>>) -> Vec<Rc<Op>> {
    let mut out = Vec::new();
    let Some(op) = op else { return out };
    if op.kind != Kind::Cons {
        out.push(op.clone());
        return out;
    }
    if let Some(l) = &op.left {
        out.push(l.clone());
    }
    let mut next = op.right.clone();
    while let Some(n) = next {
        if n.kind == Kind::Cons {
            if let Some(l) = &n.left {
                out.push(l.clone());
            }
            next = n.right.clone();
        } else {
            out.push(n);
            next = None;
        }
    }
    out
}

fn find_definition(op: &Rc<Op>, env: &mut Env, locus: &mut Option<Rc<Op>>, depth: usize) -> Result<Rc<Op>> {
    if op.kind == Kind::Function || op.kind == Kind::Lambda {
        return Ok(op.clone());
    }
    if depth > 256 {
        return Err(Error::new("Function recursion_depth too deep (> 256)"));
    }
    if op.is_ident() {
        let def = lookup_ident(op, env)?;
        return find_definition(&def, env, locus, depth + 1);
    }
    if op.is_value() {
        return match &op.value {
            Value::Expr(e) => find_definition(&e.clone(), env, locus, depth + 1),
            v => Err(Error::new(format!("Cannot call {} as a function", v.label()))),
        };
    }
    let v = calc(op, env, locus)?;
    find_definition(&Op::value(v), env, locus, depth + 1)
}

pub fn call_lambda(func: &Rc<Op>, env: &mut Env, args: &[Value], locus: &mut Option<Rc<Op>>) -> Result<Value> {
    let mut scope = HashMap::new();
    let mut idx = 0;
    let mut sym = func.left.clone();
    while let Some(s) = sym {
        let var = if s.kind == Kind::Cons { s.left.clone().unwrap() } else { s.clone() };
        if !var.is_ident() {
            return Err(Error::new("Invalid function definition"));
        }
        let v = if idx < args.len() {
            idx += 1;
            args[idx - 1].clone()
        } else {
            Value::Null
        };
        scope.insert(var.ident.clone(), Op::value(v));
        sym = if s.kind == Kind::Cons { s.right.clone() } else { None };
    }
    if idx < args.len() {
        return Err(Error::calc(format!("Too few arguments in function call (saw {}, wanted {})", args.len(), idx)));
    }
    let body = side(&func.right)?.clone();
    let body = if body.kind == Kind::Scope { side(&body.left)?.clone() } else { body };
    env.frames.push(Frame::Symbols(scope));
    let r = calc(&body, env, locus);
    env.frames.pop();
    r
}

fn calc_call(op: &Rc<Op>, env: &mut Env, locus: &mut Option<Rc<Op>>) -> Result<Value> {
    let left = side(&op.left)?;
    let name = if left.is_ident() { left.ident.clone() } else { "<value expr>".to_string() };
    let func = find_definition(left, env, locus, 0)?;
    let mut args = CallArgs::new(&op.right);
    let result = if func.kind == Kind::Function {
        builtins::call(env, func.func.as_ref().unwrap(), &mut args, locus)
    } else {
        let mut vals = Vec::new();
        let mut err = None;
        for i in 0..args.len() {
            match args.get(env, i, locus) {
                Ok(v) => vals.push(v),
                Err(e) => {
                    err = Some(e);
                    break;
                }
            }
        }
        match err {
            Some(e) => Err(e),
            None => call_lambda(&func, env, &vals, locus),
        }
    };
    if result.is_err() {
        add_error_context(&format!("While calling function '{} {}':", name, args.display()));
    }
    result
}

/// A call's arguments, evaluated lazily in the order the function asks for them (the
/// original `call_scope_t`); error contexts show which ones were already resolved.
pub struct CallArgs {
    ops: Vec<Rc<Op>>,
    vals: Vec<Option<Value>>,
    is_seq: bool,
}

impl CallArgs {
    pub fn new(right: &Option<Rc<Op>>) -> CallArgs {
        let is_seq = right.as_ref().is_some_and(|r| r.kind == Kind::Cons);
        let ops = split_args(right);
        let vals = vec![None; ops.len()];
        CallArgs { ops, vals, is_seq }
    }

    pub fn empty() -> CallArgs {
        CallArgs { ops: Vec::new(), vals: Vec::new(), is_seq: false }
    }

    /// Already-evaluated arguments, for calls made from Rust.
    pub fn from_values(values: Vec<Value>) -> CallArgs {
        let is_seq = values.len() > 1;
        CallArgs { ops: values.iter().map(|v| Op::value(v.clone())).collect(), vals: values.into_iter().map(Some).collect(), is_seq }
    }

    pub fn len(&self) -> usize {
        self.ops.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// The unevaluated expression of argument `i`.
    pub fn op(&self, i: usize) -> Option<&Rc<Op>> {
        self.ops.get(i)
    }

    /// `args[i]`: evaluates (once) and returns argument `i`.
    pub fn get(&mut self, env: &mut Env, i: usize, locus: &mut Option<Rc<Op>>) -> Result<Value> {
        if i >= self.ops.len() {
            return Err(Error::calc("Too few arguments to function"));
        }
        if let Some(v) = &self.vals[i] {
            return Ok(v.clone());
        }
        let v = calc(&self.ops[i].clone(), env, locus)?;
        self.vals[i] = Some(v.clone());
        Ok(v)
    }

    /// Argument `i`, or null when there are fewer arguments.
    pub fn opt(&mut self, env: &mut Env, i: usize, locus: &mut Option<Rc<Op>>) -> Result<Value> {
        if i >= self.ops.len() {
            return Ok(Value::Null);
        }
        self.get(env, i, locus)
    }

    /// `args.has(i)`: present and not null (evaluating it).
    pub fn has(&mut self, env: &mut Env, i: usize, locus: &mut Option<Rc<Op>>) -> Result<bool> {
        if i >= self.ops.len() {
            return Ok(false);
        }
        Ok(!self.get(env, i, locus)?.is_null())
    }

    /// The argument list as `value_t::print` shows it: resolved values, or
    /// `<#EXPR …>` for arguments not evaluated yet.
    pub fn display(&self) -> String {
        let show = |i: usize| match &self.vals[i] {
            Some(v) => v.print(-1, -1, 0),
            None => format!("<#EXPR {}>", self.ops[i].to_text()),
        };
        if self.ops.is_empty() {
            return String::new();
        }
        if !self.is_seq {
            return show(0);
        }
        let parts: Vec<String> = (0..self.ops.len()).map(show).collect();
        format!("({})", parts.join(", "))
    }
}
