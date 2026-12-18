use crate::amount::{Amount, AmountError, EXTEND_BY_DIGITS, PARSE_NO_MIGRATE};
use crate::annotate::{
    Annotation, KeepDetails, DATE_CALCULATED, PRICE_CALCULATED, PRICE_FIXATED, SEMANTIC_FLAGS, TAG_CALCULATED,
};
use crate::commodity::{
    self, Commodity, BUILTIN, KNOWN, NOMARKET, PRECISION_FROM_PRICE, SAW_ANNOTATED, SAW_ANN_PRICE_FIXATED,
    SAW_ANN_PRICE_FLOAT, STYLE_NO_MIGRATE,
};
use crate::cursor::Cursor;
use crate::datetime::{self, parse_date, parse_datetime, Date, DateTime};
use crate::history::{History, PricePoint};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// Evaluates a commodity valuation expression: (expression text, commodity, moment,
/// requested target) → price. Installed by the value-expression layer.
pub type ValueExprHook = Rc<dyn Fn(&str, &Commodity, DateTime, Option<&Commodity>) -> Option<Amount>>;

struct PoolState {
    commodities: BTreeMap<String, Commodity>,
    annotated: HashMap<String, Vec<Commodity>>,
    retired: Vec<Commodity>,
    default_commodity: Option<Commodity>,
    next_id: u32,
    history: History,
    value_expr_hook: Option<ValueExprHook>,
}

impl PoolState {
    fn bare(null: Commodity) -> PoolState {
        let mut s = PoolState {
            commodities: BTreeMap::new(),
            annotated: HashMap::new(),
            retired: Vec::new(),
            default_commodity: None,
            next_id: 1,
            history: History::default(),
            value_expr_hook: None,
        };
        null.add_flags(BUILTIN | NOMARKET);
        s.commodities.insert(String::new(), null.clone());
        s.history.add_commodity(&null);
        s
    }

    fn create(&mut self, symbol: &str) -> Commodity {
        let c = Commodity::new_base(self.next_id, symbol);
        self.next_id += 1;
        self.commodities.insert(symbol.to_string(), c.clone());
        self.history.add_commodity(&c);
        c
    }
}

fn new_null() -> Commodity {
    Commodity::new_base(0, "")
}

thread_local! {
    // Kept outside POOL so amount code may read them while the pool is borrowed.
    static NULL: RefCell<Commodity> = RefCell::new(new_null());
    static KEEP_BASE: Cell<bool> = const { Cell::new(false) };
    static POOL: RefCell<PoolState> = RefCell::new(PoolState::bare(null_commodity()));
    static READY: Cell<bool> = const { Cell::new(false) };
}

fn ensure_ready() {
    if READY.with(|r| r.replace(true)) {
        return;
    }
    for sym in ["s", "%"] {
        create(sym).add_flags(BUILTIN | NOMARKET);
    }
    Amount::parse_conversion("1.0m", "60s").expect("builtin time conversion");
    Amount::parse_conversion("1.00h", "60m").expect("builtin time conversion");
}

fn with<R>(f: impl FnOnce(&mut PoolState) -> R) -> R {
    ensure_ready();
    POOL.with(|p| f(&mut p.borrow_mut()))
}

pub(crate) fn with_history<R>(f: impl FnOnce(&mut History) -> R) -> R {
    with(|s| f(&mut s.history))
}

/// Drops every commodity and price and recreates the built-ins (`s`, `%`, `m`, `h`).
pub fn reset() {
    let null = new_null();
    NULL.with(|n| *n.borrow_mut() = null.clone());
    KEEP_BASE.with(|k| k.set(false));
    POOL.with(|p| *p.borrow_mut() = PoolState::bare(null));
    READY.with(|r| r.set(false));
    ensure_ready();
}

pub fn null_commodity() -> Commodity {
    NULL.with(|n| n.borrow().clone())
}

pub fn find(symbol: &str) -> Option<Commodity> {
    with(|s| s.commodities.get(symbol).cloned())
}

