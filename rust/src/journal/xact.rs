use std::collections::BTreeMap;

use crate::error::source_context;
use crate::expr::{CheckKind, Expr};
use crate::times::DateInterval;
use crate::value::{add_or_set, Value};

use super::item::Item;
use super::{AccountId, Journal, PostId, XactId};

/// A `;` note under an automated transaction, applied to matched or generated postings.
#[derive(Clone, Debug)]
pub struct DeferredTag {
    pub tag_data: String,
    pub overwrite_existing: bool,
    pub apply_to_post: Option<PostId>,
}

#[derive(Clone, Debug)]
pub struct AutoData {
    pub predicate: Expr,
    pub name: Option<String>,
    pub enabled: bool,
    pub check_exprs: Vec<(Expr, CheckKind)>,
    pub deferred_notes: Vec<DeferredTag>,
    pub scoped_to_account: Option<AccountId>,
    pub active_post: Option<PostId>,
    pub memoized: BTreeMap<String, bool>,
    pub try_quick_match: bool,
}

#[derive(Clone, Debug)]
pub struct PeriodData {
    pub period: DateInterval,
    pub period_string: String,
}

#[derive(Clone, Debug)]
pub enum XactKind {
    Plain { code: Option<String>, payee: String },
    Auto(Box<AutoData>),
    Period(Box<PeriodData>),
}

#[derive(Clone, Debug)]
pub struct Xact {
    pub item: Item,
    pub posts: Vec<PostId>,
    pub kind: XactKind,
}

impl Xact {
    pub fn plain() -> Xact {
        Xact { item: Item::default(), posts: Vec::new(), kind: XactKind::Plain { code: None, payee: String::new() } }
    }

    pub fn is_plain(&self) -> bool {
        matches!(self.kind, XactKind::Plain { .. })
    }

    pub fn payee(&self) -> &str {
        match &self.kind {
            XactKind::Plain { payee, .. } => payee,
            _ => "",
        }
    }

    pub fn code(&self) -> Option<&str> {
        match &self.kind {
            XactKind::Plain { code, .. } => code.as_deref(),
            _ => None,
        }
    }

    pub fn auto(&self) -> Option<&AutoData> {
        match &self.kind {
            XactKind::Auto(a) => Some(a),
            _ => None,
        }
    }

    pub fn auto_mut(&mut self) -> Option<&mut AutoData> {
        match &mut self.kind {
            XactKind::Auto(a) => Some(a),
            _ => None,
        }
    }

    pub fn period(&self) -> Option<&PeriodData> {
        match &self.kind {
            XactKind::Period(p) => Some(p),
            _ => None,
        }
    }
}

/// `"<desc> from "<file>", lines A-B:"` followed by the quoted source, or empty when the
/// item has no span yet.
pub fn item_context(item: &Item, desc: &str) -> String {
    let Some(pos) = &item.pos else { return String::new() };
    if pos.end_pos <= pos.beg_pos {
        return String::new();
    }
    if pos.pathname.is_empty() {
        return format!("{} from streamed input:", desc);
    }
    let mut out = format!("{} from \"{}\"", desc, pos.pathname);
    if pos.beg_line != pos.end_line {
        out.push_str(&format!(", lines {}-{}:\n", pos.beg_line, pos.end_line));
    } else {
        out.push_str(&format!(", line {}:\n", pos.beg_line));
    }
    out.push_str(&source_context(&pos.pathname, pos.beg_pos, pos.end_pos, "> "));
    out
}

impl Journal {
    pub fn xact(&self, id: XactId) -> &Xact {
        &self.xacts[id]
    }

    /// Sum of the positive side (cost when given), shown as "Amount to balance against".
    pub fn magnitude(&self, xid: XactId) -> crate::error::Result<Value> {
        let mut halfbal = Value::Integer(0);
        for &pid in &self.xacts[xid].posts {
            let p = &self.posts[pid];
            if let Some(a) = &p.amount {
                if a.sign() > 0 {
                    match &p.cost {
                        Some(c) => add_or_set(&mut halfbal, c)?,
                        None => add_or_set(&mut halfbal, a)?,
                    }
                }
            }
        }
        Ok(halfbal)
    }
}
