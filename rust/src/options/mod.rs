//! The option registry: every option of the original's global, session and report scopes,
//! with its state (`handled`, `value`, `source`) and lookup by command-line name.
//!
//! Names in this API are the long command-line names without dashes (`"date-format"`);
//! `_` is accepted for `-`. Side effects of turning an option on live in `handlers.rs`
//! (`Session::option_on`); parsing of argv, environment and init lines in `process.rs`.

pub mod formats;
mod report;
mod handlers;
mod process;
mod table;

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::error::{Error, Result};

pub use report::report_options;
pub use handlers::{BUDGET_BUDGETED, BUDGET_NO_BUDGET, BUDGET_UNBUDGETED, BUDGET_WRAP_VALUES};
pub use process::{find_option, lookup_expr_option, process_arguments, process_environment, process_option, CLI_SCOPES, JOURNAL_SCOPES, REPL_SCOPES};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    Global,
    Session,
    Report,
}

pub struct OptDef {
    /// Internal name as in the original (`date_format_`); a trailing `_` means it takes an argument.
    pub name: &'static str,
    pub scope: Scope,
    pub wants_arg: bool,
    /// `OPTION_INT`: read from expressions as an integer.
    pub int: bool,
}

const INT_OPTIONS: [&str; 6] =
    ["prepend_width_", "date_width_", "payee_width_", "account_width_", "amount_width_", "total_width_"];

/// The original's `merged_expr_t` configuration for `--amount`, `--total` and `--display-*`:
/// a base expression plus pieces chained through `term`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergedExpr {
    pub term: String,
    pub base_expr: String,
    pub merge_operator: String,
    pub exprs: Vec<String>,
}

impl MergedExpr {
    pub fn new(term: &str, base_expr: &str) -> MergedExpr {
        MergedExpr { term: term.into(), base_expr: base_expr.into(), merge_operator: ";".into(), exprs: Vec::new() }
    }

    pub fn set_base_expr(&mut self, e: &str) {
        self.base_expr = e.to_string();
    }

    /// A bare identifier (letters and digits only) replaces the base and drops the pieces.
    fn check_for_single_identifier(&mut self, e: &str) -> bool {
        if e.bytes().all(|c| c.is_ascii_alphanumeric()) {
            self.base_expr = e.to_string();
            self.exprs.clear();
            true
        } else {
            false
        }
    }

    pub fn append(&mut self, e: &str) {
        if !self.check_for_single_identifier(e) {
            self.exprs.push(e.to_string());
        }
    }

    pub fn prepend(&mut self, e: &str) {
        if !self.check_for_single_identifier(e) {
            self.exprs.insert(0, e.to_string());
        }
    }

    pub fn remove(&mut self, e: &str) {
        self.exprs.retain(|x| x != e);
    }

    /// The expression text the original parses in `merged_expr_t::compile`.
    pub fn text(&self) -> String {
        if self.exprs.is_empty() {
            return self.base_expr.clone();
        }
        let t = &self.term;
        let mut buf = format!("__tmp_{}=({}=({})", t, t, self.base_expr);
        for e in &self.exprs {
            if self.merge_operator == ";" {
                buf.push_str(&format!(";{}=({})", t, e));
            } else {
                buf.push_str(&format!("{}({})", self.merge_operator, e));
            }
        }
        buf.push_str(&format!(";{});__tmp_{}", t, t));
        buf
    }
}

#[derive(Clone, Debug, Default)]
pub struct OptState {
    pub handled: bool,
    pub value: String,
    /// Who set it: `--opt`, `$ABACUS_OPT`, a file path, `?normalize`; `None` for defaults.
    pub source: Option<String>,
    pub expr: Option<MergedExpr>,
}

struct Registry {
    defs: Vec<OptDef>,
    by_name: HashMap<String, usize>,
}

