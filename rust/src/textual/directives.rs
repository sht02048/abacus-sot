use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use crate::amount_parse;
use crate::commodity;
use crate::cursor::Cursor;
use crate::datetime::{self, Date, DateTime};
use crate::error::{Error, Result};
use crate::expr::{CheckKind, Env, Expr};
use crate::journal::account::ACCOUNT_KNOWN;
use crate::journal::item::{Item, Position};
use crate::journal::xact::{AutoData, Xact, XactKind};
use crate::journal::{AccountId, ObjRef};
use crate::mask::Mask;
use crate::pool;
use crate::value::Value;

use super::{next_element, skip_ws, trim_ws, Application, ApplyValue, Counts, Instance};

fn lexically_normal(p: &Path) -> PathBuf {
    let mut out: Vec<Component> = Vec::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.last(), Some(Component::Normal(_))) {
                    out.pop();
                } else if !matches!(out.last(), Some(Component::RootDir)) {
                    out.push(c);
                }
            }
            other => out.push(other),
        }
    }
    out.iter().map(|c| c.as_os_str()).collect()
}

fn resolve_path(p: &str) -> PathBuf {
    let expanded = if let Some(rest) = p.strip_prefix('~') {
        let home = std::env::var("HOME").unwrap_or_default();
        format!("{}{}", home, rest)
    } else {
        p.to_string()
    };
    lexically_normal(Path::new(&expanded))
}

fn expand_glob(base: &Path, comps: &[String], out: &mut Vec<PathBuf>) {
    let Some((first, rest)) = comps.split_first() else { return };
    if !base.is_dir() {
        return;
    }
    let Ok(glob) = Mask::glob(first) else { return };
    let mut entries: Vec<PathBuf> = match std::fs::read_dir(base) {
        Ok(rd) => rd.flatten().map(|e| e.path()).collect(),
        Err(_) => return,
    };
    entries.sort();
    for e in entries {
        let Some(name) = e.file_name().and_then(|n| n.to_str()) else { continue };
        if !glob.is_match(name) {
            continue;
        }
        if rest.is_empty() {
            if e.is_file() {
                out.push(e);
            }
        } else if e.is_dir() {
            expand_glob(&e, rest, out);
        }
    }
}

fn parse_year(s: &str) -> Option<i32> {
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<u16>().ok().map(|y| y as i32)
}

impl<'a, 'h> Instance<'a, 'h> {
    pub(super) fn option_directive(&mut self, line: &str) -> Result<()> {
        if line.as_bytes().get(1) != Some(&b'-') {
            return Err(Error::new(
                "Short options (e.g., -S) are not supported in configuration files. Please use long options (e.g., --sort) instead",
            ));
        }
        let (mut name, mut value) = next_element(line, false);
        if value.is_none() {
            if let Some(eq) = line.find('=') {
                name = &line[..eq];
                value = Some(&line[eq + 1..]);
            }
        }
        let unquoted = value.map(|v| {
            if let Some(body) = v.strip_prefix('"') {
                let mut out = String::new();
                let mut it = body.chars().peekable();
                while let Some(c) = it.next() {
                    if c == '"' {
                        break;
                    }
                    if c == '\\' && matches!(it.peek(), Some('"') | Some('\\')) {
                        out.push(it.next().unwrap());
                    } else {
                        out.push(c);
                    }
                }
                out
            } else if let Some(body) = v.strip_prefix('\'') {
                body.split('\'').next().unwrap_or("").to_string()
            } else {
                v.to_string()
            }
        });
        let opt = &name[2..];
        let handled = match self.settings.option_hook.as_mut() {
            Some(hook) => hook(self.journal, opt, unquoted.as_deref())?,
            None => false,
        };
        if !handled {
            return Err(Error::new(format!("Illegal option --{}", opt)));
        }
        Ok(())
    }

