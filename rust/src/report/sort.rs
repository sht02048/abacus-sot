//! `--sort`: sort keys (`compare.cc`, `sort_value_is_less_than`) and a copy of
//! libstdc++'s `std::stable_sort`.
//!
//! Balance keys compare equal to everything, so the comparison is not a strict weak
//! ordering and the result depends on the algorithm's exact sequence of comparisons.
//! The fixtures come from a libstdc++ build, hence the copy instead of `sort_by`.

use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;

use crate::error::Result;
use crate::expr::op::{Kind, Op};
use crate::expr::{Env, Expr};
use crate::journal::{AccountId, ObjRef, PostId};
use crate::value::Value;

use super::chain::Ctx;

#[derive(Clone, Debug)]
pub struct SortValue {
    pub inverted: bool,
    pub value: Value,
}

/// `value_t::in_place_simplify`.
fn simplify(v: Value) -> Value {
    if v.is_null() {
        return v;
    }
    if v.is_realzero() {
        return Value::Integer(0);
    }
    match v {
        Value::Balance(b) if b.len() == 1 => Value::Amount(b.amounts().next().unwrap().clone()),
        other => other,
    }
}

/// `push_sort_value`: one key per element of a comma list; a leading `-` inverts it.
fn push_sort_values(out: &mut Vec<SortValue>, node: &Rc<Op>, env: &mut Env) -> Result<()> {
    if node.kind == Kind::Cons {
        let mut cur = Some(node.clone());
        while let Some(n) = cur.filter(|n| n.kind == Kind::Cons) {
            if let Some(l) = &n.left {
                push_sort_values(out, l, env)?;
            }
            cur = n.right.clone();
        }
        return Ok(());
    }
    let (inverted, leaf) = match (&node.kind, &node.left) {
        (Kind::Neg, Some(l)) => (true, l.clone()),
        _ => (false, node.clone()),
    };
    let value = Expr::from_op(Some(leaf), "").calc(env)?;
    out.push(SortValue { inverted, value: simplify(value) });
    Ok(())
}

/// `sort_value_is_less_than`.
pub fn sort_value_is_less_than(left: &[SortValue], right: &[SortValue]) -> Result<bool> {
    for (l, r) in left.iter().zip(right) {
        if matches!(l.value, Value::Balance(_)) || matches!(r.value, Value::Balance(_)) {
            continue;
        }
        if l.value.is_less_than(&r.value)? {
            return Ok(!l.inverted);
        }
        if l.value.is_greater_than(&r.value)? {
            return Ok(l.inverted);
        }
    }
    Ok(false)
}

/// `amount` read as `total`, for accounts that have children but no postings of their own.
fn amount_as_total(op: &Rc<Op>) -> Rc<Op> {
    if op.kind == Kind::Ident && op.ident == "amount" {
        return Op::ident("total");
    }
    if op.left.is_none() && op.right.is_none() {
        return op.clone();
    }
    let mut node = (**op).clone();
    node.left = op.left.as_ref().map(amount_as_total);
    node.right = op.right.as_ref().map(amount_as_total);
    Rc::new(node)
}

type KeyEval<'a, K> = dyn FnMut(K, &Rc<Op>) -> Result<Vec<SortValue>> + 'a;

/// A parsed `--sort` expression with the keys computed so far (the `*_EXT_SORT_CALC`
/// cache: each item is evaluated once, on its first comparison).
pub struct SortOrder<K> {
    op: Option<Rc<Op>>,
    cache: HashMap<K, Vec<SortValue>>,
}

impl<K: Copy + Eq + Hash> SortOrder<K> {
    pub fn new(text: &str) -> Result<SortOrder<K>> {
        Ok(SortOrder { op: Expr::parse(text)?.op(), cache: HashMap::new() })
    }

