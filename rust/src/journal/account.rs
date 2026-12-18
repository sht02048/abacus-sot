use std::collections::BTreeMap;

use super::item::Metadata;
use super::{AccountId, PostId};

pub const ACCOUNT_NORMAL: u32 = 0x00;
pub const ACCOUNT_KNOWN: u32 = 0x01;
pub const ACCOUNT_TEMP: u32 = 0x02;
pub const ACCOUNT_GENERATED: u32 = 0x04;

#[derive(Clone, Debug, Default)]
pub struct Account {
    pub parent: Option<AccountId>,
    pub name: String,
    pub fullname: String,
    pub note: Option<String>,
    pub depth: usize,
    pub flags: u32,
    /// Children keyed by their own (first-segment) name, in byte order.
    pub children: BTreeMap<String, AccountId>,
    /// Finalized postings in journal order.
    pub posts: Vec<PostId>,
    pub deferred_posts: Vec<(String, Vec<PostId>)>,
    pub value_expr: Option<String>,
    pub metadata: Option<Metadata>,
}

impl Account {
    pub fn has_flags(&self, f: u32) -> bool {
        self.flags & f == f
    }

    pub fn add_flags(&mut self, f: u32) {
        self.flags |= f;
    }
}
