//! `xact`/`entry`/`draft`: a new transaction drafted from command arguments and the most
//! similar past transaction, printed like `print` (`draft.cc`, `lookup.cc`).

use std::collections::HashMap;

use crate::amount::{Amount, PARSE_NO_MIGRATE, PARSE_SOFT_FAIL};
use crate::commodity::Commodity;
use crate::cursor::Cursor;
use crate::datetime::{self, current_date, Date};
use crate::error::{Error, Result};
use crate::journal::item::{State, ITEM_NOTE_ON_NEXT_LINE};
use crate::journal::{CheckingStyle, Journal, PostId, Xact, XactId, XactKind};
use crate::mask::Mask;
use crate::times::DateInterval;

#[derive(Default)]
struct PostTemplate {
    from: bool,
    account_mask: Option<Mask>,
    amount: Option<Amount>,
    cost_operator: Option<String>,
    cost: Option<Amount>,
}

#[derive(Default)]
struct XactTemplate {
    date: Option<Date>,
    date_string: Option<String>,
    code: Option<String>,
    note: Option<String>,
    payee_mask: Option<Mask>,
    posts: Vec<PostTemplate>,
}

/// `([0-9]+(?:[-/.][0-9]+)?(?:[-/.][0-9]+))?` as a whole-string match.
fn is_date_like(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    let groups: Vec<&str> = s.split(['-', '/', '.']).collect();
    (groups.len() == 2 || groups.len() == 3) && groups.iter().all(|g| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit()))
}

fn relative_date(s: &str) -> Option<Date> {
    match s {
        "today" | "tday" => Some(current_date()),
        "yesterday" | "yday" => Some(current_date().add_days(-1)),
        "tomorrow" | "tmrw" => Some(current_date().add_days(1)),
        _ => None,
    }
}

fn invalid() -> Error {
    Error::new("Invalid xact command arguments")
}

fn parse_args(args: &[String]) -> Result<XactTemplate> {
    let mut tmpl = XactTemplate::default();
    let mut check_for_date = true;
    let mut post: Option<usize> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if check_for_date && is_date_like(arg) {
            tmpl.date_string = Some(arg.clone());
            check_for_date = false;
            continue;
        }
        if check_for_date {
            if let Some(d) = relative_date(arg) {
                tmpl.date = Some(d);
                check_for_date = false;
                continue;
            }
            if let Some(dow) = crate::session::day_of_week(arg) {
                let mut date = current_date().add_days(-1);
                while date.weekday() != dow {
                    date = date.add_days(-1);
                }
                tmpl.date = Some(date);
                check_for_date = false;
                continue;
            }
        }
        let mut next = || it.next().cloned().ok_or_else(invalid);
        match arg.as_str() {
            "at" => tmpl.payee_mask = Some(Mask::new(&next()?)?),
            "to" | "from" => {
                if post.is_none_or(|p| tmpl.posts[p].account_mask.is_some()) {
                    tmpl.posts.push(PostTemplate::default());
                    post = Some(tmpl.posts.len() - 1);
                }
                let p = &mut tmpl.posts[post.expect("just set")];
                p.account_mask = Some(Mask::new(&next()?)?);
                p.from = arg == "from";
            }
            "on" => {
                tmpl.date_string = Some(next()?);
                check_for_date = false;
            }
            "code" => tmpl.code = Some(next()?),
            "note" => tmpl.note = Some(next()?),
            "rest" => {}
            "@" | "@@" => {
                // The original dereferences a missing posting here.
                let p = post.ok_or_else(invalid)?;
                tmpl.posts[p].cost_operator = Some(arg.clone());
                let text = next()?;
                let cost = Amount::parse(&mut Cursor::new(&text), PARSE_SOFT_FAIL | PARSE_NO_MIGRATE)?.ok_or_else(invalid)?;
                tmpl.posts[p].cost = Some(cost);
            }
            _ => {
                if tmpl.payee_mask.is_none() {
                    tmpl.payee_mask = Some(Mask::new(arg)?);
                    continue;
                }
                let amt = Amount::parse(&mut Cursor::new(arg), PARSE_SOFT_FAIL | PARSE_NO_MIGRATE)?;
                let mut account = None;
                if amt.is_none() {
                    if let Some(last) = tmpl.posts.last_mut() {
                        if let Some(a) = last.amount.as_mut().filter(|a| !a.has_commodity()) {
                            if let Some(c) = crate::pool::find(arg) {
                                a.set_commodity(Some(c));
                                continue;
                            }
                        }
                    }
                    account = Some(Mask::new(arg)?);
                }
                let needs_new = match post {
                    None => true,
                    Some(p) => (account.is_some() && tmpl.posts[p].account_mask.is_some()) || (account.is_none() && tmpl.posts[p].amount.is_some()),
                };
                if needs_new {
                    tmpl.posts.push(PostTemplate::default());
                    post = Some(tmpl.posts.len() - 1);
                }
                let p = post.expect("just set");
                match account {
                    Some(m) => tmpl.posts[p].account_mask = Some(m),
                    None => {
                        tmpl.posts[p].amount = amt;
                        post = None;
                    }
                }
            }
        }
    }

    if !tmpl.posts.is_empty() {
        let n = tmpl.posts.len();
        if n > 1 && tmpl.posts[n - 1].account_mask.is_some() && tmpl.posts[n - 1].amount.is_none() {
            tmpl.posts[n - 1].from = true;
        }
        let has_only_from = tmpl.posts.iter().all(|p| p.from);
        let has_only_to = tmpl.posts.iter().all(|p| !p.from);
        if has_only_from {
            tmpl.posts.insert(0, PostTemplate::default());
        } else if has_only_to {
            tmpl.posts.push(PostTemplate { from: true, ..PostTemplate::default() });
        }
    }
    Ok(tmpl)
}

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