    fn keys(&mut self, item: K, eval: &mut dyn FnMut(&Rc<Op>) -> Result<Vec<SortValue>>) -> Result<()> {
        if !self.cache.contains_key(&item) {
            let values = match &self.op {
                Some(op) => eval(op)?,
                None => Vec::new(),
            };
            self.cache.insert(item, values);
        }
        Ok(())
    }

    fn less(&mut self, l: K, r: K, eval: &mut KeyEval<K>) -> Result<bool> {
        self.keys(l, &mut |op| eval(l, op))?;
        self.keys(r, &mut |op| eval(r, op))?;
        sort_value_is_less_than(&self.cache[&l], &self.cache[&r])
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }
}

/// `convert_sort_values_for_exchange`: with `-X`, amount and balance keys compare in the
/// target commodity.
fn exchange_sort_values(cx: &Ctx, values: &mut [SortValue]) -> Result<()> {
    if !cx.report.handled("exchange") {
        return Ok(());
    }
    let spec = cx.report.opts.str("exchange")?;
    for sv in values {
        if matches!(sv.value, Value::Amount(_) | Value::Balance(_)) {
            sv.value = sv.value.exchange_commodities(spec, false, None)?;
        }
    }
    Ok(())
}

impl SortOrder<PostId> {
    /// Sorts postings, evaluating the keys in each posting's scope.
    pub fn sort_posts(&mut self, cx: &Ctx, posts: &mut [PostId]) -> Result<()> {
        let mut eval = |p: PostId, op: &Rc<Op>| -> Result<Vec<SortValue>> {
            let mut env = cx.report.env(cx.journal);
            env.push_obj(ObjRef::Post(p));
            let mut out = Vec::new();
            push_sort_values(&mut out, op, &mut env)?;
            exchange_sort_values(cx, &mut out)?;
            Ok(out)
        };
        stable_sort(posts, &mut |l, r| self.less(l, r, &mut eval))
    }
}

impl SortOrder<AccountId> {
    /// Sorts accounts. Parents without postings of their own sort by `total` where the
    /// expression says `amount`, so the order matches the family totals shown.
    pub fn sort_accounts(&mut self, cx: &Ctx, accounts: &mut [AccountId]) -> Result<()> {
        let mut eval = |a: AccountId, op: &Rc<Op>| -> Result<Vec<SortValue>> {
            let redirect = !cx.journal.accounts[a].children.is_empty() && cx.report.account_amount(cx.journal, a)?.is_null();
            let op = if redirect { amount_as_total(op) } else { op.clone() };
            let mut env = cx.report.env(cx.journal);
            env.push_obj(ObjRef::Account(a));
            let mut out = Vec::new();
            push_sort_values(&mut out, &op, &mut env)?;
            exchange_sort_values(cx, &mut out)?;
            Ok(out)
        };
        stable_sort(accounts, &mut |l, r| self.less(l, r, &mut eval))
    }
}

type Less<'a, T> = dyn FnMut(T, T) -> Result<bool> + 'a;

const CHUNK_SIZE: usize = 7;

/// libstdc++ `std::stable_sort` with a full temporary buffer: halves sorted by
/// `__merge_sort_with_buffer`, then `__merge_adaptive`.
pub fn stable_sort<T: Copy>(v: &mut [T], less: &mut Less<T>) -> Result<()> {
    let len = v.len();
    if len == 0 {
        return Ok(());
    }
    let half = len.div_ceil(2);
    let mut buf: Vec<T> = vec![v[0]; half];
    {
        let (a, b) = v.split_at_mut(half);
        merge_sort_with_buffer(a, &mut buf, less)?;
        merge_sort_with_buffer(b, &mut buf, less)?;
    }
    merge_adaptive(v, half, &mut buf, less)
}

fn insertion_sort<T: Copy>(s: &mut [T], less: &mut Less<T>) -> Result<()> {
    for i in 1..s.len() {
        let val = s[i];
        if less(val, s[0])? {
            s.copy_within(0..i, 1);
            s[0] = val;
        } else {
            let mut j = i;
            while j > 0 && less(val, s[j - 1])? {
                s[j] = s[j - 1];
                j -= 1;
            }
            s[j] = val;
        }
    }
    Ok(())
}

