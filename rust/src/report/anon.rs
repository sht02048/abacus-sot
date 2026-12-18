//! `anonymize_posts` (`--anon`): payees and account names become 8-digit hex hashes,
//! commodities become `A`, `B`, ..., notes and codes are dropped.
//!
//! The original salts its SHA-1 hashes with a time-seeded random number, so its labels
//! differ on every run; only their shape (8 hex digits, stable within one run) is kept.

use std::collections::HashMap;

use crate::amount::Amount;
use crate::commodity::Commodity;
use crate::error::Result;
use crate::journal::item::ITEM_TEMP;
use crate::journal::post::POST_ANONYMIZED;
use crate::journal::xact::XactKind;
use crate::journal::{AccountId, PostId, XactId};
use crate::pool;

use super::chain::{Ctx, Handler, PostHandler};
use super::transfer::temp_account_from_path;

pub struct AnonymizePosts {
    comms: HashMap<Commodity, usize>,
    account_hashes: HashMap<AccountId, String>,
    last_xact: Option<XactId>,
    current: Option<XactId>,
    counter: u64,
    next: Handler,
}

impl AnonymizePosts {
    pub fn new(next: Handler) -> AnonymizePosts {
        AnonymizePosts {
            comms: HashMap::new(),
            account_hashes: HashMap::new(),
            last_xact: None,
            current: None,
            counter: 0,
            next,
        }
    }

    /// Eight hex digits of a 64-bit FNV-1a hash over a running counter and `text`.
    fn hash(&mut self, text: &str) -> String {
        self.counter += 1;
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in self.counter.to_le_bytes().iter().chain(text.as_bytes()) {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        format!("{:08x}", (h >> 32) as u32)
    }

    /// The label commodity for `amt`'s base commodity, created on first use with the
    /// original's flags and precision.
    fn label_for(&mut self, comm: &Commodity) -> Commodity {
        let base = comm.referent();
        let next_id = self.comms.len();
        let (id, newly_added) = match self.comms.get(&base) {
            Some(&id) => (id, false),
            None => {
                self.comms.insert(base.clone(), next_id);
                (next_id, true)
            }
        };
        let mut n = id;
        let mut label = String::new();
        loop {
            label.push((b'A' + (n % 26) as u8) as char);
            n /= 26;
            if n == 0 {
                break;
            }
        }
        let labeled = pool::find_or_create(&label);
        if newly_added {
            labeled.drop_flags(labeled.flags());
            labeled.add_flags(base.flags());
            labeled.set_precision(base.precision());
        }
        labeled
    }

    fn render(&mut self, amt: &Amount) -> Amount {
        amt.with_commodity(Some(self.label_for(&amt.commodity_or_null())))
    }

    /// The posting amount relabeled; a lot keeps its annotation without the tag and with
    /// its price relabeled.
    fn render_amount(&mut self, amt: &Amount) -> Amount {
        let comm = amt.commodity_or_null();
        let label = self.label_for(&comm);
        match comm.annotation() {
            Some(ann) => {
                let mut details = ann.clone();
                details.tag = None;
                if let Some(p) = &ann.price {
                    details.price = Some(self.render(p));
                }
                amt.with_commodity(Some(pool::find_or_create_annotated(&label, &details)))
            }
            None => amt.with_commodity(Some(label)),
        }
    }
}

impl PostHandler for AnonymizePosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let orig_xact = cx.journal.posts[post].xact.expect("posting in a transaction");
        if self.last_xact != Some(orig_xact) || self.current.is_none() {
            let mut xact = cx.journal.xacts[orig_xact].clone();
            xact.posts.clear();
            xact.item.flags |= ITEM_TEMP;
            xact.item.note = None;
            let payee = cx.journal.xacts[orig_xact].payee().to_string();
            if let XactKind::Plain { payee: p, .. } = &mut xact.kind {
                *p = self.hash(&payee);
            }
            let xid = cx.journal.xacts.len();
            cx.journal.xacts.push(xact);
            self.current = Some(xid);
            self.last_xact = Some(orig_xact);
        }
        let xid = self.current.expect("set above");
        if let XactKind::Plain { code, .. } = &mut cx.journal.xacts[xid].kind {
            *code = None;
        }

        let mut names = Vec::new();
        let mut acct = Some(cx.journal.posts[post].account);
        while let Some(a) = acct {
            if cx.journal.accounts[a].parent.is_none() {
                break;
            }
            let hashed = match self.account_hashes.get(&a) {
                Some(h) => h.clone(),
                None => {
                    let full = cx.journal.fullname(a).to_string();
                    let h = self.hash(&full);
                    self.account_hashes.insert(a, h.clone());
                    h
                }
            };
            names.push(hashed);
            acct = cx.journal.accounts[a].parent;
        }
        names.reverse();
        let account = temp_account_from_path(cx, &names.join(":"))?;

        let mut temp = cx.journal.posts[post].clone();
        temp.xact = Some(xid);
        temp.account = account;
        temp.item.flags |= ITEM_TEMP | POST_ANONYMIZED;
        temp.item.note = None;
        temp.amount = temp.amount.as_ref().map(|a| self.render_amount(a));
        temp.cost = temp.cost.as_ref().map(|a| self.render(a));
        temp.assigned_amount = temp.assigned_amount.as_ref().map(|a| self.render(a));
        let tid = cx.journal.posts.len();
        cx.journal.posts.push(temp);
        cx.journal.xacts[xid].posts.push(tid);
        cx.journal.accounts[account].posts.push(tid);
        self.next.handle(cx, tid)
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        self.next.flush(cx)
    }
}
