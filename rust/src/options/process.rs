//! Finding options by name and applying them from argv, the environment and journal lines
//! (the original option.cc).

use super::{defs, table, Scope};
use crate::cli::msg;
use crate::error::{add_error_context, Error, Result};
use crate::session::Session;

/// Command-line lookup order: the report scope (which asks the session first), then global.
pub const CLI_SCOPES: &[Scope] = &[Scope::Session, Scope::Report, Scope::Global];
/// `--option` lines in a journal or init file see only the report scope.
pub const JOURNAL_SCOPES: &[Scope] = &[Scope::Session, Scope::Report];
/// A REPL or script line is read in the report's scope, which falls back to the session.
pub const REPL_SCOPES: &[Scope] = &[Scope::Report, Scope::Session];

fn lookup(scopes: &[Scope], p: &[u8]) -> Option<usize> {
    scopes.iter().find_map(|&s| table::lookup(s, p)).map(|name| {
        defs().iter().position(|d| d.name == name).expect("table name is registered")
    })
}

/// An option read from a value expression (`amount_width`, `options.flat`), as the
/// original's `lookup_option(name)` sees it.
pub fn lookup_expr_option(scope: Scope, name: &str) -> Option<usize> {
    lookup(&[scope], name.as_bytes())
}

/// Looks `name` up as `name_` (takes an argument) and then as `name`; the flag says which matched.
pub fn find_option(scopes: &[Scope], name: &str) -> Result<Option<(usize, bool)>> {
    if name.len() > 127 {
        return Err(Error::new(msg::illegal_option_long(name)));
    }
    let mut buf: Vec<u8> = name.bytes().map(|c| if c == b'-' { b'_' } else { c }).collect();
    buf.push(b'_');
    if let Some(i) = lookup(scopes, &buf) {
        return Ok(Some((i, true)));
    }
    buf.pop();
    Ok(lookup(scopes, &buf).map(|i| (i, false)))
}

fn find_letter(scopes: &[Scope], c: char) -> Option<(usize, bool)> {
    let mut buf = c.to_string().into_bytes();
    buf.push(b'_');
    if let Some(i) = lookup(scopes, &buf) {
        return Some((i, true));
    }
    buf.pop();
    lookup(scopes, &buf).map(|i| (i, false))
}

fn invoke(sess: &mut Session, whence: &str, i: usize, arg: Option<&str>, name: &str) -> Result<()> {
    sess.option_handler(i, whence, arg).inspect_err(|_| {
        if name.starts_with('-') {
            add_error_context(&msg::while_parsing_option(name));
        } else {
            add_error_context(&msg::while_parsing_env(name));
        }
    })
}

/// Applies one option by name; `Ok(false)` when no scope knows it.
pub fn process_option(
    sess: &mut Session,
    whence: &str,
    name: &str,
    scopes: &[Scope],
    arg: Option<&str>,
    varname: &str,
) -> Result<bool> {
    match find_option(scopes, name)? {
        Some((i, _)) => {
            invoke(sess, whence, i, arg, varname)?;
            Ok(true)
        }
        None => Ok(false),
    }
}

/// `TAG_NAME=value` variables become `--name value`; unknown names are ignored.
pub fn process_environment(sess: &mut Session, env: &[(String, String)], tag: &str, scopes: &[Scope]) -> Result<()> {
    for (key, value) in env {
        let Some(rest) = key.strip_prefix(tag) else { continue };
        let name: String = rest.chars().map(|c| if c == '_' { '-' } else { c.to_ascii_lowercase() }).collect();
        process_option(sess, &format!("${}", name), &name, scopes, Some(value), key)
            .inspect_err(|_| add_error_context(&msg::while_parsing_env_option(&format!("{}={}", key, value))))?;
    }
    Ok(())
}

/// Applies every option in `args` and returns the rest (command and its arguments).
pub fn process_arguments(sess: &mut Session, args: Vec<String>, scopes: &[Scope]) -> Result<Vec<String>> {
    let mut anywhere = true;
    let mut remaining = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if !anywhere || !a.starts_with('-') {
            remaining.push(a.clone());
            i += 1;
            continue;
        }
        if let Some(name) = a.strip_prefix("--") {
            if name.is_empty() {
                anywhere = false;
                i += 1;
                continue;
            }
            let (opt_name, mut value) = match name.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (name, None),
            };
            let Some((id, wants)) = find_option(scopes, opt_name)? else {
                return Err(Error::new(msg::illegal_option_long(name)));
            };
            if wants && value.is_none() && i + 1 < args.len() {
                i += 1;
                value = Some(args[i].clone());
            }
            let flag = format!("--{}", name);
            invoke(sess, &flag, id, value.as_deref(), &flag)?;
        } else if a.len() == 1 {
            return Err(Error::new(msg::illegal_option_dash()));
        } else {
            let mut queue = Vec::new();
            for c in a[1..].chars() {
                match find_letter(scopes, c) {
                    Some((id, wants)) => queue.push((id, wants, c)),
                    None => return Err(Error::new(msg::illegal_option_short(c))),
                }
            }
            for (id, wants, c) in queue {
                let mut value = None;
                if wants && i + 1 < args.len() {
                    i += 1;
                    value = Some(args[i].clone());
                }
                let flag = format!("-{}", c);
                invoke(sess, &flag, id, value.as_deref(), &flag)?;
            }
        }
        i += 1;
    }
    Ok(remaining)
}
