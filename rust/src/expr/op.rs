use std::fmt;
use std::rc::Rc;

use crate::journal::ObjRef;
use crate::value::Value;

/// Node kinds in the original's order; everything after `Scope` is an operator and is
/// printed in parentheses (except calls and definitions).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Plug,
    Value,
    Ident,
    Function,
    Scope,
    Not,
    Neg,
    Eq,
    Lt,
    Lte,
    Gt,
    Gte,
    And,
    Or,
    Add,
    Sub,
    Mul,
    Div,
    Query,
    Colon,
    Cons,
    Seq,
    Define,
    Lookup,
    Lambda,
    Call,
    Match,
    Ematch,
}

impl Kind {
    pub fn is_operator(self) -> bool {
        self > Kind::Scope
    }

    pub fn is_unary(self) -> bool {
        matches!(self, Kind::Not | Kind::Neg)
    }
}

/// A built-in bound to an optional journal object (resolved by name at call time).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Func {
    pub name: String,
    pub ctx: Option<ObjRef>,
}

#[derive(Clone)]
pub struct Op {
    pub kind: Kind,
    pub left: Option<Rc<Op>>,
    pub right: Option<Rc<Op>>,
    pub value: Value,
    pub ident: String,
    pub func: Option<Func>,
}

impl fmt::Debug for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Op({})", self.to_text())
    }
}

/// Position tracking for `op_context` carets.
pub struct PrintCtx {
    pub find: Option<*const Op>,
    pub start: Option<usize>,
    pub end: Option<usize>,
    pub relaxed: bool,
}

impl Op {
    pub fn new(kind: Kind) -> Op {
        Op { kind, left: None, right: None, value: Value::Null, ident: String::new(), func: None }
    }

    pub fn node(kind: Kind, left: Option<Rc<Op>>, right: Option<Rc<Op>>) -> Rc<Op> {
        let mut op = Op::new(kind);
        op.left = left;
        op.right = right;
        Rc::new(op)
    }

    pub fn value(v: Value) -> Rc<Op> {
        let mut op = Op::new(Kind::Value);
        op.value = v;
        Rc::new(op)
    }

    pub fn ident(name: &str) -> Rc<Op> {
        let mut op = Op::new(Kind::Ident);
        op.ident = name.to_string();
        Rc::new(op)
    }

    pub fn function(name: &str, ctx: Option<ObjRef>) -> Rc<Op> {
        let mut op = Op::new(Kind::Function);
        op.func = Some(Func { name: name.to_string(), ctx });
        Rc::new(op)
    }

    pub fn is_value(&self) -> bool {
        self.kind == Kind::Value
    }

    pub fn is_ident(&self) -> bool {
        self.kind == Kind::Ident
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        let mut ctx = PrintCtx { find: None, start: None, end: None, relaxed: false };
        self.print(&mut out, &mut ctx);
        out
    }

    fn print_side(side: &Option<Rc<Op>>, out: &mut String, ctx: &mut PrintCtx) -> bool {
        match side {
            Some(op) => op.print(out, ctx),
            None => false,
        }
    }

    fn print_chain(&self, out: &mut String, ctx: &mut PrintCtx, sep: &str) -> bool {
        let mut found = Self::print_side(&self.left, out, ctx);
        if let Some(r) = &self.right {
            out.push_str(sep);
            if r.kind == self.kind {
                found = r.print_chain(out, ctx, sep);
            } else if r.print(out, ctx) {
                found = true;
            }
        }
        found
    }

