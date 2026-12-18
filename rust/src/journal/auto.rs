use crate::amount::Amount;
use crate::error::{add_error_context, file_context, warning, Error, Result};
use crate::expr::{CheckKind, Env};
use crate::regex::Regex;
use crate::value::Value;

use super::item::{ParsedTag, State, ITEM_GENERATED};
use super::post::*;
use super::xact::item_context;
use super::{Journal, ObjRef, Post, PostId, XactId};

impl Journal {
    /// Finalizes, applies automated transactions and tag checks, then accepts the
    /// transaction. Returns false when it is dropped (all-null or duplicate UUID).
    pub fn add_xact(&mut self, xid: XactId) -> Result<bool> {
        if !self.finalize(xid)? {
            return Ok(false);
        }
        self.extend_xact(xid)?;
        self.check_all_metadata(ObjRef::Xact(xid))?;
        for pid in self.xacts[xid].posts.clone() {
            self.check_all_metadata(ObjRef::Post(pid))?;
        }
        let uuid = self.xacts[xid].item.get_tag("UUID").and_then(|t| t.value.clone()).map(|v| v.to_string());
        if let Some(uuid) = uuid {
            if let Some(&other) = self.checksum_map.get(&uuid) {
                let key = |j: &Journal, x: XactId| {
                    let mut v: Vec<(usize, Option<Amount>)> =
                        j.xacts[x].posts.iter().map(|&p| (j.posts[p].account, j.posts[p].amount.clone())).collect();
                    v.sort_by_key(|(a, _)| *a);
                    v
                };
                let (a, b) = (key(self, xid), key(self, other));
                if a.len() != b.len() || a.iter().zip(&b).any(|(x, y)| x.0 != y.0 || x.1 != y.1) {
                    let ctx = |j: &Journal, x: XactId| match &j.xacts[x].item.pos {
                        Some(p) => crate::error::source_context(&p.pathname, p.beg_pos, p.end_pos, "> "),
                        None => "<no source context>".to_string(),
                    };
                    add_error_context("While comparing this previously seen transaction:");
                    add_error_context(&ctx(self, other));
                    add_error_context("to this later transaction:");
                    add_error_context(&ctx(self, xid));
                    return Err(Error::new("Transactions with the same UUID must have equivalent postings"));
                }
                return Ok(false);
            }
            self.checksum_map.insert(uuid, xid);
        }
        self.xact_list.push(xid);
        Ok(true)
    }

    fn check_all_metadata(&mut self, obj: ObjRef) -> Result<()> {
        let item = match obj {
            ObjRef::Xact(x) => &self.xacts[x].item,
            ObjRef::Post(p) => &self.posts[p].item,
            ObjRef::Account(_) | ObjRef::Report => return Ok(()),
        };
        let Some(md) = &item.metadata else { return Ok(()) };
        let tags: Vec<(String, Value)> = md.iter().map(|(k, t)| (k.clone(), t.value.clone().unwrap_or(Value::Null))).collect();
        let saved = self.current.clone();
        if let (Some(cur), Some(pos)) = (&mut self.current, &item.pos) {
            cur.pathname = pos.pathname.to_string();
            cur.linenum = pos.beg_line;
        }
        let mut result = Ok(());
        for (k, v) in tags {
            if let Err(e) = self.register_metadata(&k, &v, Some(obj)) {
                result = Err(e);
                break;
            }
        }
        self.current = saved;
        result
    }

