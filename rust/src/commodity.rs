use crate::amount::{Amount, AmountError};
use crate::annotate::Annotation;
use crate::cursor::Cursor;
use std::cell::{Cell, RefCell};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

pub const STYLE_DEFAULTS: u32 = 0x000;
pub const STYLE_SUFFIXED: u32 = 0x001;
pub const STYLE_SEPARATED: u32 = 0x002;
pub const STYLE_DECIMAL_COMMA: u32 = 0x004;
pub const STYLE_THOUSANDS: u32 = 0x008;
pub const NOMARKET: u32 = 0x010;
pub const BUILTIN: u32 = 0x020;
pub const WALKED: u32 = 0x040;
pub const KNOWN: u32 = 0x080;
pub const PRIMARY: u32 = 0x100;
pub const SAW_ANNOTATED: u32 = 0x200;
pub const SAW_ANN_PRICE_FLOAT: u32 = 0x400;
pub const SAW_ANN_PRICE_FIXATED: u32 = 0x800;
pub const STYLE_TIME_COLON: u32 = 0x1000;
pub const STYLE_NO_MIGRATE: u32 = 0x2000;
pub const STYLE_THOUSANDS_APOSTROPHE: u32 = 0x4000;
pub const PRECISION_FROM_PRICE: u32 = 0x8000;

thread_local! {
    static DECIMAL_COMMA_BY_DEFAULT: Cell<bool> = const { Cell::new(false) };
    static TIME_COLON_BY_DEFAULT: Cell<bool> = const { Cell::new(false) };
}

pub fn decimal_comma_by_default() -> bool {
    DECIMAL_COMMA_BY_DEFAULT.with(|c| c.get())
}

pub fn set_decimal_comma_by_default(on: bool) {
    DECIMAL_COMMA_BY_DEFAULT.with(|c| c.set(on));
}

pub fn time_colon_by_default() -> bool {
    TIME_COLON_BY_DEFAULT.with(|c| c.get())
}

pub fn set_time_colon_by_default(on: bool) {
    TIME_COLON_BY_DEFAULT.with(|c| c.set(on));
}

/// State shared by a commodity and all of its annotated (lot) variants.
pub struct Base {
    symbol: String,
    precision: Cell<u16>,
    flags: Cell<u32>,
    name: RefCell<Option<String>>,
    note: RefCell<Option<String>>,
    smaller: RefCell<Option<Amount>>,
    larger: RefCell<Option<Amount>>,
    value_expr: RefCell<Option<String>>,
    graph_index: Cell<Option<usize>>,
}

struct Node {
    id: u32,
    base: Rc<Base>,
    referent: Option<Commodity>,
    details: Option<Annotation>,
    qualified_symbol: Option<String>,
}

/// Cheap shared handle. Identity (`==`) is the pool entry: base commodities and each
/// distinct lot annotation are interned once by `pool`.
#[derive(Clone)]
pub struct Commodity(Rc<Node>);

impl Commodity {
    pub(crate) fn new_base(id: u32, symbol: &str) -> Commodity {
        let flags = if decimal_comma_by_default() { STYLE_DECIMAL_COMMA } else { STYLE_DEFAULTS };
        let base = Rc::new(Base {
            symbol: symbol.to_string(),
            precision: Cell::new(0),
            flags: Cell::new(flags),
            name: RefCell::new(None),
            note: RefCell::new(None),
            smaller: RefCell::new(None),
            larger: RefCell::new(None),
            value_expr: RefCell::new(None),
            graph_index: Cell::new(None),
        });
        let qualified_symbol = if symbol_needs_quotes(symbol) { Some(format!("\"{}\"", symbol)) } else { None };
        Commodity(Rc::new(Node { id, base, referent: None, details: None, qualified_symbol }))
    }

    pub(crate) fn new_annotated(id: u32, referent: &Commodity, details: Annotation) -> Commodity {
        Commodity(Rc::new(Node {
            id,
            base: referent.0.base.clone(),
            referent: Some(referent.clone()),
            details: Some(details),
            qualified_symbol: referent.0.qualified_symbol.clone(),
        }))
    }

    pub fn id(&self) -> u32 {
        self.0.id
    }

    pub fn base_symbol(&self) -> &str {
        &self.0.base.symbol
    }

    /// Symbol as printed: quoted when it contains characters a bare symbol cannot.
    pub fn symbol(&self) -> &str {
        self.0.qualified_symbol.as_deref().unwrap_or(&self.0.base.symbol)
    }

    pub fn is_null(&self) -> bool {
        self.0.base.symbol.is_empty()
    }

    pub fn same_base(&self, o: &Commodity) -> bool {
        Rc::ptr_eq(&self.0.base, &o.0.base)
    }

    pub fn precision(&self) -> u16 {
        self.0.base.precision.get()
    }

    pub fn set_precision(&self, p: u16) {
        self.0.base.precision.set(p)
    }

    pub fn flags(&self) -> u32 {
        self.0.base.flags.get()
    }

    pub fn has_flags(&self, f: u32) -> bool {
        self.flags() & f == f
    }

    pub fn add_flags(&self, f: u32) {
        self.0.base.flags.set(self.flags() | f)
    }

    pub fn drop_flags(&self, f: u32) {
        self.0.base.flags.set(self.flags() & !f)
    }

    pub fn has_annotation(&self) -> bool {
        self.0.details.is_some()
    }

    pub fn annotation(&self) -> Option<&Annotation> {
        self.0.details.as_ref()
    }

