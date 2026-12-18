use crate::amount::{Amount, PARSE_NO_ASSIGN, PARSE_NO_MIGRATE, PARSE_NO_REDUCE, PARSE_PARTIAL, PARSE_SINGLE};
use crate::annotate::{Annotation, KeepDetails, PRICE_FIXATED};
use crate::balance::Balance;
use crate::commodity;
use crate::cursor::Cursor;
use crate::datetime::parse_date;
use crate::error::{add_error_context, line_context, source_context, Error, Result};
use crate::expr::{CheckKind, Env, Expr};
use crate::journal::item::{Item, Position, State, ITEM_NOTE_ON_NEXT_LINE};
use crate::journal::post::*;
use crate::journal::xact::{DeferredTag, PeriodData, Xact, XactKind};
use crate::journal::{AccountId, CheckingStyle, ObjRef, Post, PostId, XactId};
use crate::mask::Mask;
use crate::query::Query;
use crate::times::DateInterval;
use crate::value::Value;

use super::directives::auto_data;
use super::{next_element, skip_ws, ApplyValue, Instance};

fn is_check_line(p: &str, allow_eval: bool) -> Option<(char, usize)> {
    let b = p.as_bytes();
    let ws = |i: usize| b.get(i).is_some_and(|c| crate::cursor::is_space(*c));
    if b.len() > 7 && p.starts_with("assert") && ws(6) {
        return Some(('a', 6));
    }
    if b.len() > 6 && p.starts_with("check") && ws(5) {
        return Some(('c', 5));
    }
    if b.len() > 5 && (p.starts_with("expr") || (allow_eval && p.starts_with("eval"))) && ws(4) {
        return Some(('e', 4));
    }
    None
}

fn checked_kind(c: char) -> CheckKind {
    match c {
        'a' => CheckKind::Assertion,
        'c' => CheckKind::Check,
        _ => CheckKind::General,
    }
}

impl<'a, 'h> Instance<'a, 'h> {
    pub(super) fn position(&mut self) -> Position {
        let sequence = self.next_sequence();
        Position {
            pathname: self.pathname.clone(),
            beg_pos: self.line_beg_pos,
            beg_line: self.linenum,
            end_pos: 0,
            end_line: 0,
            sequence,
        }
    }

    pub(super) fn append_note(&mut self, obj: ObjRef, text: &str, overwrite: bool) -> Result<()> {
        let item = match obj {
            ObjRef::Xact(x) => &mut self.journal.xacts[x].item,
            ObjRef::Post(p) => &mut self.journal.posts[p].item,
            ObjRef::Account(_) | ObjRef::Report => return Ok(()),
        };
        match &mut item.note {
            Some(n) => {
                n.push('\n');
                n.push_str(text);
            }
            None => item.note = Some(text.to_string()),
        }
        self.journal.parse_item_tags(obj, text, overwrite)
    }

    fn mark_note_line(&mut self, obj: ObjRef) {
        let curr = self.curr_pos;
        let item = match obj {
            ObjRef::Xact(x) => &mut self.journal.xacts[x].item,
            ObjRef::Post(p) => &mut self.journal.posts[p].item,
            ObjRef::Account(_) | ObjRef::Report => return,
        };
        item.add_flags(ITEM_NOTE_ON_NEXT_LINE);
        if let Some(pos) = &mut item.pos {
            pos.end_pos = curr;
            pos.end_line += 1;
        }
    }

    pub(super) fn xact_directive(&mut self, line: &str) -> Result<()> {
        let xid = self.parse_xact(line)?;
        if self.journal.add_xact(xid)? {
            self.counts.count += 1;
        }
        Ok(())
    }

    fn parse_xact(&mut self, line: &str) -> Result<XactId> {
        let xid = self.journal.xacts.len();
        let mut x = Xact::plain();
        x.item.pos = Some(self.position());
        self.journal.xacts.push(x);
        let mut reveal = true;
        let r = self.parse_xact_body(xid, line, &mut reveal);
        if r.is_err() && reveal {
            add_error_context("While parsing transaction:");
            let beg = self.journal.xacts[xid].item.pos.as_ref().unwrap().beg_pos;
            add_error_context(&source_context(&self.pathname, beg, self.curr_pos, "> "));
        }
        r.map(|_| xid)
    }

