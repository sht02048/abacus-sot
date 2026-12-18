//! Finding the past transaction most like a payee (`lookup.cc`), for `xact` and
//! `convert --auto-match`.

use std::collections::{BTreeMap, HashMap};

use crate::journal::account::{ACCOUNT_GENERATED, ACCOUNT_TEMP};
use crate::journal::item::{ITEM_GENERATED, ITEM_TEMP};
use crate::journal::{AccountId, Journal, XactId};

/// The fuzzy payee score of `lookup_probable_account` (characters compared as given,
/// as in the ICU build).
fn payee_score(ident: &[char], value: &[char]) -> i32 {
    let find = |ch: char, from: usize| value.iter().skip(from).position(|&c| c == ch).map(|p| p + from);
    let mut last_match_pos: Option<usize> = None;
    let mut bonus = 0;
    let mut score = 0;
    let mut positions: HashMap<char, usize> = HashMap::new();
    for (index, &ch) in ident.iter().enumerate() {
        let mut addend = 0;
        let mut added_bonus = false;
        let mut pos = find(ch, 0);
        if let Some(&prev) = positions.get(&ch) {
            while pos.is_some_and(|p| p <= prev) && prev + 1 < value.len() {
                pos = find(ch, prev + 1);
            }
        }
        match pos {
            Some(pos) => {
                positions.insert(ch, pos);
                let consecutive = match last_match_pos {
                    None => index == 0 && pos == 0,
                    Some(l) => pos == l + 1,
                };
                if consecutive {
                    addend += 10;
                    if bonus > 2 {
                        addend += bonus - 2;
                    }
                    bonus += 1;
                    added_bonus = true;
                } else {
                    let in_order = last_match_pos.is_some_and(|l| pos > l);
                    addend += if pos < index { 1 } else { 5 };
                    if in_order && pos >= index && pos - index < 3 {
                        addend += 1;
                    }
                }
                last_match_pos = Some(pos);
            }
            None => {
                last_match_pos = None;
                addend -= 1;
            }
        }
        let div = (index / 5) as i32 + 1;
        if div > 1 {
            addend = (addend as f64 / div as f64) as i32;
        }
        score += addend;
        if !added_bonus {
            bonus = 0;
        }
    }
    score
}

/// `lookup_probable_account`: the best-scoring transaction for `ident` among `xacts`
/// (searched newest first) and the account most used by the top five matches.
pub fn lookup_probable_account(
    j: &Journal,
    ident: &str,
    xacts: &[XactId],
    ref_account: Option<AccountId>,
) -> (Option<XactId>, Option<AccountId>) {
    let ident_chars: Vec<char> = ident.chars().collect();
    let mut scores: Vec<(XactId, i32)> = Vec::new();
    for &x in xacts.iter().rev() {
        let payee = j.xacts[x].payee();
        let mut candidates = vec![payee.to_string()];
        for &p in &j.xacts[x].posts {
            if let Some(tag) = j.posts[p].payee.as_deref().filter(|t| !t.is_empty() && *t != payee) {
                candidates.push(tag.to_string());
            }
        }
        let mut best = 0;
        let mut exact = false;
        for c in &candidates {
            if ident == c {
                best = 100;
                exact = true;
                break;
            }
            let chars: Vec<char> = c.chars().collect();
            best = best.max(payee_score(&ident_chars, &chars));
        }
        if best >= 30 {
            scores.push((x, best));
        }
        if exact {
            break;
        }
    }
    scores.sort_by(|a, b| b.1.cmp(&a.1));

    let mut usage: BTreeMap<AccountId, i32> = BTreeMap::new();
    let mut decay = 0;
    for &(x, score) in scores.iter().take(5) {
        for &p in &j.xacts[x].posts {
            let post = &j.posts[p];
            if !post.item.has_any(ITEM_TEMP | ITEM_GENERATED)
                && Some(post.account) != ref_account
                && j.accounts[post.account].flags & (ACCOUNT_TEMP | ACCOUNT_GENERATED) == 0
            {
                *usage.entry(post.account).or_insert(0) += score - decay;
            }
            decay += 1;
        }
    }
    let mut best_account: Option<(AccountId, i32)> = None;
    for (&a, &u) in &usage {
        if best_account.is_none_or(|(_, b)| u > b) {
            best_account = Some((a, u));
        }
    }
    (scores.first().map(|s| s.0), best_account.map(|(a, _)| a))
}
