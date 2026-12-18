use crate::amount::{Amount, PRINT_RIGHT_JUSTIFY};
use crate::annotate::{Annotation, PRICE_FIXATED, PRICE_NOT_PER_UNIT};
use crate::commodity::{self, Commodity};
use crate::datetime::DateTime;
use crate::error::{add_error_context, Error, Result};
use crate::pool;
use crate::value::{add_or_set, Value};

use super::item::{ITEM_GENERATED, ITEM_INFERRED};
use super::post::*;
use super::xact::item_context;
use super::{CheckingStyle, Journal, Post, PostId, XactId};

fn account_ends_with_special_char(name: &str) -> bool {
    match name.as_bytes().last() {
        Some(c) => c.is_ascii_digit() || matches!(c, b')' | b'}' | b']'),
        None => false,
    }
}

fn balance_term(p: &Amount) -> Amount {
    if p.keep_precision() {
        p.rounded().reduced()
    } else {
        p.reduced()
    }
}

pub fn value_context(v: &Value) -> String {
    v.print(20, 20, PRINT_RIGHT_JUSTIFY)
}

impl Journal {
    fn set_cost_prec_if_needed(&self, xid: XactId, amt: &mut Amount) {
        let Some(comm) = amt.commodity().cloned() else { return };
        for &pid in &self.xacts[xid].posts {
            let post = &self.posts[pid];
            let (Some(cost), Some(pamt)) = (&post.cost, &post.amount) else { continue };
            if cost.commodity() == Some(&comm.referent()) {
                let cost_prec = cost.precision();
                let amt_prec = pamt.precision();
                let price_prec = if cost_prec > amt_prec { cost_prec - amt_prec } else { cost_prec };
                if price_prec > comm.precision() {
                    if *amt != amt.roundto(price_prec as i32) {
                        continue;
                    }
                    if *amt != amt.truncated() {
                        amt.set_cost_precision(price_prec);
                    }
                    return;
                }
            }
        }
    }

    fn add_balancing_post(&mut self, xid: XactId, null_post: PostId, first: &mut bool, amount: &Amount) {
        let mut neg = amount.negated();
        self.set_cost_prec_if_needed(xid, &mut neg);
        if *first {
            let p = &mut self.posts[null_post];
            p.amount = Some(neg);
            p.item.add_flags(POST_CALCULATED);
            *first = false;
        } else {
            let src = self.posts[null_post].clone();
            let mut p = Post::new(src.account);
            p.amount = Some(neg);
            p.copy_details(&src);
            p.item.flags = src.item.flags | ITEM_GENERATED | POST_CALCULATED;
            p.xact = src.xact;
            let id = self.posts.len();
            self.posts.push(p);
            self.xacts[xid].posts.push(id);
        }
    }

    fn fill_null_post(&mut self, xid: XactId, null_post: PostId, balance: &Value) -> Result<()> {
        let mut first = true;
        match balance {
            Value::Balance(b) => {
                let amounts: Vec<Amount> = b.sorted_amounts().into_iter().cloned().collect();
                for a in amounts {
                    self.add_balancing_post(xid, null_post, &mut first, &a);
                }
            }
            Value::Amount(a) => self.add_balancing_post(xid, null_post, &mut first, a),
            Value::Integer(_) => {
                let a = balance.to_amount()?;
                self.add_balancing_post(xid, null_post, &mut first, &a)
            }
            Value::Null => {}
            other => {
                if !other.is_realzero() {
                    return Err(Error::new("Transaction does not balance"));
                }
            }
        }
        Ok(())
    }

    fn unbalanced_error(&self, xid: XactId, balance: &Value) -> Result<Error> {
        add_error_context(&item_context(&self.xacts[xid].item, "While balancing transaction"));
        add_error_context("Unbalanced remainder is:");
        add_error_context(&value_context(balance));
        add_error_context("Amount to balance against:");
        add_error_context(&value_context(&self.magnitude(xid)?));
        Ok(Error::new("Transaction does not balance"))
    }

