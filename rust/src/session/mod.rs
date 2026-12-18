//! One invocation's state: the original's global scope, session and (top) report folded
//! together, since all three are created once in `main` and share one option namespace.

mod init;
mod normalize;
mod read;

use std::io::IsTerminal;

use crate::datetime::{self, Date, DateTime};
use crate::journal::Journal;
use crate::options::{formats, Options, BUDGET_NO_BUDGET};

pub use normalize::{day_of_week, lexical_cast_int, lexical_cast_long, stdin_columns};
pub use read::Failure;

/// Report-level fields the option handlers write besides option values.
#[derive(Clone)]
pub struct ReportState {
    /// Valuation moment (`--now`, or the day before `--end`).
    pub terminus: DateTime,
    /// Earliest begin date from `--begin`/`--period`, for budget periods.
    pub origin: Option<Date>,
    pub gain_from: Option<DateTime>,
    pub budget_flags: u8,
}

pub struct Session {
    pub opts: Options,
    pub journal: Journal,
    pub report: ReportState,
    /// `--file` arguments in order; the original keeps them on the option handler.
    pub data_files: Vec<String>,
    /// The next `--file` replaces the list instead of adding to it.
    pub flush_on_next_data_file: bool,
    pub ignore_diacritics: bool,
    /// `--price-exp` in seconds, set by `normalize_options`.
    pub quote_leeway: Option<i64>,
    /// Reports below the current one (the original `report_stack` minus its front).
    pub report_stack: Vec<(Options, ReportState)>,
    /// Text the command's output stream starts with (`--options`).
    pub output_prefix: std::cell::RefCell<String>,
}

impl Session {
    /// The objects `main` builds before reading any option: defaults from the original's
    /// option constructors, and the init file named by the early argv scan.
    pub fn new(init_file: Option<&str>) -> Session {
        let mut s = Session {
            opts: Options::new(),
            journal: Journal::new(),
            report: ReportState {
                terminus: datetime::current_time(),
                origin: None,
                gain_from: None,
                budget_flags: BUDGET_NO_BUDGET,
            },
            data_files: Vec::new(),
            flush_on_next_data_file: false,
            ignore_diacritics: false,
            quote_leeway: None,
            report_stack: Vec::new(),
            output_prefix: std::cell::RefCell::new(String::new()),
        };
        s.opts.set_value("price-exp", "24");
        for (name, value) in [
            ("abbrev-len", "2"),
            ("balance-format", formats::BALANCE_FORMAT),
            ("budget-format", formats::BUDGET_FORMAT),
            ("cleared-format", formats::CLEARED_FORMAT),
            ("csv-format", formats::CSV_FORMAT),
            ("group-title-format", formats::GROUP_TITLE_FORMAT),
            ("plot-amount-format", formats::PLOT_AMOUNT_FORMAT),
            ("plot-total-format", formats::PLOT_TOTAL_FORMAT),
            ("prices-format", formats::PRICES_FORMAT),
            ("pricedb-format", formats::PRICEDB_FORMAT),
            ("register-format", formats::REGISTER_FORMAT),
        ] {
            s.set_default(name, value);
        }
        if std::io::stdout().is_terminal() {
            let pager = match std::env::var("PAGER") {
                Ok(p) => Some(p),
                Err(_) => ["/opt/local/bin/less", "/usr/local/bin/less", "/usr/bin/less"]
                    .iter()
                    .any(|p| std::path::Path::new(p).exists())
                    .then(|| "less".to_string()),
            };
            if let Some(p) = pager {
                s.set_default("pager", &p);
                if std::env::var_os("LESS").is_none() {
                    std::env::set_var("LESS", "-FRSX");
                }
            }
        }
        if let Some(f) = init_file {
            s.set_default("init-file", f);
        }
        s
    }

    /// A copy of the current report's state, as `new report_t(report_stack.front())`.
    pub fn report_snapshot(&self) -> (Options, ReportState) {
        (self.opts.clone(), self.report.clone())
    }

    pub fn push_report(&mut self) {
        let snap = self.report_snapshot();
        self.report_stack.push(snap);
    }

    /// `push`: a copy of the current report goes under it, with any query arguments
    /// applied to the copy only.
    pub fn push_command(&mut self, args: &[String]) -> crate::error::Result<()> {
        let current = self.report_snapshot();
        let applied = self.parse_query_args(args, "#push");
        let pushed = self.report_snapshot();
        self.opts = current.0;
        self.report = current.1;
        applied?;
        self.report_stack.push(pushed);
        Ok(())
    }

    /// Drops the current report; popping the last one fails the original's assertion.
    pub fn pop_report(&mut self) -> crate::error::Result<()> {
        let (opts, report) = self.report_stack.pop().ok_or_else(|| crate::error::Error::new(crate::cli::msg::POP_EMPTY_STACK))?;
        self.opts.restore_scope(&opts, crate::options::Scope::Report);
        self.report = report;
        Ok(())
    }

    /// `on(none, value)` for an option without a handler body.
    fn set_default(&mut self, name: &str, value: &str) {
        let st = self.opts.state_mut(crate::options::id(name));
        st.handled = true;
        st.value = value.to_string();
        st.source = None;
    }
}