fn merge_sort_with_buffer<T: Copy>(s: &mut [T], buf: &mut [T], less: &mut Less<T>) -> Result<()> {
    let len = s.len();
    for chunk in s.chunks_mut(CHUNK_SIZE) {
        insertion_sort(chunk, less)?;
    }
    let buf = &mut buf[..len];
    let mut step = CHUNK_SIZE;
    while step < len {
        merge_sort_loop(s, buf, step, less)?;
        step *= 2;
        merge_sort_loop(buf, s, step, less)?;
        step *= 2;
    }
    Ok(())
}

fn merge_sort_loop<T: Copy>(src: &[T], dst: &mut [T], step: usize, less: &mut Less<T>) -> Result<()> {
    let n = src.len();
    let two = 2 * step;
    let mut i = 0;
    while n - i >= two {
        move_merge(&src[i..i + step], &src[i + step..i + two], &mut dst[i..i + two], less)?;
        i += two;
    }
    let s = (n - i).min(step);
    move_merge(&src[i..i + s], &src[i + s..n], &mut dst[i..n], less)
}

fn move_merge<T: Copy>(a: &[T], b: &[T], out: &mut [T], less: &mut Less<T>) -> Result<()> {
    let (mut i, mut j, mut k) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        if less(b[j], a[i])? {
            out[k] = b[j];
            j += 1;
        } else {
            out[k] = a[i];
            i += 1;
        }
        k += 1;
    }
    for &x in a[i..].iter().chain(&b[j..]) {
        out[k] = x;
        k += 1;
    }
    Ok(())
}

fn merge_adaptive<T: Copy>(v: &mut [T], mid: usize, buf: &mut [T], less: &mut Less<T>) -> Result<()> {
    let n = v.len();
    let (len1, len2) = (mid, n - mid);
    if len1 <= len2 {
        buf[..len1].copy_from_slice(&v[..mid]);
        let (mut i, mut j, mut k) = (0, mid, 0);
        while i < len1 && j < n {
            if less(v[j], buf[i])? {
                v[k] = v[j];
                j += 1;
            } else {
                v[k] = buf[i];
                i += 1;
            }
            k += 1;
        }
        while i < len1 {
            v[k] = buf[i];
            i += 1;
            k += 1;
        }
        return Ok(());
    }
    buf[..len2].copy_from_slice(&v[mid..]);
    if len2 == 0 {
        return Ok(());
    }
    let (mut l1, mut l2, mut out) = (mid - 1, len2 - 1, n);
    loop {
        if less(buf[l2], v[l1])? {
            out -= 1;
            v[out] = v[l1];
            if l1 == 0 {
                v[out - (l2 + 1)..out].copy_from_slice(&buf[..=l2]);
                return Ok(());
            }
            l1 -= 1;
        } else {
            out -= 1;
            v[out] = buf[l2];
            if l2 == 0 {
                return Ok(());
            }
            l2 -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(mut v: Vec<i32>) -> Vec<i32> {
        stable_sort(&mut v, &mut |a, b| Ok(a < b)).unwrap();
        v
    }

    #[test]
    fn sorts_like_any_stable_sort_on_a_total_order() {
        for n in 0..40 {
            let v: Vec<i32> = (0..n).map(|i| (i * 7919 % 13) as i32).collect();
            let mut want = v.clone();
            want.sort();
            assert_eq!(sorted(v), want);
        }
    }

    #[test]
    fn keeps_equal_keys_in_order() {
        let mut v: Vec<(i32, usize)> = (0..30).map(|i| ((i % 3) as i32, i)).collect();
        stable_sort(&mut v, &mut |a, b| Ok(a.0 < b.0)).unwrap();
        for w in v.windows(2) {
            assert!(w[0].0 < w[1].0 || (w[0].0 == w[1].0 && w[0].1 < w[1].1));
        }
    }
}