    fn parse_xact_body(&mut self, xid: XactId, line: &str, reveal: &mut bool) -> Result<()> {
        let (date_tok, mut next) = next_element(line, false);
        let (date_str, aux) = match date_tok.find('=') {
            Some(i) => (&date_tok[..i], Some(&date_tok[i + 1..])),
            None => (date_tok, None),
        };
        if let Some(aux) = aux {
            self.journal.xacts[xid].item.date_aux = Some(parse_date(aux).map_err(Error::new)?);
        }
        self.journal.xacts[xid].item.date = Some(parse_date(date_str).map_err(Error::new)?);

        let mut state = State::Uncleared;
        let take_state = |next: &mut Option<&str>, state: &mut State| {
            if let Some(n) = *next {
                if let Some(rest) = n.strip_prefix('*') {
                    *state = State::Cleared;
                    *next = Some(skip_ws(rest));
                } else if let Some(rest) = n.strip_prefix('!') {
                    *state = State::Pending;
                    *next = Some(skip_ws(rest));
                }
            }
        };
        take_state(&mut next, &mut state);
        let mut code = None;
        if let Some(n) = next {
            if let Some(rest) = n.strip_prefix('(') {
                if let Some(close) = rest.find(')') {
                    code = Some(rest[..close].to_string());
                    next = Some(skip_ws(&rest[close + 1..]));
                }
            }
        }
        if state == State::Uncleared {
            take_state(&mut next, &mut state);
        }
        self.journal.xacts[xid].item.state = state;

        let mut note: Option<&str> = None;
        let payee = match next {
            Some(n) if !n.is_empty() => {
                let b = n.as_bytes();
                let (mut spaces, mut tabs) = (0, 0);
                let mut end = b.len();
                let mut p = 0;
                while p < b.len() {
                    match b[p] {
                        b' ' => spaces += 1,
                        b'\t' => tabs += 1,
                        b';' if tabs > 0 || spaces > 1 => {
                            let mut q = p;
                            while q > 0 && crate::cursor::is_space(b[q - 1]) {
                                q -= 1;
                            }
                            end = q;
                            note = Some(&n[p + 1..]);
                            break;
                        }
                        _ => {
                            spaces = 0;
                            tabs = 0;
                        }
                    }
                    p += 1;
                }
                self.journal.validate_payee(&n[..end])?
            }
            _ => "<Unspecified payee>".to_string(),
        };
        self.journal.xacts[xid].kind = XactKind::Plain { code, payee };
        if let Some(text) = note {
            self.append_note(ObjRef::Xact(xid), text, false)?;
        }

        let mut last_post: Option<PostId> = None;
        while self.peek_whitespace_line() {
            let Some(l) = self.read_line() else { break };
            let p = skip_ws(&l);
            if p.is_empty() {
                break;
            }
            let item = match last_post {
                Some(pid) => ObjRef::Post(pid),
                None => ObjRef::Xact(xid),
            };
            if let Some(rest) = p.strip_prefix(';') {
                self.append_note(item, rest, true)?;
                self.mark_note_line(item);
            } else if let Some((c, skip)) = is_check_line(p, false) {
                let text = skip_ws(&p[skip..]);
                let expr = Expr::parse(text)?;
                let v = {
                    let mut env = Env::new(self.journal);
                    env.push_obj(item);
                    expr.calc(&mut env)?
                };
                if c != 'e' && !v.to_boolean()? {
                    if c == 'a' {
                        return Err(Error::new(format!("Transaction assertion failed: {}", text)));
                    }
                    self.warning(&format!("Transaction check failed: {}", text));
                }
            } else {
                *reveal = false;
                if last_post.is_none() {
                    let uuid = self.journal.xacts[xid].item.get_tag("UUID").and_then(|t| t.value.clone()).map(|v| v.to_string());
                    if let Some(payee) = uuid.and_then(|u| self.journal.payee_uuid_mappings.get(&u).cloned()) {
                        if let XactKind::Plain { payee: py, .. } = &mut self.journal.xacts[xid].kind {
                            *py = payee;
                        }
                    }
                }
                let account = self.top_account();
                let pid = self.parse_post(p, account, Some(xid), false)?;
                *reveal = true;
                self.journal.xacts[xid].posts.push(pid);
                last_post = Some(pid);
            }
        }

        let (curr, line) = (self.curr_pos, self.linenum);
        if let Some(pos) = &mut self.journal.xacts[xid].item.pos {
            pos.end_pos = curr;
            pos.end_line = line;
        }

        let tags: Vec<String> = self
            .applications()
            .filter_map(|a| match &a.value {
                ApplyValue::Tag(t) => Some(t.clone()),
                _ => None,
            })
            .collect();
        if !tags.is_empty() {
            let existing: Vec<String> = self.journal.xacts[xid]
                .item
                .metadata
                .as_ref()
                .map(|m| m.iter().map(|(k, _)| k.clone()).collect())
                .unwrap_or_default();
            for t in &tags {
                self.journal.parse_item_tags(ObjRef::Xact(xid), t, false)?;
            }
            if let Some(md) = &mut self.journal.xacts[xid].item.metadata {
                for (k, d) in md.iter_mut() {
                    if !existing.contains(k) {
                        d.from_note = false;
                    }
                }
            }
        }
        Ok(())
    }