    fn widen_cost_precisions(&self, xid: XactId) -> Vec<(Commodity, u16)> {
        let mut saved: Vec<(Commodity, u16)> = Vec::new();
        for &pid in &self.xacts[xid].posts {
            let post = &self.posts[pid];
            if let Some(cost) = &post.cost {
                if post.has_flags(POST_COST_CALCULATED) {
                    continue;
                }
                if let Some(c) = cost.commodity() {
                    if c.precision() == 0 && cost.precision() > 0 && !saved.iter().any(|(s, _)| s == c) {
                        saved.push((c.clone(), 0));
                        c.set_precision(cost.precision());
                    }
                }
            }
        }
        saved
    }

    /// Infers null amounts and costs, then checks the real and `[virtual]` groups each
    /// balance. Returns false when every amount is null (the transaction is dropped).
    pub fn finalize(&mut self, xid: XactId) -> Result<bool> {
        let mut balance = Value::Null;
        let mut virtual_balance = Value::Null;
        let mut null_post: Option<PostId> = None;
        let mut virtual_null_post: Option<PostId> = None;

        let posts = self.xacts[xid].posts.clone();
        for &pid in &posts {
            let post = &self.posts[pid];
            if !post.must_balance() {
                continue;
            }
            let is_virtual = post.has_flags(POST_VIRTUAL);
            let p = post.cost.as_ref().or(post.amount.as_ref());
            if let Some(p) = p {
                let term = balance_term(p);
                add_or_set(if is_virtual { &mut virtual_balance } else { &mut balance }, &term)?;
            } else {
                let cur_null = if is_virtual { &mut virtual_null_post } else { &mut null_post };
                if let Some(other) = *cur_null {
                    let mine = self.fullname(post.account).to_string();
                    let theirs = self.fullname(self.posts[other].account).to_string();
                    let bad = account_ends_with_special_char(&mine);
                    if bad || account_ends_with_special_char(&theirs) {
                        return Err(Error::new(format!(
                            "Posting with null amount's account may be misspelled:\n  \"{}\"",
                            if bad { mine } else { theirs }
                        )));
                    }
                    return Err(Error::new("Only one posting with null amount allowed per transaction"));
                }
                *cur_null = Some(pid);
            }
        }

        if let Some(bucket) = self.bucket {
            if posts.len() == 1 && !balance.is_null() {
                let mut p = Post::new(bucket);
                p.item.add_flags(ITEM_INFERRED);
                p.item.state = self.posts[posts[0]].item.state;
                p.xact = self.posts[posts[0]].xact;
                let id = self.posts.len();
                self.posts.push(p);
                self.xacts[xid].posts.push(id);
                null_post = Some(id);
            }
        }

        if null_post.is_none() {
            if let Value::Balance(bal) = &balance {
                if bal.len() == 2 {
                    self.infer_two_commodity_cost(xid, &mut balance)?;
                }
            }
        }

        if null_post.is_none() {
            if let Value::Balance(bal) = &balance {
                if bal.len() >= 2 {
                    self.apply_fixated_costs(xid, &mut balance)?;
                }
            }
        }

        if self.xacts[xid].item.date.is_some() {
            self.match_lots(xid)?;
            self.exchange_costs(xid, &mut balance)?;
        }

        if let Some(np) = null_post {
            let b = std::mem::take(&mut balance);
            self.fill_null_post(xid, np, &b)?;
        }
        if let Some(np) = virtual_null_post {
            let b = std::mem::take(&mut virtual_balance);
            self.fill_null_post(xid, np, &b)?;
        }

        let saved = self.widen_cost_precisions(xid);
        let restore = |saved: &Vec<(Commodity, u16)>| {
            for (c, p) in saved {
                c.set_precision(*p);
            }
        };
        if !balance.is_null() && !balance.is_zero() {
            let mut balanced = false;
            let mut rounding_adj = Value::Null;
            for &pid in &self.xacts[xid].posts {
                let post = &self.posts[pid];
                if !post.must_balance() || post.has_flags(POST_VIRTUAL) {
                    continue;
                }
                let Some(cost) = &post.cost else { continue };
                if !cost.keep_precision() || post.item.has_any(POST_COST_IN_FULL | POST_COST_CALCULATED) {
                    continue;
                }
                let exact = cost.rounded();
                let amt_prec = post.amount.as_ref().map(|a| a.precision() as i32).unwrap_or(0);
                let price_prec = exact.precision() as i32 - amt_prec;
                if price_prec > 0 && exact.precision() as i32 > price_prec {
                    let adj = exact.roundto(price_prec).minus(&exact)?.reduced();
                    add_or_set(&mut rounding_adj, &adj)?;
                }
            }
            if !rounding_adj.is_null() {
                let test = balance.add(&rounding_adj)?;
                if test.is_null() || test.is_zero() {
                    balanced = true;
                }
            }
            if !balanced && self.checking_style == CheckingStyle::Permissive {
                for &pid in &self.xacts[xid].posts.clone() {
                    let post = &self.posts[pid];
                    if post.has_flags(POST_CALCULATED)
                        && post.assigned_amount.is_some()
                        && post.must_balance()
                        && !post.has_flags(POST_VIRTUAL)
                    {
                        let delta = match &balance {
                            Value::Amount(a) => a.clone(),
                            Value::Integer(_) => balance.to_amount()?,
                            _ => break,
                        };
                        if let Some(a) = &mut self.posts[pid].amount {
                            a.sub(&delta)?;
                        }
                        balance = Value::Null;
                        balanced = true;
                        break;
                    }
                }
            }
            if !balanced {
                restore(&saved);
                return Err(self.unbalanced_error(xid, &balance)?);
            }
        }
        restore(&saved);

        if !virtual_balance.is_null() && !virtual_balance.is_zero() {
            return Err(self.unbalanced_error(xid, &virtual_balance)?);
        }

        if self.xacts[xid].is_plain() {
            let mut all_null = true;
            let mut some_null = false;
            let posts = self.xacts[xid].posts.clone();
            for &pid in &posts {
                match &mut self.posts[pid].amount {
                    Some(a) => {
                        all_null = false;
                        a.in_place_reduce();
                    }
                    None => some_null = true,
                }
            }
            if all_null {
                return Ok(false);
            }
            for &pid in &posts {
                let acct = self.posts[pid].account;
                if self.posts[pid].has_flags(POST_DEFERRED) {
                    if self.posts[pid].amount.is_some() {
                        let key = xid.to_string();
                        let a = &mut self.accounts[acct];
                        match a.deferred_posts.iter_mut().find(|(k, _)| *k == key) {
                            Some((_, v)) => v.push(pid),
                            None => a.deferred_posts.push((key, vec![pid])),
                        }
                    }
                } else {
                    self.accounts[acct].posts.push(pid);
                }
            }
            if some_null {
                return Err(Error::new("There cannot be null amounts after balancing a transaction"));
            }
        }
        Ok(true)
    }