    pub fn referent(&self) -> Commodity {
        self.0.referent.clone().unwrap_or_else(|| self.clone())
    }

    pub fn smaller(&self) -> Option<Amount> {
        self.0.base.smaller.borrow().clone()
    }

    pub fn set_smaller(&self, a: Option<Amount>) {
        *self.0.base.smaller.borrow_mut() = a;
    }

    pub fn larger(&self) -> Option<Amount> {
        self.0.base.larger.borrow().clone()
    }

    pub fn set_larger(&self, a: Option<Amount>) {
        *self.0.base.larger.borrow_mut() = a;
    }

    pub fn name(&self) -> Option<String> {
        self.0.base.name.borrow().clone()
    }

    pub fn set_name(&self, s: Option<String>) {
        *self.0.base.name.borrow_mut() = s;
    }

    pub fn note(&self) -> Option<String> {
        self.0.base.note.borrow().clone()
    }

    pub fn set_note(&self, s: Option<String>) {
        *self.0.base.note.borrow_mut() = s;
    }

    /// Valuation expression text set by `commodity … value` or a basket `P` price.
    pub fn value_expr(&self) -> Option<String> {
        if let Some(e) = self.annotation().and_then(|a| a.value_expr.clone()) {
            return Some(e);
        }
        self.0.base.value_expr.borrow().clone()
    }

    pub fn set_value_expr(&self, e: Option<String>) {
        *self.0.base.value_expr.borrow_mut() = e;
    }

    pub(crate) fn graph_index(&self) -> Option<usize> {
        self.0.base.graph_index.get()
    }

    pub(crate) fn set_graph_index(&self, i: Option<usize>) {
        self.0.base.graph_index.set(i)
    }

    /// The symbol as written next to a quantity. With `elide_quotes`, a quoted symbol of a
    /// space-separated commodity loses its quotes unless it is all digits.
    pub fn print(&self, elide_quotes: bool) -> String {
        let sym = self.symbol();
        if elide_quotes && self.has_flags(STYLE_SEPARATED) && sym.starts_with('"') && sym.len() >= 2 {
            let sub = &sym[1..sym.len() - 1];
            if !sub.bytes().all(|c| c.is_ascii_digit()) {
                return sub.to_string();
            }
        }
        sym.to_string()
    }

    /// Symbol followed by its lot annotation, the form used in error messages.
    pub fn display_with_annotations(&self) -> String {
        let mut s = self.print(false);
        if let Some(a) = self.annotation() {
            s.push_str(&a.print(crate::pool::keep_base(), false, None, 0));
        }
        s
    }
}

impl PartialEq for Commodity {
    fn eq(&self, o: &Commodity) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}

impl Eq for Commodity {}

impl Hash for Commodity {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.0.id.hash(h)
    }
}

impl fmt::Debug for Commodity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_with_annotations())
    }
}

impl fmt::Display for Commodity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_with_annotations())
    }
}

fn invalid_char(c: u8) -> bool {
    matches!(
        c,
        b'\t' | b'\n' | b'\r' | b' ' | b'!' | b'"' | b'&' | b'('..=b'@' | b'[' | b']' | b'^' | b'{'..=0x7f
    )
}

pub fn symbol_needs_quotes(symbol: &str) -> bool {
    symbol.bytes().any(invalid_char)
}

fn is_reserved_token(s: &[u8]) -> bool {
    matches!(s, b"and" | b"div" | b"else" | b"false" | b"if" | b"or" | b"not" | b"true")
}

/// Reads a quoted or bare commodity symbol. When nothing usable is found (including the
/// reserved words of value expressions) the cursor is restored and "" is returned.
pub fn parse_symbol(cur: &mut Cursor) -> Result<String, AmountError> {
    let start = cur.pos;
    let mut sym: Vec<u8> = Vec::new();
    let c = cur.peek_next_nonws();
    if c == Some(b'"') {
        cur.get();
        let last = cur.read_into(&mut sym, |c| c != b'"');
        if last == Some(b'"') {
            cur.get();
        } else {
            return Err(AmountError::new("Quoted commodity symbol lacks closing quote"));
        }
    } else {
        while let Some(c) = cur.peek() {
            if invalid_char(c) {
                break;
            }
            cur.get();
            let mut v = c;
            if c == b'\\' {
                match cur.get() {
                    Some(e) => v = e,
                    None => return Err(AmountError::new("Backslash at end of commodity name")),
                }
            }
            sym.push(v);
        }
        if is_reserved_token(&sym) {
            sym.clear();
        }
    }
    if sym.is_empty() {
        cur.pos = start;
    }
    Ok(String::from_utf8_lossy(&sym).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_rules() {
        assert!(!symbol_needs_quotes("$"));
        assert!(!symbol_needs_quotes("EUR"));
        assert!(!symbol_needs_quotes("€"));
        assert!(symbol_needs_quotes("MY FUND 2"));
        assert!(symbol_needs_quotes("ABC1"));
        let mut c = Cursor::new(" \"MY FUND\" 3");
        assert_eq!(parse_symbol(&mut c).unwrap(), "MY FUND");
        let mut c = Cursor::new(" and");
        assert_eq!(parse_symbol(&mut c).unwrap(), "");
        assert_eq!(c.pos, 0);
        let mut c = Cursor::new("EUR 5");
        assert_eq!(parse_symbol(&mut c).unwrap(), "EUR");
        assert_eq!(c.pos, 3);
    }
}
