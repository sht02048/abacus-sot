use crate::amount::Amount;
use crate::datetime::{current_date, Date};
use crate::expr::Expr;

use super::item::{Item, State};
use super::{AccountId, Journal, PostId, XactId};

pub const POST_VIRTUAL: u32 = 0x0010;
pub const POST_MUST_BALANCE: u32 = 0x0020;
pub const POST_CALCULATED: u32 = 0x0040;
pub const POST_COST_CALCULATED: u32 = 0x0080;
pub const POST_COST_IN_FULL: u32 = 0x0100;
pub const POST_COST_FIXATED: u32 = 0x0200;
pub const POST_COST_VIRTUAL: u32 = 0x0400;
pub const POST_ANONYMIZED: u32 = 0x0800;
pub const POST_DEFERRED: u32 = 0x1000;
pub const POST_IS_TIMELOG: u32 = 0x2000;
pub const POST_AMOUNT_USER_ANNOTATED: u32 = 0x4000;
pub const POST_AMOUNT_USER_DATE: u32 = 0x8000;

#[derive(Clone, Debug, Default)]
pub struct Post {
    pub item: Item,
    pub xact: Option<XactId>,
    pub account: AccountId,
    /// `None` is the original's null amount (to be inferred).
    pub amount: Option<Amount>,
    pub amount_expr: Option<Expr>,
    pub cost: Option<Amount>,
    pub given_cost: Option<Amount>,
    pub assigned_amount: Option<Amount>,
    pub payee: Option<String>,
}

impl Post {
    pub fn new(account: AccountId) -> Post {
        Post { account, ..Post::default() }
    }

    pub fn has_flags(&self, f: u32) -> bool {
        self.item.has_flags(f)
    }

    pub fn must_balance(&self) -> bool {
        !(self.item.has_flags(POST_VIRTUAL) || self.item.has_flags(POST_IS_TIMELOG)) || self.item.has_flags(POST_MUST_BALANCE)
    }

    /// Copies the details a template posting carries (state, flags, note, tags, position).
    pub fn copy_details(&mut self, other: &Post) {
        self.item.flags = other.item.flags;
        self.item.state = other.item.state;
        self.item.date = other.item.date;
        self.item.date_aux = other.item.date_aux;
        self.item.note = other.item.note.clone();
        self.item.metadata = other.item.metadata.clone();
        self.item.pos = other.item.pos.clone();
    }
}

impl Journal {
    pub fn post(&self, id: PostId) -> &Post {
        &self.posts[id]
    }

    pub fn post_mut(&mut self, id: PostId) -> &mut Post {
        &mut self.posts[id]
    }

    pub fn post_primary_date(&self, id: PostId) -> Date {
        let p = &self.posts[id];
        match p.item.date {
            Some(d) => d,
            None => match p.xact {
                Some(x) => self.xacts[x].item.date.unwrap_or_else(current_date),
                None => current_date(),
            },
        }
    }

    pub fn post_aux_date(&self, id: PostId) -> Option<Date> {
        let p = &self.posts[id];
        p.item.date_aux.or_else(|| p.xact.and_then(|x| self.xacts[x].item.date_aux))
    }

    pub fn post_date(&self, id: PostId) -> Date {
        if self.use_aux_date {
            if let Some(d) = self.post_aux_date(id) {
                return d;
            }
        }
        self.post_primary_date(id)
    }

    pub fn post_state(&self, id: PostId) -> State {
        self.posts[id].item.state
    }

    pub fn post_payee(&self, id: PostId) -> String {
        let p = &self.posts[id];
        if let Some(payee) = &p.payee {
            return payee.clone();
        }
        p.xact.map(|x| self.xacts[x].payee().to_string()).unwrap_or_default()
    }
}