    fn infer_two_commodity_cost(&mut self, xid: XactId, balance: &mut Value) -> Result<()> {
        let mut saw_cost = false;
        let mut top_post: Option<PostId> = None;
        for &pid in &self.xacts[xid].posts {
            let post = &self.posts[pid];
            if let Some(a) = &post.amount {
                if post.must_balance() {
                    if a.has_annotation() || top_post.is_none() {
                        top_post = Some(pid);
                    }
                }
            }
            if post.cost.is_some() && !post.has_flags(POST_COST_CALCULATED) {
                saw_cost = true;
                break;
            }
        }
        let Some(top) = top_post else { return Ok(()) };
        if saw_cost {
            return Ok(());
        }
        let top_amt = self.posts[top].amount.clone().unwrap();
        if top_amt.annotation().is_some_and(|a| a.price.is_some() && a.has_flags(PRICE_FIXATED)) {
            return Ok(());
        }
        let (mut x, mut y) = {
            let Value::Balance(bal) = &*balance else { return Ok(()) };
            let mut it = bal.amounts();
            (it.next().unwrap().clone(), it.next().unwrap().clone())
        };
        if x.is_realzero() || y.is_realzero() {
            return Ok(());
        }
        if x.commodity() != top_amt.commodity() {
            std::mem::swap(&mut x, &mut y);
        }
        let primary = |a: &Amount| a.commodity().is_some_and(|c| c.referent().has_flags(commodity::PRIMARY));
        if primary(&x) && !primary(&y) {
            std::mem::swap(&mut x, &mut y);
        }
        let lot_price = |a: &Amount| a.annotation().is_some_and(|an| an.price.is_some());
        let same_base = x.commodity().map(|c| c.referent()) == y.commodity().map(|c| c.referent());
        if same_base && lot_price(&x) && !lot_price(&y) {
            return Ok(());
        }
        let comm = x.commodity().cloned();
        let per_unit_cost = y.divided_by(&x)?.abs().unrounded();
        for pid in self.xacts[xid].posts.clone() {
            let post = &self.posts[pid];
            let Some(a) = &post.amount else { continue };
            let amt = a.reduced();
            if post.must_balance() && amt.commodity() == comm.as_ref() {
                *balance = balance.sub(&Value::Amount(amt.clone()))?;
                let cost = per_unit_cost.times(&amt);
                let p = &mut self.posts[pid];
                p.cost = Some(cost.clone());
                p.item.add_flags(POST_COST_CALCULATED);
                *balance = balance.add(&Value::Amount(cost))?;
            }
        }
        Ok(())
    }