    /// Infix rendering; returns true when `ctx.find` was printed.
    pub fn print(&self, out: &mut String, ctx: &mut PrintCtx) -> bool {
        let mut found = false;
        if ctx.find == Some(self as *const Op) {
            ctx.start = Some(out.len().saturating_sub(1));
            found = true;
        }
        let paren = self.kind.is_operator() && self.kind != Kind::Call && self.kind != Kind::Define;
        if paren {
            out.push('(');
        }
        let binary = |op: &Op, out: &mut String, ctx: &mut PrintCtx, sym: &str| -> bool {
            let mut f = Self::print_side(&op.left, out, ctx);
            out.push_str(sym);
            if Self::print_side(&op.right, out, ctx) {
                f = true;
            }
            f
        };
        let f = match self.kind {
            Kind::Value => {
                out.push_str(&self.value.dump(ctx.relaxed));
                false
            }
            Kind::Ident => {
                out.push_str(&self.ident);
                false
            }
            Kind::Function => {
                out.push_str("<FUNCTION>");
                false
            }
            Kind::Scope => Self::print_side(&self.left, out, ctx),
            Kind::Not => {
                out.push_str("! ");
                Self::print_side(&self.left, out, ctx)
            }
            Kind::Neg => {
                out.push_str("- ");
                Self::print_side(&self.left, out, ctx)
            }
            Kind::Add => binary(self, out, ctx, " + "),
            Kind::Sub => binary(self, out, ctx, " - "),
            Kind::Mul => binary(self, out, ctx, " * "),
            Kind::Div => binary(self, out, ctx, " / "),
            Kind::Eq => binary(self, out, ctx, " == "),
            Kind::Lt => binary(self, out, ctx, " < "),
            Kind::Lte => binary(self, out, ctx, " <= "),
            Kind::Gt => binary(self, out, ctx, " > "),
            Kind::Gte => binary(self, out, ctx, " >= "),
            Kind::And => binary(self, out, ctx, " & "),
            Kind::Or => binary(self, out, ctx, " | "),
            Kind::Query => binary(self, out, ctx, " ? "),
            Kind::Colon => binary(self, out, ctx, " : "),
            Kind::Cons => self.print_chain(out, ctx, ", "),
            Kind::Seq => self.print_chain(out, ctx, "; "),
            Kind::Define => binary(self, out, ctx, " = "),
            Kind::Lookup => binary(self, out, ctx, "."),
            Kind::Lambda => binary(self, out, ctx, " -> "),
            Kind::Match => binary(self, out, ctx, " =~ "),
            Kind::Ematch => binary(self, out, ctx, " ==~ "),
            Kind::Call => {
                let mut f = Self::print_side(&self.left, out, ctx);
                match &self.right {
                    Some(r) if r.kind == Kind::Cons => {
                        if r.print(out, ctx) {
                            f = true;
                        }
                    }
                    Some(r) => {
                        out.push('(');
                        if r.print(out, ctx) {
                            f = true;
                        }
                        out.push(')');
                    }
                    None => out.push_str("()"),
                }
                f
            }
            Kind::Plug => false,
        };
        if f {
            found = true;
        }
        if paren {
            out.push(')');
        }
        if ctx.find == Some(self as *const Op) {
            ctx.end = Some(out.len().saturating_sub(1));
        }
        found
    }
}

impl Op {
    fn kind_name(&self) -> String {
        match self.kind {
            Kind::Plug => "PLUG".into(),
            Kind::Value => format!("VALUE: {}", self.value.dump(true)),
            Kind::Ident => format!("IDENT: {}", self.ident),
            Kind::Function => "FUNCTION".into(),
            Kind::Scope => "SCOPE: null".into(),
            Kind::Define => "O_DEFINE".into(),
            Kind::Lookup => "O_LOOKUP".into(),
            Kind::Lambda => "O_LAMBDA".into(),
            Kind::Call => "O_CALL".into(),
            Kind::Match => "O_MATCH".into(),
            Kind::Ematch => "O_EMATCH".into(),
            Kind::Not => "O_NOT".into(),
            Kind::Neg => "O_NEG".into(),
            Kind::Add => "O_ADD".into(),
            Kind::Sub => "O_SUB".into(),
            Kind::Mul => "O_MUL".into(),
            Kind::Div => "O_DIV".into(),
            Kind::Eq => "O_EQ".into(),
            Kind::Lt => "O_LT".into(),
            Kind::Lte => "O_LTE".into(),
            Kind::Gt => "O_GT".into(),
            Kind::Gte => "O_GTE".into(),
            Kind::And => "O_AND".into(),
            Kind::Or => "O_OR".into(),
            Kind::Query => "O_QUERY".into(),
            Kind::Colon => "O_COLON".into(),
            Kind::Cons => "O_CONS".into(),
            Kind::Seq => "O_SEQ".into(),
        }
    }

    /// The `parse` command's tree dump: node address, depth indent, kind and a reference
    /// count of 1. `resolve` supplies what a compiled identifier would point to.
    pub fn dump(self: &Rc<Op>, out: &mut String, depth: usize, resolve: &dyn Fn(&str) -> Option<Rc<Op>>) {
        let addr = format!("{:#x}", Rc::as_ptr(self) as usize);
        out.push_str(&format!("{:<18}{}{} (1)\n", addr, " ".repeat(depth), self.kind_name()));
        let left = match (&self.left, self.kind) {
            (Some(l), _) => Some(l.clone()),
            (None, Kind::Ident) => resolve(&self.ident),
            _ => None,
        };
        if self.kind.is_operator() || self.kind == Kind::Scope || self.kind == Kind::Ident {
            if let Some(l) = left {
                l.dump(out, depth + 1, resolve);
                if self.kind.is_operator() && !self.kind.is_unary() {
                    if let Some(r) = &self.right {
                        r.dump(out, depth + 1, resolve);
                    }
                }
            }
        }
    }
}

/// The expression printed with carets under `locus`.
pub fn op_context(op: &Rc<Op>, locus: Option<&Rc<Op>>) -> String {
    let mut buf = String::from("  ");
    let mut ctx = PrintCtx { find: locus.map(|l| Rc::as_ptr(l)), start: None, end: None, relaxed: true };
    if op.print(&mut buf, &mut ctx) {
        buf.push('\n');
        let start = ctx.start.unwrap_or(0);
        let end = ctx.end.unwrap_or(0);
        for i in 0..=end {
            buf.push(if i > start { '^' } else { ' ' });
        }
    }
    buf
}
