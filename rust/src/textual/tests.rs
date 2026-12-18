use std::path::Path;

use crate::datetime::{self, Date, DateTime};
use crate::journal::item::State;
use crate::journal::Journal;
use crate::textual::{read_journal_file, ReadSettings};

fn read(fixture: &str, file: &str, now: (i32, u32, u32)) -> Journal {
    crate::pool::reset();
    datetime::reset_date_parsing();
    datetime::set_epoch(Some(DateTime::from_date(Date::from_ymd(now.0, now.1, now.2).unwrap())));
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/journal").join(fixture);
    let mut j = Journal::new();
    let mut settings = ReadSettings { no_assertions: false, option_hook: None, master: None };
    let path = dir.join(file);
    assert!(read_journal_file(&mut j, path.to_str().unwrap(), &mut settings).is_ok());
    j
}

fn dates(j: &Journal) -> Vec<String> {
    j.xact_list.iter().map(|&x| j.xacts[x].item.date.unwrap().written()).collect()
}

fn amounts(j: &Journal, account: &str) -> Vec<String> {
    let id = j.lookup_account(account).unwrap();
    j.accounts[id].posts.iter().map(|&p| j.posts[p].amount.as_ref().unwrap().to_string()).collect()
}

#[test]
fn yearless_dates_roll_back_from_now() {
    let j = read("year-inference-now", "t06b_noyear.dat", (2026, 3, 1));
    assert_eq!(dates(&j), ["2026/01/05", "2025/12/25"]);
}

#[test]
fn year_directive_stays_inside_include() {
    let j = read("year-inference-include", "t35_year_include.dat", (2026, 3, 1));
    assert_eq!(dates(&j), ["2019/02/02", "2020/01/01"]);
}

#[test]
fn auto_xact_multiplier_and_fixed_amounts() {
    let j = read("auto-xact-amounts", "t11c_auto_mult.dat", (2025, 6, 1));
    assert_eq!(amounts(&j, "Tax"), ["$1"]);
    assert_eq!(amounts(&j, "Fixed"), ["$3"]);
    assert_eq!(amounts(&j, "B"), ["$-12"]);
}

#[test]
fn balance_assignment_fills_amount() {
    let j = read("assertion-cases-assign-print", "t41_assign_print.dat", (2025, 6, 1));
    assert_eq!(amounts(&j, "A"), ["10", "15"]);
    assert_eq!(amounts(&j, "B"), ["-10", "-15"]);
}

#[test]
fn posting_state_and_code() {
    let j = read("xact-state-print", "t08_state.dat", (2025, 6, 1));
    let states: Vec<State> = j.xact_list.iter().map(|&x| j.xacts[x].item.state).collect();
    assert_eq!(states, [State::Cleared, State::Pending, State::Uncleared, State::Cleared, State::Cleared]);
    assert_eq!(j.xacts[j.xact_list[3]].code(), Some("C1"));
    let third = j.xacts[j.xact_list[2]].posts[0];
    assert_eq!(j.posts[third].item.state, State::Cleared);
}

#[test]
fn auto_xact_account_substitution_and_state() {
    let j = read("auto-xact-amounts-account", "t47_auto_state.dat", (2025, 6, 1));
    assert_eq!(amounts(&j, "Track:Food"), ["$10"]);
    assert_eq!(amounts(&j, "Budget"), ["$-10"]);
    let pid = j.accounts[j.lookup_account("Track:Food").unwrap()].posts[0];
    assert_eq!(j.posts[pid].item.state, State::Cleared);
}

#[test]
fn auto_xact_only_after_definition() {
    let j = read("auto-xact-order", "t11_auto.dat", (2025, 6, 1));
    assert_eq!(amounts(&j, "Budget:Food"), ["-20"]);
    assert_eq!(amounts(&j, "Liab:X"), ["$2"]);
}

#[test]
fn note_tags_on_xact_and_post() {
    let j = read("metadata-tags", "t14_tags.dat", (2025, 6, 1));
    let x = &j.xacts[j.xact_list[0]];
    let md = x.item.metadata.as_ref().unwrap();
    let keys: Vec<&str> = md.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["Key", "Num", "t1", "t2"]);
    assert_eq!(md.get("Num").unwrap().value.as_ref().unwrap().to_string(), "3");
    let a = &j.posts[x.posts[0]];
    assert!(a.item.has_tag("Pt") && a.item.has_tag("pt2"));
}
