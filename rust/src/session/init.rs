//! Startup: environment variables, then the init file (the original global scope constructor).

use std::path::Path;

use crate::cli::msg;
use crate::error::Error;
use crate::options::{process_environment, process_option, Scope, JOURNAL_SCOPES};

use super::{Failure, Session};

fn join(base: &str, parts: &[&str]) -> String {
    let mut p = Path::new(base).to_path_buf();
    for part in parts {
        p.push(part);
    }
    p.to_string_lossy().into_owned()
}

impl Session {
    /// Builds the session and applies `ABACUS_*` variables and the init file, unless
    /// `--args-only` was seen by the early argv scan.
    pub fn initialize(
        init_file: Option<&str>,
        args_only: bool,
        env: &[(String, String)],
    ) -> std::result::Result<Session, Failure> {
        let mut s = Session::new(init_file);
        if args_only {
            s.opts.off("price-db");
        } else {
            s.flush_on_next_data_file = true;
            s.read_environment_settings(env)?;
            s.flush_on_next_data_file = true;
            s.read_init(env)?;
        }
        Ok(s)
    }

    fn read_environment_settings(&mut self, env: &[(String, String)]) -> std::result::Result<(), Failure> {
        process_environment(self, env, "ABACUS_", &[Scope::Global])?;
        process_environment(self, env, "ABACUS_", JOURNAL_SCOPES)?;
        let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        for (old, new, option, scopes) in [
            ("ABACUS", "ABACUS_FILE", "file", JOURNAL_SCOPES),
            ("ABACUS_INIT", "ABACUS_INIT_FILE", "init-file", &[Scope::Global][..]),
            ("PRICE_HIST", "ABACUS_PRICE_DB", "price-db", JOURNAL_SCOPES),
            ("PRICE_EXP", "ABACUS_PRICE_EXP", "price-exp", JOURNAL_SCOPES),
        ] {
            if let Some(v) = get(old) {
                if get(new).is_none() {
                    process_option(self, "environ", option, scopes, Some(&v), old)?;
                }
            }
        }
        Ok(())
    }

    /// Reads the first init file found: `--init-file`/`ABACUS_INIT_FILE` (must exist), else
    /// `$XDG_CONFIG_HOME/abacus/abacusrc`, `~/.config/abacus/abacusrc`, `~/.abacusrc`, `./.abacusrc`.
    fn read_init(&mut self, env: &[(String, String)]) -> std::result::Result<(), Failure> {
        let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        let init_file = if self.opts.handled("init-file") {
            let f = self.opts.str("init-file")?.to_string();
            if !Path::new(&f).exists() {
                return Err(Failure::Error(Error::new(msg::init_file_not_found(&f))));
            }
            f
        } else {
            let mut f = String::new();
            if let Some(x) = get("XDG_CONFIG_HOME") {
                f = join(&x, &["abacus", "abacusrc"]);
            }
            if !Path::new(&f).exists() {
                if let Some(home) = get("HOME") {
                    f = join(&home, &[".config", "abacus", "abacusrc"]);
                    if !Path::new(&f).exists() {
                        f = join(&home, &[".abacusrc"]);
                    }
                }
                if !Path::new(&f).exists() {
                    f = "./.abacusrc".to_string();
                }
            }
            f
        };
        if Path::new(&init_file).exists() {
            let count = self.read_file(&init_file)?;
            if count > 0 || !self.journal.auto_xacts.is_empty() || !self.journal.period_xacts.is_empty() {
                return Err(Failure::Error(Error::new(msg::transactions_in_init(&init_file))));
            }
        }
        Ok(())
    }
}