    fn compute_balance_diff(&self, amt: &Amount, pid: PostId, xid: XactId, strip: bool) -> Result<Balance> {
        let j = &*self.journal;
        let post = &j.posts[pid];
        let account = post.account;
        let real_only = !post.item.has_any(POST_VIRTUAL | POST_IS_TIMELOG)
            && j.accounts[account].posts.iter().any(|&p| !j.posts[p].item.has_any(POST_VIRTUAL | POST_IS_TIMELOG));
        let keep = KeepDetails::default();
        let mut total = Value::Null;
        let file_order = j.check_in_file_order || (j.use_aux_date && j.post_aux_date(pid).is_none());
        let cutoff = j.post_date(pid);
        let mut seen = std::collections::HashSet::new();
        for &p in &j.accounts[account].posts {
            if !seen.insert(p) {
                continue;
            }
            let other = &j.posts[p];
            if file_order {
                if real_only && other.item.has_any(POST_VIRTUAL | POST_IS_TIMELOG) {
                    continue;
                }
            } else if real_only && other.item.has_flags(POST_VIRTUAL) {
                continue;
            }
            if let Some(a) = &other.amount {
                if file_order || j.post_date(p) <= cutoff {
                    crate::value::add_or_set(&mut total, a)?;
                }
            }
        }
        if strip {
            total = total.strip_annotations();
        }
        let mut diff = Balance::from_amount(amt);
        match &total {
            Value::Amount(a) => diff.sub_amount(&a.reduced())?,
            Value::Balance(b) => diff.sub_balance(b)?,
            _ => {}
        }
        for &p in &j.xacts[xid].posts {
            let other = &j.posts[p];
            if other.account != account {
                continue;
            }
            let Some(a) = &other.amount else { continue };
            if real_only && other.item.has_any(POST_VIRTUAL | POST_IS_TIMELOG) {
                continue;
            }
            let a = if strip { a.strip_annotations(&keep) } else { a.clone() };
            diff.sub_amount(&a)?;
        }
        Ok(diff)
    }

    /// Parses one posting line; `xact` is None for automated and periodic templates.
    pub(super) fn parse_post(&mut self, line: &str, account: AccountId, xact: Option<XactId>, defer_expr: bool) -> Result<PostId> {
        let pid = self.journal.posts.len();
        let mut post = Post::new(account);
        post.xact = xact;
        post.item.pos = Some(self.position());
        self.journal.posts.push(post);
        let mut beg = 0usize;
        let r = self.parse_post_body(pid, line, account, xact, defer_expr, &mut beg);
        if let Err(e) = r {
            add_error_context("While parsing posting:");
            add_error_context(&line_context(line, beg, line.len()));
            return Err(e);
        }
        Ok(pid)
    }