pub fn create(symbol: &str) -> Commodity {
    with(|s| s.create(symbol))
}

pub fn find_or_create(symbol: &str) -> Commodity {
    with(|s| match s.commodities.get(symbol) {
        Some(c) => c.clone(),
        None => s.create(symbol),
    })
}

/// All symbols (aliases included) in symbol order.
pub fn commodities() -> Vec<(String, Commodity)> {
    with(|s| s.commodities.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// Makes `name` resolve to `referent`. A commodity previously known under `name` is
/// retired and its price history moves to `referent`.
pub fn alias(name: &str, referent: &Commodity) -> Commodity {
    with(|s| {
        let target = s.commodities.get(referent.base_symbol()).cloned().unwrap_or_else(|| referent.clone());
        if let Some(old) = s.commodities.get(name).cloned() {
            if old == target {
                return old;
            }
            s.history.alias_commodity(&old, &target);
            s.retired.push(old);
        }
        s.commodities.insert(name.to_string(), target.clone());
        target
    })
}

pub fn default_commodity() -> Option<Commodity> {
    with(|s| s.default_commodity.clone())
}

pub fn set_default_commodity(c: Option<Commodity>) {
    with(|s| s.default_commodity = c)
}

/// `--base`: show lot prices in their reduced unit.
pub fn keep_base() -> bool {
    KEEP_BASE.with(|k| k.get())
}

pub fn set_keep_base(on: bool) {
    KEEP_BASE.with(|k| k.set(on))
}

pub fn set_value_expr_hook(hook: Option<ValueExprHook>) {
    with(|s| s.value_expr_hook = hook)
}

pub(crate) fn value_expr_hook() -> Option<ValueExprHook> {
    with(|s| s.value_expr_hook.clone())
}

pub fn find_annotated(symbol: &str, details: &Annotation) -> Option<Commodity> {
    let list = with(|s| s.annotated.get(symbol).cloned()).unwrap_or_default();
    list.into_iter().find(|c| c.annotation() == Some(details))
}

/// A user-written lot price matches a computed one (or vice versa) when both round to the
/// same value at the smaller of their precisions, all other details agree, and exactly one
/// lot qualifies.
pub fn find_annotation_fuzzy(symbol: &str, details: &Annotation) -> Option<Commodity> {
    let price = details.price.as_ref().filter(|p| p.has_commodity())?;
    let lookup_is_calc = details.has_flags(PRICE_CALCULATED);
    let list = with(|s| s.annotated.get(symbol).cloned()).unwrap_or_default();
    let mut found: Option<Commodity> = None;
    for c in list {
        let existing = c.annotation().expect("annotated entry");
        let Some(eprice) = existing.price.as_ref().filter(|p| p.has_commodity()) else { continue };
        if eprice.commodity() != price.commodity()
            || existing.date != details.date
            || existing.tag != details.tag
            || existing.value_expr != details.value_expr
            || existing.flags() & SEMANTIC_FLAGS != details.flags() & SEMANTIC_FLAGS
            || existing.has_flags(PRICE_CALCULATED) == lookup_is_calc
        {
            continue;
        }
        let min_prec = price.precision().min(eprice.precision()) as i32;
        if price.roundto(min_prec) == eprice.roundto(min_prec) {
            if found.is_some() {
                return None;
            }
            found = Some(c);
        }
    }
    found
}

pub fn create_annotated(comm: &Commodity, details: &Annotation) -> Commodity {
    let referent = comm.referent();
    referent.add_flags(SAW_ANNOTATED);
    if details.price.is_some() {
        if details.has_flags(PRICE_FIXATED) {
            referent.add_flags(SAW_ANN_PRICE_FIXATED);
        } else {
            referent.add_flags(SAW_ANN_PRICE_FLOAT);
        }
    }
    with(|s| {
        let c = Commodity::new_annotated(s.next_id, &referent, details.clone());
        s.next_id += 1;
        s.annotated.entry(referent.base_symbol().to_string()).or_default().push(c.clone());
        c
    })
}

/// The interned commodity for `comm` with `details`; an empty annotation gives `comm`.
pub fn find_or_create_annotated(comm: &Commodity, details: &Annotation) -> Commodity {
    if details.is_empty() {
        return comm.clone();
    }
    let sym = comm.base_symbol();
    if let Some(c) = find_annotated(sym, details) {
        return c;
    }
    if let Some(c) = find_annotation_fuzzy(sym, details) {
        return c;
    }
    create_annotated(comm, details)
}

/// Result of exchanging `amount` for `cost` (a posting's `@`/`@@`).
#[derive(Clone, Debug)]
pub struct CostBreakdown {
    /// The amount re-annotated with the computed lot (per-unit price, date, tag).
    pub amount: Amount,
    pub final_cost: Amount,
    pub basis_cost: Amount,
}

pub fn exchange_price(comm: &Commodity, per_unit_cost: &Amount, moment: DateTime) {
    comm.referent().add_price(moment, per_unit_cost, true);
}

pub fn exchange(
    amount: &Amount,
    cost: &Amount,
    is_per_unit: bool,
    add_price: bool,
    moment: Option<DateTime>,
    tag: Option<String>,
    lot_date: Option<Date>,
) -> Result<CostBreakdown, AmountError> {
    let comm = amount.commodity_or_null();
    let current = comm.annotation();
    let mut per_unit = if is_per_unit || amount.is_zero() { cost.abs() } else { cost.divided_by(amount)?.abs() };
    if !cost.has_commodity() {
        per_unit.clear_commodity();
    }
    if cost.has_annotation() {
        per_unit = per_unit.strip_annotations(&KeepDetails::default());
    }
    if let Some(pc) = per_unit.commodity().cloned() {
        if per_unit.keep_precision() {
            let round_prec = if !is_per_unit && !amount.is_zero() {
                amount.precision() as i32 + pc.precision() as i32 + EXTEND_BY_DIGITS as i32
            } else {
                per_unit.display_precision() as i32
            };
            per_unit.in_place_roundto(round_prec);
        }
    }

    let cost_lot_in_amount_currency = cost
        .annotation()
        .and_then(|a| a.price.as_ref())
        .and_then(|p| p.commodity())
        .is_some_and(|pc| pc.referent() == comm.referent());
    let fixated = current.is_some_and(|a| a.price.is_some() && a.has_flags(PRICE_FIXATED));
    if add_price
        && !per_unit.is_realzero()
        && !fixated
        && !cost_lot_in_amount_currency
        && comm.referent() != per_unit.commodity_or_null().referent()
    {
        exchange_price(&comm, &per_unit, moment.unwrap_or_else(datetime::current_time));
    }

    let final_cost = if !is_per_unit { cost.clone() } else { cost.times(&amount.abs()) };
    let basis_cost = match current.and_then(|a| a.price.as_ref()) {
        Some(p) => p.times(amount).unrounded(),
        None => final_cost.clone(),
    };

    let annotation = Annotation::new(Some(per_unit), lot_date.or(moment.map(|m| m.date())), tag.clone());
    annotation.add_flags(PRICE_CALCULATED);
    if current.is_some_and(|a| a.has_flags(PRICE_FIXATED)) {
        annotation.add_flags(PRICE_FIXATED);
    }
    if lot_date.is_none() && moment.is_some() {
        annotation.add_flags(DATE_CALCULATED);
    }
    if tag.is_some() {
        annotation.add_flags(TAG_CALCULATED);
    }
    Ok(CostBreakdown { amount: amount.annotated(&annotation), final_cost, basis_cost })
}

fn split_element(s: &str) -> Option<(&str, &str)> {
    let i = s.find([' ', '\t'])?;
    Some((&s[..i], s[i + 1..].trim_start_matches([' ', '\t'])))
}

/// Parses the body of a `P` line: `DATE [TIME] SYMBOL PRICE` (or `SYMBOL PRICE` with
/// `no_date`). `Ok(None)` means the line had too few fields.
pub fn parse_price_directive(
    line: &str,
    do_not_add_price: bool,
    no_date: bool,
) -> Result<Option<(Commodity, PricePoint)>, AmountError> {
    let Some((date_field, rest)) = split_element(line) else { return Ok(None) };
    let starts_digit = |s: &str| s.as_bytes().first().is_some_and(|c| c.is_ascii_digit());
    let mut symbol = String::new();
    let (when, mut symbol_and_price) = if !no_date && starts_digit(rest) {
        let Some((time_field, sp)) = split_element(rest) else { return Ok(None) };
        let when = parse_datetime(&format!("{} {}", date_field, time_field)).map_err(AmountError::from_string)?;
        (when, sp)
    } else if !no_date && starts_digit(date_field) {
        (DateTime::from_date(parse_date(date_field).map_err(AmountError::from_string)?), rest)
    } else {
        symbol = date_field.to_string();
        (datetime::current_time(), rest)
    };

    if symbol.is_empty() {
        if let Some(stripped) = symbol_and_price.strip_prefix('"') {
            let Some(q) = stripped.find('"') else {
                return Err(AmountError::new("Quoted commodity symbol lacks closing quote"));
            };
            symbol = stripped[..q].to_string();
            symbol_and_price = stripped.get(q + 2..).unwrap_or("");
        } else {
            match split_element(symbol_and_price) {
                Some((sym, rest)) => {
                    symbol = sym.to_string();
                    symbol_and_price = rest;
                }
                None => {
                    symbol = symbol_and_price.to_string();
                    symbol_and_price = "";
                }
            }
        }
        if symbol.is_empty() {
            return Err(AmountError::new("Failed to parse commodity"));
        }
    }

    let price = Amount::parse(&mut Cursor::new(symbol_and_price), PARSE_NO_MIGRATE)?
        .ok_or_else(|| AmountError::new("No quantity specified for amount"))?;
    if let Some(pc) = price.commodity() {
        if pc.precision() == 0 && !pc.has_flags(KNOWN) && !pc.has_flags(STYLE_NO_MIGRATE) {
            pc.set_precision(price.precision());
            pc.add_flags(PRECISION_FROM_PRICE);
        }
    }

    let comm = find_or_create(&symbol);
    if price.commodity().is_some_and(|pc| pc.referent() == comm.referent()) {
        return Err(AmountError::from_string(format!(
            "A price directive may not use the same commodity for both source and price: {}",
            symbol
        )));
    }
    if !do_not_add_price {
        comm.add_price(when, &price, true);
    }
    comm.add_flags(KNOWN);
    Ok(Some((comm, PricePoint { when, price })))
}

/// `COMMODITY[=PRICE[;PRICE...]]` as given to `-X`; adds the prices at `moment` (or now).
pub fn parse_price_expression(
    s: &str,
    add_prices: bool,
    moment: Option<DateTime>,
) -> Result<Commodity, AmountError> {
    let (name, prices) = match s.split_once('=') {
        Some((n, p)) => (n, Some(p)),
        None => (s, None),
    };
    let comm = find_or_create(name.trim());
    if let (Some(prices), true) = (prices, add_prices) {
        for p in prices.split(';').filter(|p| !p.is_empty()) {
            let price = Amount::parse_str(p, crate::amount::PARSE_DEFAULT)?;
            comm.add_price(moment.unwrap_or_else(datetime::current_time), &price, true);
        }
    }
    Ok(comm)
}

impl Commodity {
    /// Adds a price edge. `reflexive` marks the price's commodity PRIMARY (the `P` case);
    /// otherwise this commodity is marked.
    pub fn add_price(&self, when: DateTime, price: &Amount, reflexive: bool) {
        if reflexive {
            price.commodity_or_null().add_flags(commodity::PRIMARY);
        } else {
            self.add_flags(commodity::PRIMARY);
        }
        let source = self.referent();
        let target = price.commodity_or_null();
        with_history(|h| h.add_price(&source, &target, when, price));
    }

    pub fn remove_price(&self, when: DateTime, target: &Commodity) {
        let source = self.referent();
        with_history(|h| h.remove_price(&source, target, when));
    }
}
