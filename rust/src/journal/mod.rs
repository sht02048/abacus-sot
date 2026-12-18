pub mod account;
pub mod auto;
pub mod finalize;
pub mod item;
pub mod lots;
pub mod post;
pub mod xact;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::commodity::{self, Commodity};
use crate::error::{file_context, warning, Error, Result};
use crate::expr::{CheckKind, Expr};
use crate::mask::Mask;
use crate::value::Value;

pub use account::Account;
pub use item::{Item, Position, State};
pub use post::Post;
pub use xact::{Xact, XactKind};

pub type PostId = usize;
pub type XactId = usize;
pub type AccountId = usize;

/// A journal object an expression can bind to (the original's scope objects).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObjRef {
    Post(PostId),
    Xact(XactId),
    Account(AccountId),
    /// The running report (`options`).
    Report,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CheckingStyle {
    #[default]
    Normal,
    Permissive,
    Warning,
    Error,
}

/// Where warnings say they happened: the file and line being parsed.
#[derive(Clone, Debug, Default)]
pub struct ParseLocation {
    pub pathname: String,
    pub linenum: usize,
}

impl ParseLocation {
    pub fn location(&self) -> String {
        file_context(&self.pathname, self.linenum)
    }
}

/// Everything read from the journal files. Objects live in arenas and refer to each other
/// by index; `xact_list`, `auto_xacts` and `period_xacts` hold the accepted ones in order.
#[derive(Default)]
pub struct Journal {
    pub accounts: Vec<Account>,
    pub posts: Vec<Post>,
    pub xacts: Vec<Xact>,
    pub xact_list: Vec<XactId>,
    pub auto_xacts: Vec<XactId>,
    pub period_xacts: Vec<XactId>,
    pub account_check_xacts: HashMap<AccountId, Vec<XactId>>,
    pub master: AccountId,
    pub bucket: Option<AccountId>,
    pub checking_style: CheckingStyle,
    pub commodity_checking_style: CheckingStyle,
    pub check_payees: bool,
    pub recursive_aliases: bool,
    pub no_aliases: bool,
    pub check_in_file_order: bool,
    pub use_aux_date: bool,
    pub known_tags: BTreeSet<String>,
    pub known_payees: BTreeSet<String>,
    pub account_aliases: BTreeMap<String, AccountId>,
    pub payee_alias_mappings: Vec<(Mask, String)>,
    pub payee_uuid_mappings: BTreeMap<String, String>,
    pub payee_rewrite_mappings: Vec<(Mask, String)>,
    pub account_rewrite_mappings: Vec<(Mask, String)>,
    pub payees_for_unknown_accounts: Vec<(Mask, AccountId)>,
    pub tag_check_exprs: Vec<(String, Expr, CheckKind)>,
    pub checksum_map: HashMap<String, XactId>,
    pub value_expr: Option<String>,
    pub lot_matching: lots::LotPolicy,
    /// `--day-break`: timelog entries are split at midnight.
    pub day_break: bool,
    /// `--time-round MINUTES` in seconds: timelog durations round up to it.
    pub time_round: i64,
    /// Set while reading; `None` outside parsing.
    pub current: Option<ParseLocation>,
}

impl Journal {
    pub fn new() -> Journal {
        let mut j = Journal::default();
        j.accounts.push(Account::default());
        j.master = 0;
        for t in ["Payee", "payee", "UUID", "Value", "Hash"] {
            j.known_tags.insert(t.to_string());
        }
        j
    }

    pub fn account(&self, id: AccountId) -> &Account {
        &self.accounts[id]
    }

    pub fn fullname(&self, id: AccountId) -> &str {
        &self.accounts[id].fullname
    }

    /// Finds or creates `name` (colon-separated) below `parent`.
    pub fn find_account_from(&mut self, parent: AccountId, name: &str, auto_create: bool) -> Result<Option<AccountId>> {
        if let Some(&id) = self.accounts[parent].children.get(name) {
            return Ok(Some(id));
        }
        let (first, rest) = match name.find(':') {
            Some(i) => (&name[..i], &name[i + 1..]),
            None => (name, ""),
        };
        if first.is_empty() {
            return Err(Error::new("Account name contains an empty sub-account name"));
        }
        let id = match self.accounts[parent].children.get(first) {
            Some(&id) => id,
            None => {
                if !auto_create {
                    return Ok(None);
                }
                let p = &self.accounts[parent];
                let fullname = if p.fullname.is_empty() { first.to_string() } else { format!("{}:{}", p.fullname, first) };
                let flags = p.flags & (account::ACCOUNT_TEMP | account::ACCOUNT_GENERATED);
                let acct = Account {
                    parent: Some(parent),
                    name: first.to_string(),
                    fullname,
                    depth: p.depth + 1,
                    flags,
                    ..Account::default()
                };
                let id = self.accounts.len();
                self.accounts.push(acct);
                self.accounts[parent].children.insert(first.to_string(), id);
                id
            }
        };
        if rest.is_empty() {
            Ok(Some(id))
        } else {
            self.find_account_from(id, rest, auto_create)
        }
    }