    fn parse_post_body(
        &mut self,
        pid: PostId,
        line: &str,
        account: AccountId,
        xact: Option<XactId>,
        defer_expr: bool,
        beg: &mut usize,
    ) -> Result<()> {
        let len = line.len();
        let mut p = len - skip_ws(line).len();
        let b = line.as_bytes();
        match b.get(p) {
            Some(b'*') => {
                self.journal.posts[pid].item.state = State::Cleared;
                p = len - skip_ws(&line[p + 1..]).len();
            }
            Some(b'!') => {
                self.journal.posts[pid].item.state = State::Pending;
                p = len - skip_ws(&line[p + 1..]).len();
            }
            _ => {}
        }
        if let Some(x) = xact {
            let xs = self.journal.xacts[x].item.state;
            if xs != State::Uncleared && self.journal.posts[pid].item.state == State::Uncleared {
                self.journal.posts[pid].item.state = xs;
            }
        }
        if p >= len || b[p] == b';' {
            return Err(Error::new("Posting has no account"));
        }

        let (acct_part, rest) = next_element(&line[p..], true);
        let mut next: Option<usize> = rest.map(|r| len - r.len());
        let mut name = acct_part.trim_end_matches(|c: char| c.is_ascii() && crate::cursor::is_space(c as u8));
        let nb = name.as_bytes();
        if nb.len() >= 1 {
            let (f, l) = (nb[0], nb[nb.len() - 1]);
            if (f == b'[' && l == b']') || (f == b'(' && l == b')') {
                let flags = if f == b'[' { POST_VIRTUAL | POST_MUST_BALANCE } else { POST_VIRTUAL };
                self.journal.posts[pid].item.add_flags(flags);
                name = &name[1..name.len().saturating_sub(1).max(1)];
            } else if f == b'<' && l == b'>' {
                self.journal.posts[pid].item.add_flags(POST_DEFERRED);
                name = &name[1..name.len().saturating_sub(1).max(1)];
            }
        }
        let acct = self.journal.register_account(name, Some(pid), account)?;
        self.journal.posts[pid].account = acct;

        let at = |i: Option<usize>| i.and_then(|i| b.get(i).copied());
        if let Some(n) = next.filter(|&n| n < len && b[n] != b';' && b[n] != b'=') {
            *beg = n;
            let mut cur = Cursor::from_bytes(&b[n..]);
            if b[n] != b'(' {
                let a = Amount::parse(&mut cur, PARSE_NO_REDUCE)?.unwrap_or_else(Amount::zero);
                self.journal.posts[pid].amount = Some(a);
            } else {
                let expr = Expr::parse_cursor(&mut cur, PARSE_NO_REDUCE | PARSE_SINGLE | PARSE_NO_ASSIGN | PARSE_PARTIAL)?;
                if !expr.is_empty() {
                    if !defer_expr {
                        let v = {
                            let mut env = Env::new(self.journal);
                            env.push_obj(ObjRef::Post(pid));
                            expr.calc(&mut env)?
                        };
                        let a = match v {
                            Value::Integer(_) | Value::Amount(_) => v.to_amount()?,
                            _ => return Err(Error::new("Amount expressions must result in a simple amount")),
                        };
                        self.journal.posts[pid].amount = Some(a);
                    }
                    self.journal.posts[pid].amount_expr = Some(expr);
                }
            }
            self.after_amount(pid)?;

            if cur.eof() {
                next = None;
            } else {
                let after = n + cur.pos;
                next = Some(len - skip_ws(&line[after..]).len());
                let mut q = next.unwrap();
                if at(Some(q)) == Some(b'@') || (at(Some(q)) == Some(b'(') && at(Some(q + 1)) == Some(b'@')) {
                    if b[q] == b'(' {
                        self.journal.posts[pid].item.add_flags(POST_COST_VIRTUAL);
                        q += 1;
                    }
                    q += 1;
                    let mut per_unit = true;
                    if at(Some(q)) == Some(b'@') {
                        per_unit = false;
                        self.journal.posts[pid].item.add_flags(POST_COST_IN_FULL);
                        q += 1;
                    }
                    if self.journal.posts[pid].has_flags(POST_COST_VIRTUAL) && at(Some(q)) == Some(b')') {
                        q += 1;
                    }
                    let mut cp = len - skip_ws(&line[q.min(len)..]).len();
                    if cp >= len {
                        return Err(Error::new("Expected a cost amount"));
                    }
                    let mut fixed = false;
                    if b[cp] == b'=' {
                        cp += 1;
                        fixed = true;
                        if cp >= len {
                            return Err(Error::new("Posting is missing a cost amount"));
                        }
                    }
                    *beg = cp;
                    let mut ccur = Cursor::from_bytes(&b[cp..]);
                    let mut cost = if b[cp] != b'(' {
                        Amount::parse(&mut ccur, PARSE_NO_MIGRATE)?.unwrap_or_else(Amount::zero)
                    } else {
                        let e = Expr::parse_cursor(&mut ccur, PARSE_NO_MIGRATE | PARSE_SINGLE | PARSE_NO_ASSIGN | PARSE_PARTIAL)?;
                        let mut env = Env::new(self.journal);
                        env.push_obj(ObjRef::Post(pid));
                        e.calc(&mut env)?.to_amount()?
                    };
                    if cost.sign() < 0 {
                        return Err(Error::new("A posting's cost may not be negative"));
                    }
                    cost.in_place_unround();
                    let amount = self.journal.posts[pid].amount.clone().unwrap_or_else(Amount::zero);
                    if per_unit {
                        let cc = cost.commodity().cloned();
                        cost.mul(&amount);
                        cost.set_commodity(cc);
                    } else if amount.sign() < 0 {
                        cost.negate();
                    }
                    let post = &mut self.journal.posts[pid];
                    if fixed {
                        post.item.add_flags(POST_COST_FIXATED);
                    }
                    post.cost = Some(cost.clone());
                    post.given_cost = Some(cost);
                    next = if ccur.eof() { None } else { Some(len - skip_ws(&line[cp + ccur.pos..]).len()) };
                }
            }
        }

        if let (Some(x), Some(n)) = (xact, next) {
            if at(Some(n)) == Some(b'=') {
                *beg = n + 1;
                let ap = len - skip_ws(&line[n + 1..]).len();
                if ap >= len {
                    return Err(Error::new("Expected an balance assignment/assertion amount"));
                }
                *beg = ap;
                let mut acur = Cursor::from_bytes(&b[ap..]);
                let amt = if b[ap] != b'(' {
                    Amount::parse(&mut acur, 0)?.unwrap_or_else(Amount::zero)
                } else {
                    let e = Expr::parse_cursor(&mut acur, PARSE_SINGLE | PARSE_NO_MIGRATE | PARSE_PARTIAL)?;
                    let mut env = Env::new(self.journal);
                    env.push_obj(ObjRef::Post(pid));
                    e.calc(&mut env)?.to_amount()?
                };
                self.journal.posts[pid].assigned_amount = Some(amt.clone());
                if self.journal.use_aux_date && !acur.eof() {
                    let rest = skip_ws(&line[ap + acur.pos..]);
                    if let Some(note) = rest.strip_prefix(';') {
                        self.journal.parse_item_tags(ObjRef::Post(pid), note, true)?;
                    }
                }
                self.balance_assertion(pid, x, &amt)?;
                next = if acur.eof() { None } else { Some(len - skip_ws(&line[ap + acur.pos..]).len()) };
            }
        }

        if let Some(n) = next {
            if at(Some(n)) == Some(b';') {
                self.append_note(ObjRef::Post(pid), &line[n + 1..], true)?;
                next = None;
            }
        }
        if let Some(n) = next {
            if n < len {
                let ch = line[n..].chars().next().unwrap();
                return Err(Error::new(format!("Unexpected char '{}' (Note: inline math requires parentheses)", ch)));
            }
        }

        let (curr, ln) = (self.curr_pos, self.linenum);
        if let Some(pos) = &mut self.journal.posts[pid].item.pos {
            pos.end_pos = curr;
            pos.end_line = ln;
        }
        let tag_payee = self.journal.posts[pid].item.get_tag("Payee").and_then(|t| t.value.clone()).map(|v| v.to_string());
        if let Some(payee) = tag_payee.filter(|p| !p.is_empty()) {
            let v = self.journal.validate_payee(&payee)?;
            self.journal.posts[pid].payee = Some(v);
        }
        Ok(())
    }

