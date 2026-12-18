//! `--lot-matching fifo|lifo`: a sale of an unannotated commodity is split across the
//! account's lots held before this transaction (`xact_t::finalize` phase 5).

use std::cmp::Ordering;

use crate::amount::Amount;
use crate::annotate::KeepDetails;
use crate::commodity::{self, Commodity};
use crate::datetime::Date;
use crate::error::Result;

use super::item::ITEM_GENERATED;
use super::post::POST_CALCULATED;
use super::{Journal, Post, PostId, XactId};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LotPolicy {
    #[default]
    None,
    Fifo,
    Lifo,
}

struct Lot {
    commodity: Commodity,
    quantity: Amount,
    date: Date,
}

fn add_holding(holdings: &mut Vec<(Commodity, Amount)>, amount: &Amount) -> Result<()> {
    let comm = amount.commodity().expect("annotated amount").clone();
    match holdings.iter_mut().find(|(c, _)| *c == comm) {
        Some((_, q)) => *q = q.plus(amount)?,
        None => holdings.push((comm, amount.clone())),
    }
    Ok(())
}

fn is_lot_of(amount: Option<&Amount>, base_symbol: &str) -> bool {
    amount.is_some_and(|a| a.has_annotation() && a.commodity().is_some_and(|c| c.base_symbol() == base_symbol))
}

impl Journal {
    pub(super) fn match_lots(&mut self, xid: XactId) -> Result<()> {
        let fifo = match self.lot_matching {
            LotPolicy::None => return Ok(()),
            LotPolicy::Fifo => true,
            LotPolicy::Lifo => false,
        };
        let mut copy = self.xacts[xid].posts.clone();
        let mut idx = 0;
        while idx < copy.len() {
            let pid = copy[idx];
            idx += 1;
            let Some(amount) = self.posts[pid].amount.clone() else { continue };
            let Some(comm) = amount.commodity().cloned() else { continue };
            if amount.sign() >= 0 || amount.has_annotation() || !comm.has_flags(commodity::SAW_ANNOTATED) {
                continue;
            }
            let base_symbol = comm.base_symbol().to_string();
            let account = self.posts[pid].account;

            let mut holdings: Vec<(Commodity, Amount)> = Vec::new();
            for &prior in &self.accounts[account].posts {
                if let Some(a) = self.posts[prior].amount.as_ref().filter(|a| is_lot_of(Some(a), &base_symbol)) {
                    add_holding(&mut holdings, a)?;
                }
            }
            for &earlier in &copy[..idx - 1] {
                if let Some(a) = self.posts[earlier].amount.as_ref().filter(|a| is_lot_of(Some(a), &base_symbol)) {
                    add_holding(&mut holdings, a)?;
                }
            }
            // The original keys holdings by commodity address; creation order stands in.
            holdings.sort_by_key(|(c, _)| c.id());

            let mut lots = Vec::new();
            for (c, qty) in holdings {
                if qty.sign() <= 0 || !c.has_annotation() {
                    continue;
                }
                let date = match c.annotation().and_then(|a| a.date) {
                    Some(d) => Some(d),
                    None => self.accounts[account]
                        .posts
                        .iter()
                        .filter(|&&p| self.posts[p].amount.as_ref().and_then(|a| a.commodity()) == Some(&c))
                        .map(|&p| self.post_primary_date(p))
                        .min(),
                };
                if let Some(date) = date {
                    let quantity = qty.strip_annotations(&KeepDetails::default());
                    lots.push(Lot { commodity: c, quantity, date });
                }
            }
            if lots.is_empty() {
                continue;
            }
            if fifo {
                lots.sort_by(|a, b| a.date.cmp(&b.date));
            } else {
                lots.sort_by(|a, b| b.date.cmp(&a.date));
            }

            let total_sale = amount.abs();
            let original_cost = self.posts[pid].cost.clone();
            let mut remaining = total_sale.clone();
            let mut first_consumed: Option<Amount> = None;
            for lot in &lots {
                if remaining.is_zero() {
                    break;
                }
                let consumed = if remaining.compare(&lot.quantity)? != Ordering::Greater {
                    remaining.clone()
                } else {
                    lot.quantity.clone()
                };
                let sale = consumed.negated().with_commodity(Some(lot.commodity.clone()));
                if first_consumed.is_none() {
                    self.posts[pid].amount = Some(sale);
                    first_consumed = Some(consumed.clone());
                } else {
                    let share = match &original_cost {
                        Some(cost) => Some(cost.times(&consumed.divided_by(&total_sale)?)),
                        None => None,
                    };
                    copy.push(self.add_split(xid, pid, sale, share));
                }
                remaining = remaining.minus(&consumed)?;
            }
            if let (Some(first), Some(cost)) = (&first_consumed, &original_cost) {
                if *first != total_sale {
                    self.posts[pid].cost = Some(cost.times(&first.divided_by(&total_sale)?));
                }
            }
            if !remaining.is_zero() && first_consumed.is_some() {
                let rest = remaining.negated().with_commodity(Some(comm.referent()));
                let share = match &original_cost {
                    Some(cost) => Some(cost.times(&remaining.divided_by(&total_sale)?)),
                    None => None,
                };
                copy.push(self.add_split(xid, pid, rest, share));
            }
        }
        Ok(())
    }

    fn add_split(&mut self, xid: XactId, from: PostId, amount: Amount, cost: Option<Amount>) -> PostId {
        let mut split = Post::new(self.posts[from].account);
        split.amount = Some(amount);
        split.item.state = self.posts[from].item.state;
        split.item.flags |= ITEM_GENERATED | POST_CALCULATED;
        split.cost = cost;
        split.xact = Some(xid);
        let id = self.posts.len();
        self.posts.push(split);
        self.xacts[xid].posts.push(id);
        id
    }
}