    pub fn find_account(&mut self, name: &str) -> Result<AccountId> {
        let m = self.master;
        Ok(self.find_account_from(m, name, true)?.expect("auto-created"))
    }

    /// Lookup without creating (used by expressions over an immutable journal).
    pub fn lookup_account(&self, name: &str) -> Option<AccountId> {
        let mut cur = self.master;
        if let Some(&id) = self.accounts[cur].children.get(name) {
            return Some(id);
        }
        for seg in name.split(':') {
            cur = *self.accounts[cur].children.get(seg)?;
        }
        Some(cur)
    }

    pub fn warn(&self, msg: &str) {
        match &self.current {
            Some(loc) => warning(&format!("{} {}", loc.location(), msg)),
            None => warning(msg),
        }
    }

    pub fn expand_aliases(&mut self, name: &str) -> Result<Option<AccountId>> {
        let mut result = None;
        if self.no_aliases {
            return Ok(result);
        }
        let original = name.to_string();
        let mut name = name.to_string();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut keep_expanding = true;
        loop {
            if self.account_aliases.is_empty() {
                keep_expanding = false;
            } else if let Some(&target) = self.account_aliases.get(&name) {
                if seen.contains(&name) {
                    return Err(Error::new(format!("Infinite recursion on alias expansion for {}", name)));
                }
                seen.insert(name.clone());
                result = Some(target);
                name = self.fullname(target).to_string();
            } else {
                let mut pos = 0;
                let mut found = false;
                while pos < name.len() {
                    let colon = name[pos..].find(':').map(|i| i + pos);
                    let comp_end = colon.unwrap_or(name.len());
                    let component = name[pos..comp_end].to_string();
                    if let (Some(&target_id), false) = (self.account_aliases.get(&component), seen.contains(&component)) {
                        let target = self.fullname(target_id).to_string();
                        let mut already_there = false;
                        if comp_end >= target.len() {
                            let start = comp_end - target.len();
                            if (start == 0 || name.as_bytes()[start - 1] == b':') && name[start..comp_end] == target {
                                already_there = true;
                            }
                        }
                        if !already_there {
                            seen.insert(component);
                            let mut new_name = name[..pos].to_string();
                            new_name.push_str(&target);
                            if let Some(c) = colon {
                                new_name.push_str(&name[c..]);
                            }
                            let id = self.find_account(&new_name)?;
                            result = Some(id);
                            name = self.fullname(id).to_string();
                            found = true;
                            break;
                        }
                    }
                    match colon {
                        Some(c) if self.recursive_aliases => pos = c + 1,
                        _ => break,
                    }
                }
                if !found {
                    keep_expanding = false;
                }
            }
            if !(keep_expanding && self.recursive_aliases) {
                break;
            }
        }
        if self.recursive_aliases && !seen.is_empty() && name == original {
            return Err(Error::new(format!("Infinite recursion on alias expansion for {}", name)));
        }
        Ok(result)
    }