    fn after_amount(&mut self, pid: PostId) -> Result<()> {
        let Some(amount) = self.journal.posts[pid].amount.clone() else { return Ok(()) };
        let Some(comm) = amount.commodity().cloned() else { return Ok(()) };
        if let Some(ann) = amount.annotation() {
            self.journal.posts[pid].item.add_flags(POST_AMOUNT_USER_ANNOTATED);
            if ann.date.is_some() {
                self.journal.posts[pid].item.add_flags(POST_AMOUNT_USER_DATE);
            }
        }
        if self.journal.posts[pid].amount_expr.is_none()
            && comm.has_flags(commodity::STYLE_NO_MIGRATE)
            && amount.precision() > comm.precision()
        {
            let style = if self.journal.commodity_checking_style != CheckingStyle::Normal {
                self.journal.commodity_checking_style
            } else {
                self.journal.checking_style
            };
            let msg = format!(
                "Amount for commodity '{}' has {} decimal places but declared format only shows {}",
                comm.symbol(),
                amount.precision(),
                comm.precision()
            );
            match style {
                CheckingStyle::Warning => self.warning(&msg),
                CheckingStyle::Error => return Err(Error::new(msg)),
                _ => {}
            }
        }
        self.journal.register_commodity(&comm, false)?;
        if !amount.has_annotation() {
            let rate = self.applications().find_map(|a| match &a.value {
                ApplyValue::Fixed(c, price) if *c == comm => Some(price.clone()),
                _ => None,
            });
            if let Some(price) = rate {
                let details = Annotation::new(Some(price), None, None);
                details.add_flags(PRICE_FIXATED);
                if let Some(a) = &mut self.journal.posts[pid].amount {
                    a.annotate(&details);
                }
            }
        }
        Ok(())
    }

