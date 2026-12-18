//! Report command arguments: the query after the verb becomes `--limit` (and `--only`,
//! `--display`, `--bold-if`, `--period` for its sections), as `report_t::parse_query_args`.
//! Account aliases in the arguments are expanded first.

use std::rc::Rc;

use crate::error::Result;
use crate::expr::op::{Kind, Op};
use crate::query::{Query, QueryKind};
use crate::session::Session;

/// For transaction commands (`print`): `p` becomes `any(p)` and `not p` becomes
/// `not any(p)`, so the filter asks about the whole transaction.
fn wrap_xact_predicate(op: &Rc<Op>) -> Rc<Op> {
    let any = |arg: Option<Rc<Op>>| Op::node(Kind::Call, Some(Op::ident("any")), arg);
    if op.kind == Kind::Not {
        Op::node(Kind::Not, Some(any(op.left.clone())), None)
    } else {
        any(Some(op.clone()))
    }
}

impl Session {
    pub fn parse_query_args(&mut self, args: &[String], whence: &str) -> Result<()> {
        if args.is_empty() {
            return Ok(());
        }
        let expanded: Vec<String>;
        let args = if !self.journal.no_aliases && !self.journal.account_aliases.is_empty() {
            let mut out = Vec::with_capacity(args.len());
            for a in args {
                match self.journal.expand_aliases(a)? {
                    Some(acct) => out.push(self.journal.fullname(acct).to_string()),
                    None => out.push(a.clone()),
                }
            }
            expanded = out;
            &expanded[..]
        } else {
            args
        };
        let mut query = Query::new(args, true);
        let limit = query.parse(false)?;
        if let Some(op) = limit {
            let pred = if self.opts.handled("related-all") {
                wrap_xact_predicate(&op).to_text()
            } else {
                query.sections.get(&QueryKind::Limit).cloned().unwrap_or_default()
            };
            self.option_on("limit", Some(whence), Some(&pred))?;
        }
        if let Some(only) = query.sections.get(&QueryKind::Only).cloned() {
            self.option_on("only", Some(whence), Some(&only))?;
        }
        if let Some(show) = query.sections.get(&QueryKind::Show).cloned() {
            self.option_on("display", Some(whence), Some(&show))?;
        }
        if let Some(bold) = query.sections.get(&QueryKind::Bold).cloned() {
            self.option_on("bold-if", Some(whence), Some(&bold))?;
        }
        if let Some(period) = query.sections.get(&QueryKind::For).cloned() {
            self.option_on("period", Some(whence), Some(&period))?;
            self.normalize_period()?;
        }
        Ok(())
    }
}
