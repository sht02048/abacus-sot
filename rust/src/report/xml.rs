//! `xml`: commodities, the visited account tree and the transactions as one XML
//! document (`format_ptree` and the `put_*` serializers).
//!
//! The original's account `id`/`ref` are pointer addresses and balance members come in
//! hash order; here ids are account indexes and balances list newest commodities first.

use std::collections::{BTreeMap, HashSet};

use crate::amount::Amount;
use crate::balance::Balance;
use crate::commodity::{Commodity, STYLE_DECIMAL_COMMA, STYLE_SEPARATED, STYLE_SUFFIXED, STYLE_THOUSANDS};
use crate::error::Result;
use crate::journal::item::{Item, State, ITEM_GENERATED};
use crate::journal::post::{POST_CALCULATED, POST_VIRTUAL};
use crate::journal::{AccountId, PostId, XactId};
use crate::value::Value;

use super::chain::{Ctx, PostHandler};
use super::{ACCOUNT_EXT_VISITED, POST_EXT_COMPOUND, POST_EXT_VISITED};

#[derive(Default)]
struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    text: String,
    children: Vec<Node>,
}

impl Node {
    fn new(name: &str) -> Node {
        Node { name: name.to_string(), ..Node::default() }
    }

    fn text(name: &str, text: &str) -> Node {
        Node { name: name.to_string(), text: text.to_string(), ..Node::default() }
    }

    fn attr(mut self, k: &str, v: &str) -> Node {
        self.attrs.push((k.to_string(), v.to_string()));
        self
    }

    fn child(&mut self, n: Node) -> &mut Node {
        self.children.push(n);
        self.children.last_mut().expect("just pushed")
    }

    fn write(&self, indent: usize, out: &mut String) {
        out.push_str(&" ".repeat(indent));
        out.push('<');
        out.push_str(&self.name);
        for (k, v) in &self.attrs {
            out.push_str(&format!(" {}=\"{}\"", k, encode(v)));
        }
        if self.children.is_empty() {
            if self.text.is_empty() {
                out.push_str("/>\n");
            } else {
                out.push_str(&format!(">{}</{}>\n", encode(&self.text), self.name));
            }
            return;
        }
        out.push_str(">\n");
        for c in &self.children {
            c.write(indent + 2, out);
        }
        out.push_str(&format!("{}</{}>\n", " ".repeat(indent), self.name));
    }
}

fn encode(s: &str) -> String {
    if !s.is_empty() && s.bytes().all(|b| b == b' ') {
        return format!("&#32;{}", &s[1..]);
    }
    let mut r = String::new();
    for c in s.chars() {
        match c {
            '<' => r.push_str("&lt;"),
            '>' => r.push_str("&gt;"),
            '&' => r.push_str("&amp;"),
            '"' => r.push_str("&quot;"),
            '\'' => r.push_str("&apos;"),
            c => r.push(c),
        }
    }
    r
}

fn put_commodity(comm: &Commodity, details: bool) -> Node {
    let mut flags = String::new();
    if !comm.has_flags(STYLE_SUFFIXED) {
        flags.push('P');
    }
    if comm.has_flags(STYLE_SEPARATED) {
        flags.push('S');
    }
    if comm.has_flags(STYLE_THOUSANDS) {
        flags.push('T');
    }
    if comm.has_flags(STYLE_DECIMAL_COMMA) {
        flags.push('D');
    }
    let mut n = Node::new("commodity").attr("flags", &flags);
    n.child(Node::text("symbol", comm.symbol()));
    if details {
        if let Some(ann) = comm.annotation() {
            let a = n.child(Node::new("annotation"));
            if let Some(price) = &ann.price {
                a.child(put_amount("price", price));
            }
            if let Some(d) = ann.date {
                a.child(Node::text("date", &d.written()));
            }
            if let Some(tag) = &ann.tag {
                a.child(Node::text("tag", tag));
            }
            if let Some(expr) = &ann.value_expr {
                a.child(Node::text("value_expr", expr));
            }
        }
    }
    n
}

fn put_amount(name: &str, amt: &Amount) -> Node {
    let mut n = Node::new(name);
    if let Some(c) = amt.commodity() {
        n.child(put_commodity(c, false));
    }
    n.child(Node::text("quantity", &amt.quantity_string()));
    n
}

fn put_balance(bal: &Balance) -> Node {
    let mut n = Node::new("balance");
    let amounts: Vec<&Amount> = bal.amounts().collect();
    for a in amounts.into_iter().rev() {
        n.child(put_amount("amount", a));
    }
    n
}

fn put_value(parent: &mut Node, v: &Value) {
    match v {
        Value::Null => {
            parent.child(Node::new("void"));
        }
        Value::Bool(b) => {
            parent.child(Node::text("bool", if *b { "true" } else { "false" }));
        }
        Value::Integer(_) => {
            parent.child(Node::text("int", &v.to_string()));
        }
        Value::Amount(a) => {
            parent.child(put_amount("amount", a));
        }
        Value::Balance(b) => {
            parent.child(put_balance(b));
        }
        Value::DateTime(t) => {
            parent.child(Node::text("datetime", &t.written()));
        }
        Value::Date(d) => {
            parent.child(Node::text("date", &d.written()));
        }
        Value::String(s) => {
            parent.child(Node::text("string", s));
        }
        Value::Sequence(items) => {
            let s = parent.child(Node::new("sequence"));
            for i in items {
                put_value(s, i);
            }
        }
        other => {
            parent.child(Node::text("string", &other.to_string()));
        }
    }
}