fn registry() -> &'static Registry {
    static REG: OnceLock<Registry> = OnceLock::new();
    REG.get_or_init(|| {
        let mut defs: Vec<OptDef> = Vec::new();
        let mut by_name = HashMap::new();
        for scope in [Scope::Global, Scope::Session, Scope::Report] {
            for &(_, _, name) in table::table(scope) {
                let key = cli_name(name);
                if by_name.contains_key(&key) {
                    continue;
                }
                by_name.insert(key, defs.len());
                defs.push(OptDef { name, scope, wants_arg: name.ends_with('_'), int: INT_OPTIONS.contains(&name) });
            }
        }
        Registry { defs, by_name }
    })
}

/// `date_format_` -> `date-format`.
fn cli_name(internal: &str) -> String {
    internal.trim_end_matches('_').replace('_', "-")
}

pub fn defs() -> &'static [OptDef] {
    &registry().defs
}

/// The option id for a command-line name; panics on a name that is not an option.
pub fn id(name: &str) -> usize {
    let key = name.replace('_', "-");
    match registry().by_name.get(&key) {
        Some(&i) => i,
        None => panic!("unknown option name {:?}", name),
    }
}


/// `--date-format`, the form error messages use.
pub fn desc(id: usize) -> String {
    format!("--{}", cli_name(defs()[id].name))
}

#[derive(Clone)]
pub struct Options {
    states: Vec<OptState>,
}

impl Default for Options {
    fn default() -> Options {
        Options::new()
    }
}

impl Options {
    pub fn new() -> Options {
        let mut states = vec![OptState::default(); defs().len()];
        for (name, term, base) in [
            ("amount", "amount_expr", "amount"),
            ("total", "total_expr", "total"),
            ("display-account", "display_account", "account"),
            ("display-amount", "display_amount", "amount_expr"),
            ("display-total", "display_total", "total_expr"),
        ] {
            states[id(name)].expr = Some(MergedExpr::new(term, base));
        }
        Options { states }
    }

    pub fn state(&self, id: usize) -> &OptState {
        &self.states[id]
    }

    pub fn state_mut(&mut self, id: usize) -> &mut OptState {
        &mut self.states[id]
    }

    pub fn handled(&self, name: &str) -> bool {
        self.states[id(name)].handled
    }

    /// The raw value, empty when never given (or for flags).
    pub fn value(&self, name: &str) -> &str {
        &self.states[id(name)].value
    }

    /// `HANDLER(x).str()`: the value, or the "No argument provided" error when it is empty.
    pub fn str(&self, name: &str) -> Result<&str> {
        let i = id(name);
        if self.states[i].value.is_empty() {
            return Err(Error::new(crate::cli::msg::no_argument(&desc(i))));
        }
        Ok(&self.states[i].value)
    }

    pub fn source(&self, name: &str) -> Option<&str> {
        self.states[id(name)].source.as_deref()
    }

    /// Assigns the value without marking the option handled (`HANDLER(x).value = ...`).
    pub fn set_value(&mut self, name: &str, v: &str) {
        self.states[id(name)].value = v.to_string();
    }

    pub fn off(&mut self, name: &str) {
        let s = &mut self.states[id(name)];
        s.handled = false;
        s.value.clear();
        s.source = None;
    }

    /// The merged expression of `amount`, `total`, `display-account`, `display-amount` or `display-total`.
    pub fn expr(&self, name: &str) -> &MergedExpr {
        self.states[id(name)].expr.as_ref().expect("not a merged-expression option")
    }

    pub fn expr_mut(&mut self, name: &str) -> &mut MergedExpr {
        self.states[id(name)].expr.as_mut().expect("not a merged-expression option")
    }

    /// Copies back every option of `scope` from `saved` (the report stack's pop).
    pub fn restore_scope(&mut self, saved: &Options, scope: Scope) {
        for (i, d) in defs().iter().enumerate() {
            if d.scope == scope {
                self.states[i] = saved.states[i].clone();
            }
        }
    }
}

#[cfg(test)]
mod tests;