    fn balance_assertion(&mut self, pid: PostId, xid: XactId, amt: &Amount) -> Result<()> {
        let keep = KeepDetails::default();
        let is_dup = self.journal.xacts[xid]
            .item
            .get_tag("UUID")
            .and_then(|t| t.value.clone())
            .is_some_and(|u| self.journal.checksum_map.contains_key(&u.to_string()));
        if is_dup {
            return Ok(());
        }
        let strip = !amt.has_annotation();
        let mut diff = self.compute_balance_diff(amt, pid, xid, strip)?;
        let zero_of = |a: &Amount| a.minus(a).unwrap_or_else(|_| Amount::zero());
        if let Some(c) = amt.commodity() {
            diff = match diff.commodity_amount(Some(c))? {
                Some(w) => Balance::from_amount(&w),
                None => Balance::from_amount(&zero_of(amt)),
            };
        }
        let post_amount = self.journal.posts[pid].amount.clone();
        match post_amount {
            None => {
                let new_amount = if !diff.is_zero() {
                    if strip {
                        let ann = self.compute_balance_diff(amt, pid, xid, false)?;
                        ann.to_amount().or_else(|_| diff.to_amount())?
                    } else {
                        diff.to_amount().or_else(|_| diff.strip_annotations(&keep).to_amount())?
                    }
                } else {
                    zero_of(amt)
                };
                let post = &mut self.journal.posts[pid];
                post.amount = Some(new_amount);
                post.item.add_flags(POST_CALCULATED);
            }
            Some(a) => {
                let post_amt = if strip { a.reduced().strip_annotations(&keep) } else { a.reduced() };
                diff.sub_amount(&post_amt)?;
                if !self.no_assertions() && !diff.is_zero() {
                    let mut tot = diff.negated();
                    tot.add_amount(amt)?;
                    if strip {
                        tot = tot.strip_annotations(&keep);
                    }
                    return Err(Error::new(format!("Balance assertion off by {} (expected to see {})", diff, tot)));
                }
            }
        }
        Ok(())
    }