fn put_metadata(item: &Item) -> Option<Node> {
    let meta = item.metadata.as_ref()?;
    let mut n = Node::new("metadata");
    for (key, data) in meta.iter() {
        match &data.value {
            Some(v) => {
                let vt = n.child(Node::new("value").attr("key", key));
                put_value(vt, v);
            }
            None => {
                n.child(Node::text("tag", key));
            }
        }
    }
    Some(n)
}

fn state_attr(n: Node, state: State) -> Node {
    match state {
        State::Cleared => n.attr("state", "cleared"),
        State::Pending => n.attr("state", "pending"),
        State::Uncleared => n,
    }
}

fn id_of(a: AccountId) -> String {
    format!("{:016x}", a)
}

#[derive(Default)]
pub struct FormatPtree {
    commodities: BTreeMap<String, Commodity>,
    seen: HashSet<XactId>,
    transactions: Vec<XactId>,
}

impl FormatPtree {
    fn visited(cx: &Ctx, a: AccountId) -> bool {
        cx.report.account_has(a, ACCOUNT_EXT_VISITED)
            || cx.journal.accounts[a].children.values().any(|&c| Self::visited(cx, c))
    }

    fn put_account(cx: &Ctx, a: AccountId) -> Result<Node> {
        let mut n = Node::new("account");
        if !Self::visited(cx, a) {
            return Ok(n);
        }
        n = n.attr("id", &id_of(a));
        let acct = &cx.journal.accounts[a];
        n.child(Node::text("name", &acct.name));
        n.child(Node::text("fullname", cx.journal.fullname(a)));
        let amount = cx.report.account_amount(cx.journal, a)?;
        if !amount.is_null() {
            put_value(n.child(Node::new("account-amount")), &amount);
        }
        let total = cx.report.account_total(cx.journal, a)?;
        if !total.is_null() {
            put_value(n.child(Node::new("account-total")), &total);
        }
        for &c in acct.children.values() {
            n.children.push(Self::put_account(cx, c)?);
        }
        Ok(n)
    }

    fn put_xact(cx: &Ctx, x: XactId) -> Node {
        let xact = &cx.journal.xacts[x];
        let mut n = state_attr(Node::new("transaction"), xact.item.state);
        if xact.item.has_flags(ITEM_GENERATED) {
            n = n.attr("generated", "true");
        }
        if let Some(d) = xact.item.date {
            n.child(Node::text("date", &d.written()));
        }
        if let Some(d) = xact.item.date_aux {
            n.child(Node::text("aux-date", &d.written()));
        }
        if let Some(code) = xact.code() {
            n.child(Node::text("code", code));
        }
        n.child(Node::text("payee", xact.payee()));
        if let Some(note) = &xact.item.note {
            n.child(Node::text("note", note));
        }
        if let Some(m) = put_metadata(&xact.item) {
            n.children.push(m);
        }
        n
    }

    fn put_post(cx: &Ctx, p: PostId) -> Node {
        let post = &cx.journal.posts[p];
        let mut n = state_attr(Node::new("posting"), post.item.state);
        if post.has_flags(POST_VIRTUAL) {
            n = n.attr("virtual", "true");
        }
        if post.has_flags(ITEM_GENERATED) {
            n = n.attr("generated", "true");
        }
        if let Some(d) = post.item.date {
            n.child(Node::text("date", &d.written()));
        }
        if let Some(d) = post.item.date_aux {
            n.child(Node::text("aux-date", &d.written()));
        }
        if let Some(payee) = post.payee.as_deref().filter(|p| !p.is_empty()) {
            n.child(Node::text("payee", payee));
        }
        let a = n.child(Node::new("account").attr("ref", &id_of(post.account)));
        a.child(Node::text("name", cx.journal.fullname(post.account)));
        let x = cx.report.post(p);
        let pa = n.child(Node::new("post-amount"));
        if x.flags & POST_EXT_COMPOUND != 0 {
            put_value(pa, &x.compound_value);
        } else {
            pa.child(put_amount("amount", &post.amount.clone().unwrap_or_else(Amount::zero)));
        }
        if let Some(cost) = &post.cost {
            n.child(put_amount("cost", cost));
        }
        if let Some(assigned) = &post.assigned_amount {
            let name = if post.has_flags(POST_CALCULATED) { "balance-assertion" } else { "balance-assignment" };
            n.child(put_amount(name, assigned));
        }
        if let Some(note) = &post.item.note {
            n.child(Node::text("note", note));
        }
        if let Some(m) = put_metadata(&post.item) {
            n.children.push(m);
        }
        if !x.total.is_null() {
            put_value(n.child(Node::new("total")), &x.total);
        }
        n
    }
}

impl PostHandler for FormatPtree {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let comm = cx.journal.posts[post].amount.as_ref().map(|a| a.commodity_or_null()).unwrap_or_else(crate::pool::null_commodity);
        self.commodities.entry(comm.symbol().to_string()).or_insert(comm);
        let xact = cx.journal.posts[post].xact.expect("reported postings have a transaction");
        if self.seen.insert(xact) {
            self.transactions.push(xact);
        }
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        let mut root = Node::new("abacus").attr("version", "65536");
        let ct = root.child(Node::new("commodities"));
        for comm in self.commodities.values() {
            ct.child(put_commodity(comm, true));
        }
        let accounts = Self::put_account(cx, cx.journal.master)?;
        root.child(Node::new("accounts")).children.push(accounts);
        let tt = root.child(Node::new("transactions"));
        for &x in &self.transactions {
            let mut t = Self::put_xact(cx, x);
            let pt = t.child(Node::new("postings"));
            for &p in &cx.journal.xacts[x].posts {
                if cx.report.post_has(p, POST_EXT_VISITED) {
                    pt.children.push(Self::put_post(cx, p));
                }
            }
            tt.children.push(t);
        }
        cx.out.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
        root.write(0, cx.out);
        cx.out.push('\n');
        Ok(())
    }
}