/// The best-scoring recent transaction for `ident` (the first half of
/// `lookup_probable_account`).
fn lookup_probable_xact(j: &Journal, ident: &str) -> Option<XactId> {
    let ident_chars: Vec<char> = ident.chars().collect();
    let mut scores: Vec<(XactId, i32)> = Vec::new();
    for &x in j.xact_list.iter().rev() {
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
    scores.first().map(|s| s.0)
}

fn strip_uuid_lines(note: Option<&String>) -> Option<String> {
    let note = note?;
    let mut changed = false;
    let mut kept = Vec::new();
    for line in note.lines() {
        if line.trim_start_matches([' ', '\t']).starts_with("UUID:") {
            changed = true;
        } else {
            kept.push(line);
        }
    }
    if !changed {
        return Some(note.clone());
    }
    let result = kept.join("\n");
    (!result.is_empty()).then_some(result)
}

fn parse_date_expr(s: &str) -> Result<Date> {
    if let Ok(d) = datetime::parse_date(s) {
        return Ok(d);
    }
    DateInterval::parse(s)?.begin().ok_or_else(|| Error::new(format!("Invalid date: {}", s)))
}

/// `post_t`'s copy constructor, which leaves out the amount expression, the cost as
/// written and the posting's own payee.
fn copied(j: &Journal, from: PostId, xact: XactId) -> crate::journal::Post {
    let mut post = j.posts[from].clone();
    post.xact = Some(xact);
    post.amount_expr = None;
    post.given_cost = None;
    post.payee = None;
    post
}

fn copy_post(j: &mut Journal, from: PostId, xact: XactId) -> PostId {
    let mut post = copied(j, from, xact);
    post.item.state = State::Uncleared;
    j.posts.push(post);
    j.posts.len() - 1
}

/// `draft_t::insert`: the derived transaction, finalized and added to the journal.
fn insert(j: &mut Journal, tmpl: XactTemplate) -> Result<XactId> {
    let payee_mask = tmpl.payee_mask.ok_or_else(|| Error::new("'xact' command requires at least a payee"))?;
    j.checking_style = CheckingStyle::Permissive;

    let matching = lookup_probable_xact(j, payee_mask.str()).or_else(|| {
        j.xact_list.iter().rev().copied().find(|&x| {
            payee_mask.is_match(j.xacts[x].payee())
                || j.xacts[x].posts.iter().any(|&p| j.posts[p].payee.as_deref().is_some_and(|t| !t.is_empty() && payee_mask.is_match(t)))
        })
    });

    let date = match (tmpl.date, &tmpl.date_string) {
        (Some(d), _) => d,
        (None, Some(s)) => parse_date_expr(&s.replace(['-', '.'], "/"))?,
        (None, None) => current_date(),
    };

    let mut added = Xact::plain();
    added.item.date = Some(date);
    let mut code = None;
    let mut payee = payee_mask.str().to_string();
    if let Some(m) = matching {
        let src = &j.xacts[m];
        payee = src.payee().to_string();
        code = src.code().map(str::to_string);
        added.item.note = strip_uuid_lines(src.item.note.as_ref());
        if added.item.note.is_some() && src.item.has_flags(ITEM_NOTE_ON_NEXT_LINE) {
            added.item.flags |= ITEM_NOTE_ON_NEXT_LINE;
        }
        if let Some(meta) = &src.item.metadata {
            let mut meta = meta.clone();
            meta.remove("UUID");
            added.item.metadata = (!meta.is_empty()).then_some(meta);
        }
    }
    if tmpl.code.is_some() {
        code = tmpl.code.clone();
    }
    if tmpl.note.is_some() {
        added.item.note = tmpl.note.clone();
    }
    added.kind = XactKind::Plain { code, payee };
    j.xacts.push(added);
    let xid = j.xacts.len() - 1;

    if tmpl.posts.is_empty() {
        let Some(m) = matching else {
            return Err(Error::new(format!("No accounts, and no past transaction matching '{}'", payee_mask.str())));
        };
        for p in j.xacts[m].posts.clone() {
            let id = copy_post(j, p, xid);
            j.xacts[xid].posts.push(id);
        }
    } else {
        let mut any_post_has_amount = tmpl.posts.iter().any(|p| p.amount.is_some());
        for mut pt in tmpl.posts {
            let mut source: Option<PostId> = None;
            if let Some(m) = matching {
                let posts = j.xacts[m].posts.clone();
                source = if let Some(mask) = &pt.account_mask {
                    posts.iter().copied().find(|&x| mask.is_match(j.fullname(j.posts[x].account)))
                } else if pt.from {
                    posts.iter().rev().copied().find(|&x| j.posts[x].must_balance())
                } else {
                    posts.iter().copied().find(|&x| j.posts[x].must_balance())
                };
            }
            let id = match source {
                Some(s) => copy_post(j, s, xid),
                None => {
                    let master = j.master;
                    let mut post = crate::journal::Post::new(master);
                    post.xact = Some(xid);
                    j.posts.push(post);
                    let id = j.posts.len() - 1;
                    let account = match &pt.account_mask {
                        Some(mask) => {
                            let acct = match crate::expr::builtins::find_account_re(j, j.master, mask) {
                                Some(a) => a,
                                None => j.find_account(mask.str())?,
                            };
                            let mut last_use = None;
                            for &x in j.xact_list.iter().rev() {
                                if let Some(&p) = j.xacts[x].posts.iter().find(|&&p| j.posts[p].account == acct && j.posts[p].amount.is_some()) {
                                    last_use = Some(p);
                                }
                            }
                            if let Some(p) = last_use {
                                j.posts[id] = copied(j, p, xid);
                            }
                            acct
                        }
                        None if pt.from => j.find_account("Liabilities:Unknown")?,
                        None => j.find_account("Expenses:Unknown")?,
                    };
                    j.posts[id].account = account;
                    id
                }
            };

            let mut found_commodity: Option<Option<Commodity>> = None;
            if let Some(a) = &j.posts[id].amount {
                found_commodity = Some(a.commodity().cloned());
                if any_post_has_amount {
                    j.posts[id].amount = None;
                } else {
                    any_post_has_amount = true;
                }
            }
            if let Some(a) = &pt.amount {
                j.posts[id].amount = Some(if pt.from { a.negated() } else { a.clone() });
            }
            if let Some(cost) = pt.cost.as_mut() {
                if cost.sign() < 0 {
                    return Err(Error::new("A posting's cost may not be negative"));
                }
                cost.in_place_unround();
                if pt.cost_operator.as_deref() == Some("@") {
                    let comm = cost.commodity().cloned();
                    if let Some(a) = &j.posts[id].amount {
                        cost.multiply(a, false);
                    }
                    cost.set_commodity(comm);
                }
                j.posts[id].cost = Some(cost.clone());
            }
            if let (Some(found), Some(a)) = (&found_commodity, &j.posts[id].amount) {
                if !a.has_commodity() {
                    j.posts[id].amount = Some(a.with_commodity(found.clone()).rounded());
                }
            }
            if let Some(a) = &j.posts[id].amount {
                if !a.has_commodity() {
                    if let Some(def) = crate::pool::default_commodity() {
                        j.posts[id].amount = Some(a.with_commodity(Some(def)).rounded());
                    }
                }
            }
            j.posts[id].item.state = State::Uncleared;
            j.xacts[xid].posts.push(id);
        }
    }

    if !j.add_xact(xid)? {
        return Err(Error::new("Failed to finalize derived transaction (check commodities)"));
    }
    Ok(xid)
}

/// `xact_command`: `None` when there were no arguments (nothing is printed).
pub fn draft(j: &mut Journal, args: &[String]) -> Result<Option<XactId>> {
    // Dates are relative to --now, not to a `year` directive in the journal.
    let saved_year = datetime::year_directive();
    let saved_epoch = datetime::epoch();
    datetime::set_year_directive(None);
    let mut restore_epoch = false;
    if let (Some(y), Some(e)) = (saved_year, saved_epoch) {
        if Date::from_ymd(y, 12, 31) == Some(e.date()) {
            datetime::set_epoch(None);
            restore_epoch = true;
        }
    }
    let result = if args.is_empty() { Ok(None) } else { parse_args(args).and_then(|t| insert(j, t)).map(Some) };
    datetime::set_year_directive(saved_year);
    if restore_epoch {
        datetime::set_epoch(saved_epoch);
    }
    result
}