    fn no_assertions(&self) -> bool {
        self.settings.no_assertions
    }

    pub(super) fn automated_xact_directive(&mut self, line: &str) -> Result<()> {
        let beg_pos = self.line_beg_pos;
        let body = skip_ws(&line[1..]);
        let bb = body.as_bytes();
        let mut name = String::new();
        let mut i = 0;
        match bb.first() {
            Some(&c @ (b'\'' | b'"' | b'/')) => {
                let chars: Vec<char> = body.chars().collect();
                let mut k = 1;
                let mut found = false;
                while k < chars.len() {
                    if chars[k] == '\\' {
                        k += 1;
                        if k >= chars.len() {
                            return Err(Error::new("Unexpected '\\' at end of pattern"));
                        }
                    } else if chars[k] == c as char {
                        k += 1;
                        found = true;
                        break;
                    }
                    name.push(chars[k]);
                    k += 1;
                }
                if !found {
                    return Err(Error::new(format!("Expected '{}' at end of pattern", c as char)));
                }
                if name.is_empty() {
                    return Err(Error::new("Match pattern is empty"));
                }
                i = chars[..k].iter().map(|c| c.len_utf8()).sum();
            }
            _ => {
                while i < bb.len() && bb[i] != b' ' && bb[i] != b'\t' {
                    i += 1;
                }
                name = body[..i].to_string();
            }
        }
        let after = skip_ws(&body[i..]);
        let cmd_end = after.find([' ', '\t']).unwrap_or(after.len());
        let command = &after[..cmd_end];
        let after_cmd = &after[cmd_end..];

        if command == "enable" || command == "disable" || command == "delete" {
            let mask = Mask::new(&name)?;
            let mut has_match = false;
            let ids = self.journal.auto_xacts.clone();
            let mut keep = Vec::new();
            for id in ids {
                let matched = self.journal.xacts[id].auto().and_then(|d| d.name.as_ref()).is_some_and(|n| mask.is_match(n));
                if matched {
                    has_match = true;
                    if command == "delete" {
                        continue;
                    }
                    self.journal.xacts[id].auto_mut().unwrap().enabled = command == "enable";
                }
                keep.push(id);
            }
            self.journal.auto_xacts = keep;
            if !has_match {
                self.warning(&format!(
                    "Automated transaction command '{}' with mask '{}' didn't match any automated transaction.",
                    command,
                    mask.str()
                ));
            }
            return Ok(());
        }

        let (query_text, xact_name) = if command == "::" { (skip_ws(after_cmd), Some(name.clone())) } else { (body, None) };

        let xid = self.journal.xacts.len();
        let mut reveal = true;
        let r = self.auto_xact_body(xid, query_text, xact_name, &name, &mut reveal);
        if r.is_err() && reveal {
            add_error_context("While parsing automated transaction:");
            add_error_context(&source_context(&self.pathname, beg_pos, self.curr_pos, "> "));
        }
        r
    }