    /// Resolves aliases, creates the account and enforces `--strict`/`--pedantic`.
    /// `post` is the posting being parsed (None for directives).
    pub fn register_account(&mut self, name: &str, post: Option<PostId>, master: AccountId) -> Result<AccountId> {
        let mut result = match self.expand_aliases(name)? {
            Some(id) => id,
            None => self.find_account_from(master, name, true)?.expect("auto-created"),
        };
        if self.accounts[result].name == "Unknown" {
            if let Some(pid) = post {
                if let Some(x) = self.posts[pid].xact {
                    let payee = self.xacts[x].payee().to_string();
                    if let Some((_, acct)) = self.payees_for_unknown_accounts.iter().find(|(m, _)| m.is_match(&payee)) {
                        result = *acct;
                    }
                }
            }
        }
        if matches!(self.checking_style, CheckingStyle::Warning | CheckingStyle::Error)
            && !self.accounts[result].has_flags(account::ACCOUNT_KNOWN)
        {
            match post {
                None => self.accounts[result].add_flags(account::ACCOUNT_KNOWN),
                Some(pid) if self.posts[pid].item.has_flags(item::ITEM_GENERATED) => {
                    self.accounts[result].add_flags(account::ACCOUNT_KNOWN)
                }
                Some(_) => {
                    let fname = self.fullname(result).to_string();
                    let b = fname.as_bytes();
                    let has_template = fname.contains("%(")
                        || (0..b.len().saturating_sub(1)).any(|i| b[i] == b'$' && (b[i + 1].is_ascii_alphabetic() || b[i + 1] == b'_'));
                    if has_template {
                        self.accounts[result].add_flags(account::ACCOUNT_KNOWN);
                    } else if self.checking_style == CheckingStyle::Warning {
                        self.warn(&format!("Unknown account '{}'", fname));
                    } else {
                        return Err(Error::new(format!("Unknown account '{}'", fname)));
                    }
                }
            }
        }
        Ok(result)
    }

    pub fn register_payee(&mut self, name: &str) -> String {
        if self.should_check_payees() && !self.known_payees.contains(name) {
            self.known_payees.insert(name.to_string());
        }
        name.to_string()
    }

    fn should_check_payees(&self) -> bool {
        self.check_payees && matches!(self.checking_style, CheckingStyle::Warning | CheckingStyle::Error)
    }

    pub fn validate_payee(&mut self, name_or_alias: &str) -> Result<String> {
        let payee = self
            .payee_alias_mappings
            .iter()
            .find(|(m, _)| m.is_match(name_or_alias))
            .map(|(_, p)| p.clone())
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| name_or_alias.to_string());
        if self.should_check_payees() && !self.known_payees.contains(&payee) {
            if self.checking_style == CheckingStyle::Warning {
                self.warn(&format!("Unknown payee '{}'", payee));
            } else {
                return Err(Error::new(format!("Unknown payee '{}'", payee)));
            }
        }
        Ok(payee)
    }

    /// `in_directive` is the original's `context.index() == 0` (declared, not used).
    pub fn register_commodity(&mut self, comm: &Commodity, in_directive: bool) -> Result<()> {
        let style = if self.commodity_checking_style != CheckingStyle::Normal {
            self.commodity_checking_style
        } else {
            self.checking_style
        };
        if matches!(style, CheckingStyle::Warning | CheckingStyle::Error) && !comm.has_flags(commodity::KNOWN) {
            if in_directive {
                comm.add_flags(commodity::KNOWN);
            } else if style == CheckingStyle::Warning {
                self.warn(&format!("Unknown commodity '{}'", comm.print(false)));
            } else {
                return Err(Error::new(format!("Unknown commodity '{}'", comm.print(false))));
            }
        }
        Ok(())
    }

    /// Checks a tag against the known set; `owner` is None for `tag` directives.
    pub fn register_metadata(&mut self, key: &str, value: &Value, owner: Option<ObjRef>) -> Result<()> {
        if matches!(self.checking_style, CheckingStyle::Warning | CheckingStyle::Error) && !self.known_tags.contains(key) {
            match owner {
                None => {
                    self.known_tags.insert(key.to_string());
                }
                Some(_) if self.checking_style == CheckingStyle::Warning => {
                    self.warn(&format!("Unknown metadata tag '{}'", key))
                }
                Some(_) => return Err(Error::new(format!("Unknown metadata tag '{}'", key))),
            }
        }
        if let (false, Some(obj)) = (value.is_null(), owner) {
            let checks: Vec<(Expr, CheckKind)> =
                self.tag_check_exprs.iter().filter(|(k, _, _)| k == key).map(|(_, e, c)| (e.clone(), *c)).collect();
            for (expr, kind) in checks {
                let holds = {
                    let mut env = crate::expr::Env::new(self);
                    env.push_obj(obj);
                    env.push_value(value.clone());
                    expr.calc(&mut env)?.to_boolean()?
                };
                if !holds {
                    let msg = format!("({}: {}): {}", key, value.to_string(), expr.print());
                    if kind == CheckKind::Assertion {
                        return Err(Error::new(format!("Metadata assertion failed for {}", msg)));
                    }
                    self.warn(&format!("Metadata check failed for {}", msg));
                }
            }
        }
        Ok(())
    }
}
