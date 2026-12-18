//! Command verbs and their dispatch. Pre-commands run without reading the journal.

use crate::session::{Failure, Session};

fn is_eq(verb: &str, name: &str) -> bool {
    verb.len() == name.len() && verb.bytes().zip(name.bytes()).all(|(a, b)| a == b || (a == b'-' && b == b'_'))
}

const COMMANDS: &[(&str, &[&str])] = &[
    ("accounts", &[]),
    ("balance", &["b", "bal"]),
    ("budget", &[]),
    ("csv", &[]),
    ("cleared", &[]),
    ("convert", &[]),
    ("commodities", &[]),
    ("draft", &[]),
    ("equity", &[]),
    ("entry", &[]),
    ("emacs", &[]),
    ("echo", &[]),
    ("lisp", &[]),
    ("print", &["p"]),
    ("prices", &[]),
    ("pricedb", &["pricesdb"]),
    ("pricemap", &[]),
    ("payees", &[]),
    ("register", &["r", "reg"]),
    ("reload", &[]),
    ("stats", &["stat"]),
    ("select", &[]),
    ("tags", &[]),
    ("xact", &[]),
    ("xml", &[]),
];

const PRECOMMANDS: &[&str] =
    &["args", "eval", "expr", "format", "generate", "parse", "period", "query", "script", "source", "template", "push", "pop"];

/// The canonical name of a report command (`bal` -> `balance`).
pub fn lookup_command(verb: &str) -> Option<&'static str> {
    COMMANDS
        .iter()
        .find(|(name, alts)| is_eq(verb, name) || alts.iter().any(|a| is_eq(verb, a)))
        .map(|(name, _)| *name)
}

pub fn lookup_precommand(verb: &str) -> Option<&'static str> {
    PRECOMMANDS.iter().copied().find(|name| is_eq(verb, name))
}

/// Runs a command whose journal is already read and options normalized.
pub fn run_command(sess: &mut Session, name: &str, args: &[String]) -> Result<(), Failure> {
    if name == "reload" {
        let aux = sess.journal.use_aux_date;
        sess.journal = crate::journal::Journal::new();
        sess.journal.use_aux_date = aux;
        return sess.read_journal_files();
    }
    crate::report::command::run(sess, name, args)?;
    Ok(())
}

/// Runs a pre-command; output written before an error is still shown.
pub fn run_precommand(sess: &mut Session, name: &str, args: &[String]) -> Result<(), Failure> {
    use crate::report::precmd;
    let mut out = String::new();
    let result = match name {
        "eval" => precmd::eval(sess, args, &mut out),
        "parse" | "expr" => precmd::parse(sess, &args.join(" "), &mut out),
        "format" => precmd::format(sess, args, &mut out),
        "period" => precmd::period(args, &mut out),
        "args" | "query" => precmd::query(sess, args, &mut out),
        "template" => precmd::template(args, &mut out),
        "push" => sess.push_command(args),
        "pop" => sess.pop_report(),
        "source" => {
            if let Some(path) = args.first() {
                sess.journal = crate::journal::Journal::new();
                sess.data_files = vec![path.clone()];
            }
            return sess.read_journal_files();
        }
        _ => Ok(()),
    };
    crate::report::command::write_output(sess, &out)?;
    result.map_err(Failure::Error)
}