    fn auto_xact_body(&mut self, xid: XactId, query_text: &str, xact_name: Option<String>, name: &str, reveal: &mut bool) -> Result<()> {
        if let Some(rest) = query_text.strip_prefix('=') {
            let rest = skip_ws(rest.trim_start_matches('='));
            if rest.is_empty() || rest.starts_with(';') {
                return Err(Error::new(
                    "Lines beginning with '=' are automated transactions, not dividers; for a comment or divider line, use ';' instead",
                ));
            }
        }
        let mut q = Query::new(&[query_text.to_string()], false);
        let Some(op) = q.parse(true)? else { return Err(Error::new("Expected predicate after '='")) };
        for &id in &self.journal.auto_xacts {
            if self.journal.xacts[id].auto().and_then(|d| d.name.as_deref()) == Some(name) {
                return Err(Error::new(format!("Automated transaction with name '{}' already exists", name)));
            }
        }
        let predicate = Expr::from_op(Some(op), query_text);
        let item = Item { pos: Some(self.position()), ..Item::default() };
        self.journal.xacts.push(Xact { item, posts: Vec::new(), kind: XactKind::Auto(Box::new(auto_data(predicate, xact_name))) });

        let mut last_post: Option<PostId> = None;
        while self.peek_whitespace_line() {
            let Some(l) = self.read_line() else { break };
            let p = skip_ws(&l);
            if p.is_empty() {
                break;
            }
            if let Some(rest) = p.strip_prefix(';') {
                let x = &mut self.journal.xacts[xid];
                match &mut x.item.note {
                    Some(n) => {
                        n.push('\n');
                        n.push_str(rest);
                    }
                    None => x.item.note = Some(rest.to_string()),
                }
                let d = x.auto_mut().unwrap();
                let active = d.active_post;
                d.deferred_notes.push(DeferredTag { tag_data: rest.to_string(), overwrite_existing: true, apply_to_post: active });
                match last_post {
                    Some(pid) => self.mark_note_line(ObjRef::Post(pid)),
                    None => self.mark_note_line(ObjRef::Xact(xid)),
                }
            } else if let Some((c, skip)) = is_check_line(p, true) {
                let e = Expr::parse(skip_ws(&p[skip..]))?;
                self.journal.xacts[xid].auto_mut().unwrap().check_exprs.push((e, checked_kind(c)));
            } else {
                *reveal = false;
                let account = self.top_account();
                let pid = self.parse_post(p, account, None, true)?;
                *reveal = true;
                let x = &mut self.journal.xacts[xid];
                x.posts.push(pid);
                x.auto_mut().unwrap().active_post = Some(pid);
                last_post = Some(pid);
            }
        }
        let (curr, ln) = (self.curr_pos, self.linenum);
        if let Some(pos) = &mut self.journal.xacts[xid].item.pos {
            pos.end_pos = curr;
            pos.end_line = ln;
        }
        self.journal.auto_xacts.push(xid);
        Ok(())
    }

    pub(super) fn period_xact_directive(&mut self, line: &str) -> Result<()> {
        let beg_pos = self.line_beg_pos;
        let mut reveal = true;
        let r = self.period_xact_body(line, &mut reveal);
        if r.is_err() && reveal {
            add_error_context("While parsing periodic transaction:");
            add_error_context(&source_context(&self.pathname, beg_pos, self.curr_pos, "> "));
        }
        r
    }

    fn period_xact_body(&mut self, line: &str, reveal: &mut bool) -> Result<()> {
        let text = skip_ws(&line[1..]);
        let period = DateInterval::parse(text)?;
        let xid = self.journal.xacts.len();
        let item = Item { pos: Some(self.position()), ..Item::default() };
        self.journal.xacts.push(Xact {
            item,
            posts: Vec::new(),
            kind: XactKind::Period(Box::new(PeriodData { period, period_string: text.to_string() })),
        });
        *reveal = false;
        let mut added = false;
        while self.peek_whitespace_line() {
            let Some(l) = self.read_line() else { break };
            let p = skip_ws(&l);
            if p.is_empty() {
                break;
            }
            if !p.starts_with(';') {
                let account = self.top_account();
                let pid = self.parse_post(&l, account, None, false)?;
                self.journal.xacts[xid].posts.push(pid);
                added = true;
            }
        }
        if added {
            *reveal = true;
            if self.journal.finalize(xid)? {
                self.journal.extend_xact(xid)?;
                self.journal.period_xacts.push(xid);
                let (curr, ln) = (self.curr_pos, self.linenum);
                if let Some(pos) = &mut self.journal.xacts[xid].item.pos {
                    pos.end_pos = curr;
                    pos.end_line = ln;
                }
            } else {
                return Err(Error::new("Period transaction failed to balance"));
            }
        }
        Ok(())
    }
}