    pub(super) fn general_directive(&mut self, line: &str) -> Result<bool> {
        let (mut p, arg) = next_element(line, false);
        if p.starts_with('@') || p.starts_with('!') {
            p = &p[1..];
        }
        if arg.is_none() && !matches!(p, "comment" | "end" | "python" | "test") && !p.starts_with('Y') {
            return Err(Error::new(format!("Directive '{}' requires an argument", p)));
        }
        let a = arg.unwrap_or("");
        match p {
            "account" => self.account_directive_body(a, self.top_account(), 0)?,
            "account-rewrite" => self.rewrite_directive(a, false)?,
            "alias" => self.alias_directive(a)?,
            "apply" => self.apply_directive(a)?,
            "assert" => self.assert_directive(a)?,
            "bucket" => self.default_account_directive(a)?,
            "check" => self.check_directive(a)?,
            "comment" | "test" => self.comment_directive(),
            "commodity" => self.commodity_directive(a)?,
            "def" | "define" | "expr" | "eval" => self.eval_directive(a)?,
            "end" => self.end_apply_directive(arg)?,
            "include" => self.include_directive(a)?,
            "import" => return Err(Error::new("'import' directive seen, but Python support is missing")),
            "payee" => self.payee_directive(a)?,
            "payee-rewrite" => self.rewrite_directive(a, true)?,
            "python" => return Err(Error::new("'python' directive seen, but Python support is missing")),
            "tag" => self.tag_directive(a)?,
            "value" => self.journal.value_expr = Some(a.to_string()),
            "year" => self.apply_year_directive(arg, false)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn eval_expr(&mut self, text: &str) -> Result<Value> {
        let e = Expr::parse(text)?;
        let mut env = Env::new(self.journal);
        e.calc(&mut env)
    }

    fn eval_directive(&mut self, line: &str) -> Result<()> {
        self.eval_expr(line).map(|_| ())
    }

    fn assert_directive(&mut self, line: &str) -> Result<()> {
        if !self.eval_expr(line)?.to_boolean()? {
            return Err(Error::new(format!("Assertion failed: {}", line)));
        }
        Ok(())
    }

    fn check_directive(&mut self, line: &str) -> Result<()> {
        if !self.eval_expr(line)?.to_boolean()? {
            self.warning(&format!("Check failed: {}", line));
        }
        Ok(())
    }

    fn comment_directive(&mut self) {
        while !self.eof() {
            if let Some(l) = self.read_line() {
                if !l.is_empty() && (l.starts_with("end comment") || l.starts_with("end test")) {
                    break;
                }
            }
        }
    }

    pub(super) fn default_account_directive(&mut self, line: &str) -> Result<()> {
        let top = self.top_account();
        let id = self.journal.register_account(skip_ws(line), None, top)?;
        self.journal.accounts[id].add_flags(ACCOUNT_KNOWN);
        self.journal.bucket = Some(id);
        Ok(())
    }

    pub(super) fn price_conversion_directive(&mut self, line: &str) -> Result<()> {
        amount_parse::conversion_directive(&line[1..])?;
        Ok(())
    }

    pub(super) fn default_commodity_directive(&mut self, line: &str) -> Result<()> {
        amount_parse::default_commodity_directive(skip_ws(&line[1..]))?;
        Ok(())
    }

    pub(super) fn price_xact_directive(&mut self, line: &str) -> Result<()> {
        if pool::parse_price_directive(skip_ws(&line[1..]), false, false)?.is_none() {
            return Err(Error::new("Pricing entry failed to parse"));
        }
        Ok(())
    }

    pub(super) fn nomarket_directive(&mut self, line: &str) -> Result<()> {
        let sym = commodity::parse_symbol(&mut Cursor::new(skip_ws(&line[1..])))?;
        pool::find_or_create(&sym).add_flags(commodity::NOMARKET | commodity::KNOWN);
        Ok(())
    }

    pub(super) fn clock_directive(&mut self, line: &str) -> Result<()> {
        if line.len() < 21 {
            return Err(Error::new("Clock-in/out directive is too short"));
        }
        datetime::parse_datetime(line.get(2..21).unwrap_or("")).map_err(Error::new)?;
        Ok(())
    }

    fn rewrite_directive(&mut self, line: &str, payee: bool) -> Result<()> {
        let p = skip_ws(line);
        let (pat, repl) = next_element(p, true);
        let Some(repl) = repl else {
            return Err(Error::new(if payee {
                "payee-rewrite directive requires a pattern and a replacement"
            } else {
                "account-rewrite directive requires a pattern and a replacement"
            }));
        };
        let entry = (Mask::new(pat.trim())?, repl.trim().to_string());
        if payee {
            self.journal.payee_rewrite_mappings.push(entry);
        } else {
            self.journal.account_rewrite_mappings.push(entry);
        }
        Ok(())
    }

    fn account_alias(&mut self, account: AccountId, alias: &str) -> Result<()> {
        let alias = alias.trim();
        if alias == self.journal.fullname(account) {
            return Err(Error::new(format!("Illegal alias {}={}", alias, self.journal.fullname(account))));
        }
        self.journal.account_aliases.insert(alias.to_string(), account);
        Ok(())
    }

    fn alias_directive(&mut self, line: &str) -> Result<()> {
        if let Some(eq) = line.find('=') {
            let name = line[..eq].trim_end_matches(|c: char| c.is_ascii_whitespace());
            let target = skip_ws(&line[eq + 1..]);
            let top = self.top_account();
            let account = self.journal.find_account_from(top, target, true)?.unwrap();
            self.journal.accounts[account].add_flags(ACCOUNT_KNOWN);
            self.account_alias(account, name)?;
        }
        Ok(())
    }

    fn account_directive_body(&mut self, line: &str, parent: AccountId, outer_indent: usize) -> Result<()> {
        let beg_pos = self.line_beg_pos;
        let beg_line = self.linenum;
        let account = self.journal.register_account(skip_ws(line), None, parent)?;
        self.journal.accounts[account].add_flags(ACCOUNT_KNOWN);
        let mut auto: Option<Xact> = None;
        loop {
            let indent = self.peek_line_indent();
            if indent == 0 || indent <= outer_indent {
                break;
            }
            let Some(l) = self.read_line() else { break };
            let q = skip_ws(&l);
            if q.is_empty() {
                break;
            }
            if q.starts_with([';', '#', '*', '|']) {
                let body = skip_ws(&q[1..]);
                for tag in crate::journal::item::scan_metadata_tags(body) {
                    let md = self.journal.accounts[account].metadata.get_or_insert_with(Default::default);
                    match tag {
                        crate::journal::item::ParsedTag::Names(names) => {
                            for n in names {
                                md.set(&n, None, true).from_note = true;
                            }
                        }
                        crate::journal::item::ParsedTag::Setting { key, field, .. } => {
                            md.set(&key, Some(Value::String(field)), true).from_note = true;
                        }
                    }
                }
                continue;
            }
            let (keyword, b) = next_element(q, false);
            if b.is_none() && keyword != "default" {
                return Err(Error::new(format!("Account directive '{}' requires an argument", keyword)));
            }
            let b = b.unwrap_or("");
            match keyword {
                "alias" => self.account_alias(account, b)?,
                "payee" => self.journal.payees_for_unknown_accounts.push((Mask::new(b.trim())?, account)),
                "value" => self.journal.accounts[account].value_expr = Some(b.to_string()),
                "default" => self.journal.bucket = Some(account),
                "account" => self.account_directive_body(b, account, indent)?,
                "assert" | "check" => {
                    if auto.is_none() {
                        let safe = self.journal.fullname(account).replace('\\', "\\\\").replace('"', "\\\"");
                        let pred = Expr::parse(&format!("account == \"{}\"", safe))?;
                        let seq = self.next_sequence();
                        let item = Item {
                            pos: Some(Position {
                                pathname: self.pathname.clone(),
                                beg_pos,
                                beg_line,
                                sequence: seq,
                                ..Position::default()
                            }),
                            ..Item::default()
                        };
                        auto = Some(Xact { item, posts: Vec::new(), kind: XactKind::Auto(Box::new(auto_data(pred, None))) });
                    }
                    let kind = if keyword == "assert" { CheckKind::Assertion } else { CheckKind::Check };
                    let e = Expr::parse(b)?;
                    auto.as_mut().unwrap().auto_mut().unwrap().check_exprs.push((e, kind));
                }
                "eval" | "expr" => {
                    let e = Expr::parse(b)?;
                    let mut env = Env::new(self.journal);
                    env.push_obj(ObjRef::Account(account));
                    e.calc(&mut env)?;
                }
                "note" => self.journal.accounts[account].note = Some(b.to_string()),
                _ => {}
            }
        }
        if let Some(mut x) = auto {
            if let Some(p) = &mut x.item.pos {
                p.end_pos = self.pos as u64;
                p.end_line = self.linenum;
            }
            x.auto_mut().unwrap().scoped_to_account = Some(account);
            let id = self.journal.xacts.len();
            self.journal.xacts.push(x);
            self.journal.auto_xacts.push(id);
            self.journal.account_check_xacts.entry(account).or_default().push(id);
        }
        Ok(())
    }

    fn payee_directive(&mut self, line: &str) -> Result<()> {
        let payee = self.journal.register_payee(line);
        while self.peek_whitespace_line() {
            let Some(l) = self.read_line() else { break };
            let p = skip_ws(&l);
            if p.is_empty() {
                break;
            }
            let (keyword, b) = next_element(p, false);
            let Some(b) = b else {
                return Err(Error::new(format!("Payee directive '{}' requires an argument", keyword)));
            };
            match keyword {
                "alias" => self.journal.payee_alias_mappings.push((Mask::new(b.trim())?, payee.clone())),
                "uuid" => {
                    self.journal.payee_uuid_mappings.insert(b.trim().to_string(), payee.clone());
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn commodity_directive(&mut self, line: &str) -> Result<()> {
        let sym = commodity::parse_symbol(&mut Cursor::new(skip_ws(line)))?;
        let comm = pool::find_or_create(&sym);
        self.journal.register_commodity(&comm, true)?;
        while self.peek_whitespace_line() {
            let Some(l) = self.read_line() else { break };
            let q = skip_ws(&l);
            if q.is_empty() {
                break;
            }
            let (keyword, b) = next_element(q, false);
            if b.is_none() && keyword != "nomarket" && keyword != "default" {
                return Err(Error::new(format!("Commodity directive '{}' requires an argument", keyword)));
            }
            let b = b.unwrap_or("");
            match keyword {
                "alias" => {
                    let mut alias = b.trim();
                    if alias.len() > 2 && alias.starts_with('"') && alias.ends_with('"') {
                        alias = &alias[1..alias.len() - 1];
                    }
                    pool::alias(alias, &comm);
                }
                "value" => comm.set_value_expr(Some(b.to_string())),
                "format" => amount_parse::commodity_format_directive(&comm, b)?,
                "nomarket" => comm.add_flags(commodity::NOMARKET),
                "default" => pool::set_default_commodity(Some(comm.clone())),
                "note" => comm.set_note(Some(b.to_string())),
                _ => {}
            }
        }
        Ok(())
    }

    fn tag_directive(&mut self, line: &str) -> Result<()> {
        let p = skip_ws(line).to_string();
        self.journal.register_metadata(&p, &Value::Null, None)?;
        while self.peek_whitespace_line() {
            let Some(l) = self.read_line() else { break };
            let q = skip_ws(&l);
            if q.is_empty() {
                break;
            }
            let (keyword, b) = next_element(q, false);
            if keyword == "assert" || keyword == "check" {
                let kind = if keyword == "assert" { CheckKind::Assertion } else { CheckKind::Check };
                let e = Expr::parse(b.unwrap_or(""))?;
                self.journal.tag_check_exprs.push((p.clone(), e, kind));
            }
        }
        Ok(())
    }

    fn apply_directive(&mut self, line: &str) -> Result<()> {
        let (keyword, b) = next_element(line, false);
        let Some(b) = b else {
            return Err(Error::new(format!("Directive 'apply {}' requires an argument", keyword)));
        };
        match keyword {
            "account" => {
                let top = self.top_account();
                let acct = self.journal.find_account_from(top, b, true)?.unwrap();
                self.apply_stack.push(Application { label: "account".into(), value: ApplyValue::Account(acct), saved_year: None });
            }
            "tag" => self.apply_tag_directive(b)?,
            "fixed" | "rate" => {
                match pool::parse_price_directive(trim_ws(b), true, true)? {
                    Some((comm, point)) => self.apply_stack.push(Application {
                        label: "fixed".into(),
                        value: ApplyValue::Fixed(comm, point.price),
                        saved_year: None,
                    }),
                    None => return Err(Error::new("Error in fixed directive")),
                }
            }
            "year" => self.apply_year_directive(Some(b), true)?,
            _ => {}
        }
        Ok(())
    }

    fn apply_tag_directive(&mut self, line: &str) -> Result<()> {
        let mut tag = trim_ws(line).to_string();
        if !tag.contains(':') {
            self.journal.register_metadata(&tag, &Value::Null, None)?;
            tag = format!(":{}:", tag);
        } else if let Some(inner) = tag.strip_prefix(':') {
            let inner = inner.strip_suffix(':').unwrap_or(inner).to_string();
            for name in inner.split(':') {
                let name = name.trim();
                if !name.is_empty() {
                    self.journal.register_metadata(name, &Value::Null, None)?;
                }
            }
        } else {
            let name = tag[..tag.find(':').unwrap()].trim().to_string();
            if !name.is_empty() {
                self.journal.register_metadata(&name, &Value::Null, None)?;
            }
        }
        self.apply_stack.push(Application { label: "tag".into(), value: ApplyValue::Tag(tag), saved_year: None });
        Ok(())
    }

    pub(super) fn apply_year_directive(&mut self, line: Option<&str>, use_apply_stack: bool) -> Result<()> {
        let Some(line) = line else { return Err(Error::new("Directive 'apply year' requires an argument")) };
        let text = skip_ws(line);
        let Some(year) = parse_year(text) else {
            return Err(Error::new(format!("Argument '{}' not a valid year", text)));
        };
        if use_apply_stack {
            self.apply_stack.push(Application {
                label: "year".into(),
                value: ApplyValue::Year(datetime::epoch()),
                saved_year: datetime::year_directive(),
            });
        }
        datetime::set_year_directive(Some(year));
        if datetime::epoch().is_none() {
            if let Some(d) = Date::from_ymd(year, 12, 31) {
                datetime::set_epoch(Some(DateTime::from_date(d)));
            }
        }
        Ok(())
    }

    fn end_apply_directive(&mut self, kind: Option<&str>) -> Result<()> {
        let name = kind.and_then(|k| next_element(k, false).1).unwrap_or("");
        if self.apply_stack.len() <= 1 {
            return Err(Error::new(if name.is_empty() {
                "'end' or 'end apply' found, but no enclosing 'apply' directive".to_string()
            } else {
                format!("'end apply {}' found, but no enclosing 'apply' directive", name)
            }));
        }
        let front = self.apply_stack.last().unwrap();
        if !name.is_empty() && name != front.label {
            return Err(Error::new(format!(
                "'end apply {}' directive does not match 'apply {}' directive",
                name, front.label
            )));
        }
        if let ApplyValue::Year(epoch) = front.value {
            datetime::set_epoch(epoch);
            datetime::set_year_directive(front.saved_year);
        }
        self.apply_stack.pop();
        Ok(())
    }

    fn include_directive(&mut self, line: &str) -> Result<()> {
        if self.parents.len() > 100 {
            return Err(Error::new("Maximum include depth exceeded (100)"));
        }
        let mut line = line;
        if line.len() >= 2 && (line.starts_with('"') || line.starts_with('\'')) && line.as_bytes()[line.len() - 1] == line.as_bytes()[0] {
            line = &line[1..line.len() - 1];
        }
        let filename = if !line.starts_with(['/', '\\', '~']) {
            let parent = Path::new(&*self.pathname).parent().map(|p| p.to_path_buf()).unwrap_or_default();
            let base = if parent.as_os_str().is_empty() { super::current_dir() } else { parent };
            resolve_path(&base.join(line).to_string_lossy())
        } else {
            resolve_path(line)
        };
        let (base, comps): (PathBuf, Vec<String>) = if filename.has_root() {
            (
                PathBuf::from("/"),
                filename
                    .components()
                    .filter(|c| matches!(c, Component::Normal(_)))
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect(),
            )
        } else {
            (PathBuf::from("."), filename.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect())
        };
        let mut matched = Vec::new();
        expand_glob(&base, &comps, &mut matched);

        let mut found = false;
        for m in matched {
            let mstr = m.to_string_lossy().into_owned();
            if *self.pathname == *mstr {
                continue;
            }
            let data = std::fs::read(&m).unwrap_or_default();
            let saved_epoch = datetime::epoch();
            let saved_year = datetime::year_directive();
            let master = self.top_account();
            let mut parents = self.parents.clone();
            parents.push(self.location());
            let mut parent_apps = self.parent_apps.clone();
            parent_apps.extend(self.apply_stack.iter().cloned());
            let counts = {
                let mut child = Instance {
                    journal: &mut *self.journal,
                    settings: &mut *self.settings,
                    data,
                    pos: 0,
                    pathname: Rc::from(mstr.as_str()),
                    linenum: 0,
                    line_beg_pos: 0,
                    curr_pos: 0,
                    counts: Counts { errors: 0, count: 0, sequence: 1 },
                    apply_stack: vec![Application { label: "account".into(), value: ApplyValue::Account(master), saved_year: None }],
                    parent_apps,
                    parents,
                };
                child.parse();
                child.counts
            };
            datetime::set_epoch(saved_epoch);
            datetime::set_year_directive(saved_year);
            self.counts.errors += counts.errors;
            self.counts.count += counts.count;
            self.counts.sequence += counts.sequence;
            self.sync_location();
            found = true;
        }
        if !found {
            return Err(Error::new(format!("File to include was not found: {}", filename.display())));
        }
        Ok(())
    }
}

pub(super) fn auto_data(predicate: Expr, name: Option<String>) -> AutoData {
    AutoData {
        predicate,
        name,
        enabled: true,
        check_exprs: Vec::new(),
        deferred_notes: Vec::new(),
        scoped_to_account: None,
        active_post: None,
        memoized: Default::default(),
        try_quick_match: true,
    }
}