    fn apply_fixated_costs(&mut self, xid: XactId, balance: &mut Value) -> Result<()> {
        let mut recompute = false;
        for pid in self.xacts[xid].posts.clone() {
            let post = &self.posts[pid];
            if post.cost.is_some() || !post.must_balance() {
                continue;
            }
            let Some(amt) = post.amount.clone() else { continue };
            let Some(ann) = amt.annotation() else { continue };
            let Some(price) = ann.price.clone() else { continue };
            if !ann.has_flags(PRICE_FIXATED) {
                continue;
            }
            let mut cost = price.unrounded();
            if ann.has_flags(PRICE_NOT_PER_UNIT) {
                if amt.sign() < 0 {
                    cost.negate();
                }
            } else {
                let cc = cost.commodity().cloned();
                cost.mul(&amt);
                cost.set_commodity(cc);
            }
            let p = &mut self.posts[pid];
            p.cost = Some(cost);
            p.item.add_flags(POST_COST_CALCULATED | POST_COST_FIXATED);
            recompute = true;
        }
        if recompute {
            *balance = Value::Null;
            for &pid in &self.xacts[xid].posts {
                let post = &self.posts[pid];
                if !post.must_balance() || post.has_flags(POST_VIRTUAL) {
                    continue;
                }
                if let Some(p) = post.cost.as_ref().or(post.amount.as_ref()) {
                    add_or_set(balance, &balance_term(p))?;
                }
            }
        }
        Ok(())
    }