    /// Runs posting-generating automated transactions, then assertion-only ones, then
    /// `account` directive checks, for a just-finalized transaction.
    pub fn extend_xact(&mut self, xid: XactId) -> Result<()> {
        if self.current.is_none() {
            return Ok(());
        }
        let autos = self.auto_xacts.clone();
        for &a in &autos {
            if !self.xacts[a].posts.is_empty() {
                self.apply_auto_xact(a, xid)?;
            }
        }
        for &a in &autos {
            if self.xacts[a].posts.is_empty() && self.xacts[a].auto().is_some_and(|d| d.scoped_to_account.is_none()) {
                self.apply_auto_xact(a, xid)?;
            }
        }
        if !self.account_check_xacts.is_empty() {
            for pid in self.xacts[xid].posts.clone() {
                let acct = self.posts[pid].account;
                if let Some(list) = self.account_check_xacts.get(&acct).cloned() {
                    for a in list {
                        self.apply_checks_to_post(a, pid)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn run_checks(&mut self, auto: XactId, pid: PostId, xid: Option<XactId>) -> Result<()> {
        let checks = self.xacts[auto].auto().map(|d| d.check_exprs.clone()).unwrap_or_default();
        for (expr, kind) in checks {
            let v = {
                let mut env = Env::new(self);
                env.push_obj(ObjRef::Post(pid));
                expr.calc(&mut env)?
            };
            if kind == CheckKind::General {
                continue;
            }
            if !v.to_boolean()? {
                if kind == CheckKind::Assertion {
                    return Err(Error::new(format!("Transaction assertion failed: {}", expr.print())));
                }
                let loc = match xid.and_then(|x| self.xacts[x].item.pos.clone()) {
                    Some(p) => file_context(&p.pathname, p.beg_line),
                    None => self.current.as_ref().map(|c| c.location()).unwrap_or_default(),
                };
                let mut msg = format!("{} Transaction check failed: {}", loc, expr.print());
                if let Some(p) = &self.xacts[auto].item.pos {
                    msg.push_str(&format!("\n  (check expression at \"{}\", line {})", p.pathname, p.beg_line));
                }
                warning(&msg);
            }
        }
        Ok(())
    }

    fn apply_checks_to_post(&mut self, auto: XactId, pid: PostId) -> Result<()> {
        if !self.xacts[auto].auto().is_some_and(|d| d.enabled && !d.check_exprs.is_empty()) {
            return Ok(());
        }
        let xid = self.posts[pid].xact;
        let r = self.run_checks(auto, pid, xid);
        if r.is_err() {
            add_error_context(&item_context(&self.xacts[auto].item, "While applying automated transaction"));
            if let Some(x) = xid {
                add_error_context(&item_context(&self.xacts[x].item, "While extending transaction"));
            }
        }
        r
    }

    /// The original's fast path for account-only predicates; `None` means an operator it
    /// cannot handle, which turns the fast path (and its per-account memo) off for good.
    fn quick_match(&self, op: &crate::expr::op::Op, pid: PostId) -> Option<bool> {
        use crate::expr::op::Kind;
        let side = |s: &Option<std::rc::Rc<crate::expr::op::Op>>| s.as_ref().and_then(|o| self.quick_match(o, pid));
        match op.kind {
            Kind::Value => op.value.to_boolean().ok(),
            Kind::Match => {
                let (l, r) = (op.left.as_ref()?, op.right.as_ref()?);
                match (&l.kind, &r.value) {
                    (Kind::Ident, Value::Mask(m)) if l.ident == "account" && r.is_value() => {
                        Some(m.is_match(self.fullname(self.posts[pid].account)))
                    }
                    _ => None,
                }
            }
            Kind::Eq => Some(side(&op.left)? == side(&op.right)?),
            Kind::Not => Some(!side(&op.left)?),
            Kind::And => Some(side(&op.left)? && side(&op.right)?),
            Kind::Or => Some(side(&op.left)? || side(&op.right)?),
            Kind::Query => {
                let colon = op.right.as_ref()?;
                if side(&op.left)? {
                    side(&colon.left)
                } else {
                    side(&colon.right)
                }
            }
            _ => None,
        }
    }

    fn predicate_matches(&mut self, auto: XactId, pid: PostId) -> Result<bool> {
        let account = self.fullname(self.posts[pid].account).to_string();
        let data = self.xacts[auto].auto().unwrap();
        let pred = data.predicate.clone();
        if data.try_quick_match {
            if let Some(&m) = data.memoized.get(&account) {
                return Ok(m);
            }
            if let Some(m) = pred.op().and_then(|op| self.quick_match(&op, pid)) {
                self.xacts[auto].auto_mut().unwrap().memoized.insert(account, m);
                return Ok(m);
            }
            let d = self.xacts[auto].auto_mut().unwrap();
            d.try_quick_match = false;
            d.memoized.clear();
        }
        let saved = self.use_aux_date;
        self.use_aux_date = false;
        let r = {
            let mut env = Env::new(self);
            env.push_obj(ObjRef::Post(pid));
            pred.calc(&mut env).and_then(|v| v.to_boolean())
        };
        self.use_aux_date = saved;
        r
    }

    fn apply_deferred_note(&mut self, pid: PostId, text: &str, overwrite: bool) -> Result<()> {
        let post = &mut self.posts[pid];
        match &mut post.item.note {
            Some(n) => {
                n.push('\n');
                n.push_str(text);
            }
            None => post.item.note = Some(text.to_string()),
        }
        self.parse_item_tags(ObjRef::Post(pid), text, overwrite)
    }

    /// Applies `[date]` and tag settings from a note to a transaction or posting.
    pub fn parse_item_tags(&mut self, obj: ObjRef, text: &str, overwrite: bool) -> Result<()> {
        {
            let item = match obj {
                ObjRef::Xact(x) => &mut self.xacts[x].item,
                ObjRef::Post(p) => &mut self.posts[p].item,
                ObjRef::Account(_) | ObjRef::Report => return Ok(()),
            };
            item.parse_note_dates(text)?;
        }
        for tag in super::item::scan_metadata_tags(text) {
            match tag {
                ParsedTag::Names(names) => {
                    for n in names {
                        let item = self.obj_item_mut(obj);
                        item.set_tag(&n, None, overwrite).from_note = true;
                    }
                }
                ParsedTag::Setting { key, field, by_value } => {
                    let value = if by_value {
                        let e = crate::expr::Expr::parse(&field)?;
                        let mut env = Env::new(self);
                        env.push_obj(obj);
                        e.calc(&mut env)?
                    } else {
                        Value::String(field)
                    };
                    let item = self.obj_item_mut(obj);
                    item.set_tag(&key, Some(value), overwrite).from_note = true;
                }
            }
        }
        Ok(())
    }

    fn obj_item_mut(&mut self, obj: ObjRef) -> &mut super::Item {
        match obj {
            ObjRef::Xact(x) => &mut self.xacts[x].item,
            ObjRef::Post(p) => &mut self.posts[p].item,
            ObjRef::Account(_) | ObjRef::Report => unreachable!("accounts keep tags separately"),
        }
    }

    fn apply_auto_xact(&mut self, auto: XactId, xid: XactId) -> Result<()> {
        let r = self.apply_auto_xact_inner(auto, xid);
        if r.is_err() {
            add_error_context(&item_context(&self.xacts[auto].item, "While applying automated transaction"));
            add_error_context(&item_context(&self.xacts[xid].item, "While extending transaction"));
        }
        r
    }

    fn apply_auto_xact_inner(&mut self, auto: XactId, xid: XactId) -> Result<()> {
        let initial_posts = self.xacts[xid].posts.clone();
        let Some(data) = self.xacts[auto].auto() else { return Ok(()) };
        if !data.enabled {
            return Ok(());
        }
        let templates = self.xacts[auto].posts.clone();
        let deferred = data.deferred_notes.clone();
        let assertion_only = templates.is_empty();
        let mut needs_verify = false;

        for initial in initial_posts {
            let ip = &self.posts[initial];
            if ip.has_flags(ITEM_GENERATED) && !ip.has_flags(POST_CALCULATED) && !assertion_only {
                continue;
            }
            let matches = self.predicate_matches(auto, initial)?;
            if !matches {
                continue;
            }
            for d in deferred.iter().filter(|d| d.apply_to_post.is_none()) {
                self.apply_deferred_note(initial, &d.tag_data, d.overwrite_existing)?;
            }
            let saved = self.use_aux_date;
            self.use_aux_date = false;
            let r = self.run_checks(auto, initial, Some(xid));
            self.use_aux_date = saved;
            r?;

            for &tpl in &templates {
                let t = self.posts[tpl].clone();
                let post_amount = match &t.amount {
                    Some(a) => a.clone(),
                    None => {
                        let Some(expr) = &t.amount_expr else {
                            return Err(Error::new("Automated transaction's posting has no amount"));
                        };
                        let v = {
                            let mut env = Env::new(self);
                            env.push_obj(ObjRef::Post(initial));
                            expr.calc(&mut env)?
                        };
                        match v {
                            Value::Integer(_) => v.to_amount()?,
                            Value::Amount(a) => a,
                            _ => return Err(Error::new("Amount expressions must result in a simple amount")),
                        }
                    }
                };
                let amt = if post_amount.has_commodity() {
                    post_amount
                } else {
                    let base = self.posts[initial].amount.clone().unwrap_or_else(Amount::zero);
                    base.times(&post_amount)
                };

                let mut fullname = self.fullname(t.account).to_string();
                let re = Regex::new("\\$([A-Za-z_]+)", false).expect("static pattern");
                let mut account = t.account;
                if let Some(caps) = re.captures(&fullname) {
                    let sub = caps[1].clone().unwrap_or_default();
                    let v = {
                        let mut env = Env::new(self);
                        env.push_obj(ObjRef::Account(self.posts[initial].account));
                        crate::expr::Expr::parse(&sub)?.calc(&mut env)?
                    };
                    if let Value::String(s) = v {
                        fullname = re.replace_all(&fullname, &s);
                        account = self.find_account(&fullname)?;
                    }
                }

                let mut np = Post::new(account);
                np.amount = Some(amt.clone());
                np.copy_details(&t);
                if t.item.date.is_none() && self.posts[initial].item.date.is_some() {
                    np.item.date = self.posts[initial].item.date;
                }
                if t.item.date_aux.is_none() && self.posts[initial].item.date_aux.is_some() {
                    np.item.date_aux = self.posts[initial].item.date_aux;
                }
                if t.cost.is_some() {
                    np.cost = t.cost.clone();
                } else if self.posts[initial].cost.is_some() {
                    if let Some(price) = amt.annotation().and_then(|a| a.price.clone()) {
                        let mut cost = price.unrounded();
                        if amt.annotation().unwrap().has_flags(crate::annotate::PRICE_NOT_PER_UNIT) {
                            if amt.sign() < 0 {
                                cost.negate();
                            }
                        } else {
                            let cc = cost.commodity().cloned();
                            cost.mul(&amt);
                            cost.set_commodity(cc);
                        }
                        np.cost = Some(cost);
                        np.item.add_flags(POST_COST_CALCULATED);
                    }
                }
                match self.xacts[xid].item.state {
                    State::Cleared => np.item.state = State::Cleared,
                    State::Pending => np.item.state = State::Pending,
                    State::Uncleared => {}
                }
                np.item.add_flags(ITEM_GENERATED);
                np.xact = Some(xid);

                let mut target = account;
                if self.accounts[target].name == "Unknown" {
                    let payee = self.xacts[xid].payee().to_string();
                    if let Some((_, a)) = self.payees_for_unknown_accounts.iter().find(|(m, _)| m.is_match(&payee)) {
                        target = *a;
                    }
                }
                let pid = self.posts.len();
                self.posts.push(np);
                let name = self.fullname(target).to_string();
                let master = self.master;
                let registered = self.register_account(&name, Some(pid), master)?;
                self.posts[pid].account = registered;

                for d in deferred.iter().filter(|d| d.apply_to_post.is_none() || d.apply_to_post == Some(tpl)) {
                    self.apply_deferred_note(pid, &d.tag_data, d.overwrite_existing)?;
                }

                self.xacts[xid].posts.push(pid);
                self.accounts[registered].posts.push(pid);
                if self.posts[pid].must_balance() {
                    needs_verify = true;
                }
            }
        }
        if needs_verify {
            self.verify(xid)?;
        }
        Ok(())
    }
}
