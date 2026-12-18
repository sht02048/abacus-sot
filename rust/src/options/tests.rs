use super::*;
use crate::error::error_context;
use crate::session::Session;

fn args(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

fn found(name: &str) -> Option<(&'static str, bool)> {
    find_option(CLI_SCOPES, name).unwrap().map(|(i, w)| (defs()[i].name, w))
}

fn run(sess: &mut Session, line: &str) -> std::result::Result<Vec<String>, (String, String)> {
    let _ = error_context();
    process_arguments(sess, args(line), CLI_SCOPES).map_err(|e| (error_context(), e.msg))
}

#[test]
fn every_option_is_registered_once() {
    assert_eq!(defs().len(), 187);
    assert_eq!(defs().iter().filter(|d| d.scope == Scope::Global).count(), 11);
    assert_eq!(defs().iter().filter(|d| d.scope == Scope::Session).count(), 26);
}

#[test]
fn exact_names_and_single_letters() {
    assert_eq!(found("a"), Some(("account_", true)));
    assert_eq!(found("f"), Some(("file_", true)));
    assert_eq!(found("S"), Some(("sort_", true)));
    assert_eq!(found("v"), Some(("verbose", false)));
    assert_eq!(found("h"), Some(("help", false)));
    assert_eq!(found("i"), Some(("init_file_", true)));
    assert_eq!(found("ba"), None);
    assert_eq!(found("effective-date"), None);
    assert_eq!(found("effective"), Some(("aux_date", false)));
    assert_eq!(found("actual-dates"), Some(("primary_date", false)));
    assert_eq!(found("change"), Some(("gain", false)));
    assert_eq!(found("first"), Some(("head_", true)));
    assert_eq!(found("leeway"), Some(("price_exp_", true)));
    assert_eq!(found("add-budget"), Some(("add_budget", false)));
    assert_eq!(found("unbudgeted"), Some(("unbudgeted", false)));
}

#[test]
fn argv_token_errors() {
    let mut s = Session::new(None);
    assert_eq!(run(&mut s, "-ft.dat bal"), Err(("".into(), "Illegal option -.".into())));
    assert_eq!(
        run(&mut s, "-f t.dat -fE"),
        Err(("While parsing option '-f'".into(), "No argument provided for --file".into()))
    );
    assert_eq!(
        run(&mut s, "-f t.dat --a"),
        Err(("While parsing option '--a'".into(), "No argument provided for --account".into()))
    );
    assert_eq!(run(&mut s, "-f t.dat - bal"), Err(("".into(), "illegal option --".into())));
    assert_eq!(run(&mut s, "bal -1"), Err(("".into(), "Illegal option -1".into())));
    assert_eq!(run(&mut s, "--frob=1 bal"), Err(("".into(), "Illegal option --frob=1".into())));
    assert_eq!(
        run(&mut s, "--begin=garbage bal"),
        Err(("While parsing option '--begin=garbage'".into(), "Unexpected date period token 'garbage'".into()))
    );
}

#[test]
fn argv_tokens_accepted() {
    let mut s = Session::new(None);
    assert_eq!(run(&mut s, "-f t.dat --empty=no -- bal --x").unwrap(), args("bal --x"));
    assert!(s.opts.handled("empty"));
    assert_eq!(s.data_files, args("t.dat"));
    run(&mut s, "--date-format=%Y reg --date-format=%m").unwrap();
    assert_eq!(s.opts.value("date-format"), "%m");
    assert_eq!(s.opts.source("date-format"), Some("--date-format=%m"));
}

#[test]
fn handlers_chain_into_other_options() {
    let mut s = Session::new(None);
    run(&mut s, "-b 2024/01/01 -e 2024/02/01 -M -w --sort-all date").unwrap();
    assert_eq!(s.opts.value("limit"), "(date>=[2024-01-01])&(date<[2024-02-01])");
    assert_eq!(s.opts.value("period"), "monthly");
    assert_eq!(s.opts.value("columns"), "132");
    assert_eq!(s.opts.value("sort"), "date");
    assert!(s.opts.handled("sort-all"));
    run(&mut s, "-S amount").unwrap();
    assert!(!s.opts.handled("sort-all"));
    run(&mut s, "-V").unwrap();
    assert!(s.opts.handled("revalued"));
    assert_eq!(s.opts.expr("display-total").exprs, vec!["market(display_total, value_date, exchange)".to_string()]);
}

#[test]
fn merged_expression_text() {
    let mut e = MergedExpr::new("total_expr", "total");
    assert_eq!(e.text(), "total");
    e.append("total");
    assert_eq!(e.text(), "total");
    e.append("-total_expr");
    assert_eq!(e.text(), "__tmp_total_expr=(total_expr=(total);total_expr=(-total_expr);total_expr);__tmp_total_expr");
}

#[test]
fn defaults_from_constructors() {
    let s = Session::new(Some("x.rc"));
    assert!(s.opts.handled("abbrev-len"));
    assert_eq!(s.opts.value("abbrev-len"), "2");
    assert!(s.opts.handled("register-format"));
    assert!(!s.opts.handled("price-exp"));
    assert_eq!(s.opts.value("price-exp"), "24");
    assert_eq!(s.opts.value("init-file"), "x.rc");
}

fn env(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn temp_home(name: &str, files: &[(&str, &str)]) -> String {
    let dir = std::env::temp_dir().join(format!("abacus-opt-test-{}-{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&dir);
    for (f, body) in files {
        let p = dir.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_string_lossy().into_owned()
}

#[test]
fn environment_then_init_then_command_line() {
    let home = temp_home("order", &[(".abacusrc", "--date-format HOME-%Y\n")]);
    let e = env(&[("HOME", &home), ("ABACUS_DATE_FORMAT", "ENV-%Y"), ("ABACUS_FROB", "1"), ("ABACUS_EMPTY", "0")]);
    let mut s = Session::initialize(None, false, &e).unwrap();
    assert_eq!(s.opts.value("date-format"), "HOME-%Y");
    assert!(s.opts.handled("empty"));
    run(&mut s, "--date-format CLI-%Y").unwrap();
    assert_eq!(s.opts.value("date-format"), "CLI-%Y");

    let s = Session::initialize(None, true, &e).unwrap();
    assert!(!s.opts.handled("date-format"));
}

#[test]
fn init_file_search_order() {
    let home = temp_home(
        "search",
        &[(".abacusrc", "--date-format HOME-%Y\n"), (".config/abacus/abacusrc", "--date-format CFG-%Y\n")],
    );
    let xdg = temp_home("xdg", &[("abacus/abacusrc", "--date-format XDG-%Y\n")]);
    let s = Session::initialize(None, false, &env(&[("HOME", &home)])).unwrap();
    assert_eq!(s.opts.value("date-format"), "CFG-%Y");
    let s = Session::initialize(None, false, &env(&[("HOME", &home), ("XDG_CONFIG_HOME", &xdg)])).unwrap();
    assert_eq!(s.opts.value("date-format"), "XDG-%Y");
    let other = format!("{}/abacus/abacusrc", xdg);
    let s = Session::initialize(None, false, &env(&[("HOME", &home), ("ABACUS_INIT", &other)])).unwrap();
    assert_eq!(s.opts.value("date-format"), "XDG-%Y");
    let s = Session::initialize(Some(&other), false, &env(&[("HOME", &home)])).unwrap();
    assert_eq!(s.opts.value("date-format"), "XDG-%Y");
}

#[test]
fn environment_files_and_legacy_names() {
    let home = temp_home("files", &[]);
    let s = Session::initialize(None, false, &env(&[("HOME", &home), ("ABACUS", "a.dat")])).unwrap();
    assert_eq!(s.data_files, args("a.dat"));
    let s = Session::initialize(None, false, &env(&[("HOME", &home), ("ABACUS", "a.dat"), ("ABACUS_FILE", "")]))
        .unwrap();
    assert_eq!(s.data_files, vec![String::new()]);
    let mut s = Session::initialize(None, false, &env(&[("HOME", &home), ("ABACUS_FILE", "a.dat")])).unwrap();
    s.flush_on_next_data_file = true;
    run(&mut s, "-f b.dat --file=c.dat").unwrap();
    assert_eq!(s.data_files, args("b.dat c.dat"));
    assert!(matches!(
        Session::initialize(None, false, &env(&[("HOME", &home), ("ABACUS_BEGIN", "garbage")])),
        Err(crate::session::Failure::Error(e)) if e.msg == "Unexpected date period token 'garbage'"
    ));
    let _ = error_context();
}