    fn exchange_costs(&mut self, xid: XactId, balance: &mut Value) -> Result<()> {
        for pid in self.xacts[xid].posts.clone() {
            let Some(cost) = self.posts[pid].cost.clone() else { continue };
            let amount = self.posts[pid].amount.clone().unwrap_or_else(Amount::zero);
            if amount.commodity() == cost.commodity() {
                return Err(Error::new("A posting's cost must be of a different commodity than its amount"));
            }
            let flags = self.posts[pid].item.flags;
            let lot_date = if flags & POST_AMOUNT_USER_DATE != 0 { amount.annotation().and_then(|a| a.date) } else { None };
            let moment = DateTime::from_date(self.post_date(pid));
            let breakdown = pool::exchange(&amount, &cost, false, flags & POST_COST_VIRTUAL == 0, Some(moment), None, lot_date)?;
            let must_balance = self.posts[pid].must_balance();

            if let Some(ann_price) = amount.annotation().and_then(|a| a.price.clone()) {
                if breakdown.basis_cost.commodity() == breakdown.final_cost.commodity() {
                    let mut gain_loss = breakdown.basis_cost.minus(&breakdown.final_cost)?;
                    if gain_loss.is_nonzero() {
                        if let Some(c) = gain_loss.commodity() {
                            let places = c.precision() as i32 + amount.precision() as i32;
                            gain_loss.in_place_roundto(places);
                        }
                        gain_loss.in_place_round();
                        if must_balance {
                            add_or_set(balance, &gain_loss.reduced())?;
                        }
                        if let Some(c) = &mut self.posts[pid].cost {
                            c.add(&gain_loss)?;
                        }
                    }
                } else if let Some(cost_price) = cost.annotation().and_then(|a| a.price.clone()) {
                    let from_cost = breakdown.basis_cost.clone();
                    if from_cost.commodity() == cost_price.commodity() {
                        let to_cost = cost_price.times(&cost);
                        let mut gain_loss = from_cost.minus(&to_cost)?;
                        if let Some(c) = gain_loss.commodity() {
                            let places = c.precision() as i32 + amount.precision() as i32;
                            gain_loss.in_place_roundto(places);
                        }
                        gain_loss.in_place_round();
                        if gain_loss.is_nonzero() && must_balance {
                            add_or_set(balance, &gain_loss.reduced())?;
                        }
                        self.posts[pid].cost = Some(to_cost.plus(&gain_loss)?);
                    }
                } else if flags & POST_COST_CALCULATED != 0
                    && flags & POST_COST_VIRTUAL == 0
                    && !amount.annotation().is_some_and(|a| a.has_flags(PRICE_FIXATED))
                {
                    if let Some(c) = amount.commodity() {
                        pool::exchange_price(c, &ann_price, moment);
                    }
                }
            } else {
                let new_amount = match breakdown.amount.annotation() {
                    Some(ba) => {
                        let tag = match amount.annotation() {
                            Some(pa) => pa.tag.clone(),
                            None => ba.tag.clone(),
                        };
                        let mut details = Annotation::new(ba.price.clone(), ba.date, tag);
                        details.value_expr = ba.value_expr.clone();
                        breakdown.amount.annotated(&details)
                    }
                    None => breakdown.amount.clone(),
                };
                let p = &mut self.posts[pid];
                p.amount = Some(new_amount);
                p.item.drop_flags(POST_AMOUNT_USER_ANNOTATED);
            }

            let p = &self.posts[pid];
            if p.has_flags(POST_COST_FIXATED) {
                if let Some(ann) = p.amount.as_ref().and_then(|a| a.annotation()) {
                    if ann.price.is_some() {
                        ann.add_flags(PRICE_FIXATED);
                    }
                }
            }
        }
        Ok(())
    }

    /// Re-checks the balance after automated postings were added.
    pub fn verify(&mut self, xid: XactId) -> Result<()> {
        let mut balance = Value::Null;
        for &pid in &self.xacts[xid].posts {
            let post = &self.posts[pid];
            if !post.must_balance() {
                continue;
            }
            if let Some(p) = post.cost.as_ref().or(post.amount.as_ref()) {
                add_or_set(&mut balance, &balance_term(p))?;
            }
        }
        for &pid in &self.xacts[xid].posts {
            let post = &self.posts[pid];
            if let Some(cost) = &post.cost {
                if post.amount.as_ref().and_then(|a| a.commodity()) == cost.commodity() {
                    return Err(Error::new("A posting's cost must be of a different commodity than its amount"));
                }
            }
        }
        let saved = self.widen_cost_precisions(xid);
        let unbalanced = !balance.is_null() && !balance.is_zero();
        for (c, p) in &saved {
            c.set_precision(*p);
        }
        if unbalanced {
            return Err(self.unbalanced_error(xid, &balance)?);
        }
        Ok(())
    }
}
