//! What turning each option on does (the original `DO()`/`DO_()` bodies). Options without
//! an entry here only record their value.

use super::{defs, desc, formats, id};
use crate::cli::msg;
use crate::commodity;
use crate::datetime::{self, Date, DateTime};
use crate::error::{Error, Result};
use crate::journal::CheckingStyle;
use crate::mask::Mask;
use crate::session::Session;
use crate::times::DateInterval;

pub const BUDGET_NO_BUDGET: u8 = 0x00;
pub const BUDGET_BUDGETED: u8 = 0x01;
pub const BUDGET_UNBUDGETED: u8 = 0x02;
pub const BUDGET_WRAP_VALUES: u8 = 0x04;

fn iso(d: Date) -> String {
    d.format("%Y-%m-%d")
}

impl Session {
    /// `HANDLER(name).on(whence[, value])`: runs the option's side effects, then marks it
    /// handled. For an option with an argument the value is stored unless the handler
    /// already changed it.
    pub fn option_on(&mut self, name: &str, whence: Option<&str>, value: Option<&str>) -> Result<()> {
        self.option_on_id(id(name), whence, value)
    }

    pub(crate) fn option_on_id(&mut self, i: usize, whence: Option<&str>, value: Option<&str>) -> Result<()> {
        match value {
            Some(v) => {
                let before = self.opts.state(i).value.clone();
                self.thunk(i, whence, Some(v))?;
                let st = self.opts.state_mut(i);
                if st.value == before {
                    st.value = v.to_string();
                }
                st.handled = true;
                st.source = whence.map(str::to_string);
            }
            None => {
                self.thunk(i, whence, None)?;
                let st = self.opts.state_mut(i);
                st.handled = true;
                st.source = whence.map(str::to_string);
            }
        }
        Ok(())
    }

    /// The entry used by option processing (`option_t::handler`): an option that takes an
    /// argument must get one; a flag ignores any value it is given.
    pub(crate) fn option_handler(&mut self, i: usize, whence: &str, arg: Option<&str>) -> Result<()> {
        if defs()[i].wants_arg {
            match arg {
                Some(a) => self.option_on_id(i, Some(whence), Some(a)),
                None => Err(Error::new(msg::no_argument(&desc(i)))),
            }
        } else {
            self.option_on_id(i, Some(whence), None)
        }
    }

    fn other_on(&mut self, name: &str, whence: Option<&str>, value: &str) -> Result<()> {
        self.option_on(name, whence, Some(value))
    }

    fn flag_on(&mut self, name: &str, whence: Option<&str>) -> Result<()> {
        self.option_on(name, whence, None)
    }

    fn combine(&mut self, i: usize, sep_open: bool, s: &str) {
        let st = self.opts.state_mut(i);
        if st.handled {
            st.value = if sep_open { format!("({})&({})", st.value, s) } else { format!("{} {}", st.value, s) };
        }
    }

    fn thunk(&mut self, i: usize, w: Option<&str>, s: Option<&str>) -> Result<()> {
        // A flag turned on with a value, or a valued option turned on without one, reaches
        // the original's empty base-class handler.
        if defs()[i].wants_arg != s.is_some() {
            return Ok(());
        }
        let s = s.unwrap_or("");
        match defs()[i].name {
            // global
            "init_file_" | "args_only" | "debug_" | "options" | "script_" | "trace_" | "verbose" | "verify"
            | "verify_memory" => {}
            "version" => {
                use std::io::Write;
                let mut out = std::io::stdout();
                let _ = out.write_all(msg::VERSION_BANNER.as_bytes());
                let _ = out.flush();
                std::process::exit(0);
            }
            "help" => crate::cli::visit_man_page(),

            // session
            "check_in_file_order" => self.journal.check_in_file_order = true,
            "check_payees" => self.journal.check_payees = true,
            "decimal_comma" => commodity::set_decimal_comma_by_default(true),
            "time_colon" => commodity::set_time_colon_by_default(true),
            "file_" => {
                if self.flush_on_next_data_file {
                    self.data_files.clear();
                    self.flush_on_next_data_file = false;
                }
                self.data_files.push(s.to_string());
            }
            "hashes_" => {
                if !matches!(s, "sha512" | "SHA512" | "sha512_half" | "SHA512_Half") {
                    return Err(Error::new(msg::UNRECOGNIZED_HASH));
                }
            }
            "input_date_format_" => datetime::set_input_date_format(s),
            "pedantic" => {
                self.journal.checking_style = CheckingStyle::Error;
                self.journal.commodity_checking_style = CheckingStyle::Error;
            }
            "pedantic_commodity" => self.journal.commodity_checking_style = CheckingStyle::Error,
            "permissive" => self.journal.checking_style = CheckingStyle::Permissive,
            "strict" => {
                self.journal.checking_style = CheckingStyle::Warning;
                self.journal.commodity_checking_style = CheckingStyle::Warning;
            }
            "strict_commodity" => {
                if self.journal.commodity_checking_style != CheckingStyle::Error {
                    self.journal.commodity_checking_style = CheckingStyle::Warning;
                }
            }
            "recursive_aliases" => self.journal.recursive_aliases = true,
            "no_aliases" => self.journal.no_aliases = true,
            "lot_matching_" => {
                if !matches!(s, "fifo" | "lifo" | "none") {
                    return Err(Error::new(msg::unknown_lot_policy(s)));
                }
            }

            // report
            "account_rewrite_" | "payee_rewrite_" => {
                let which = if defs()[i].name == "account_rewrite_" { "account" } else { "payee" };
                let Some((pat, repl)) = s.split_once('=') else {
                    return Err(Error::new(msg::rewrite_needs_eq(which)));
                };
                let entry = (Mask::new(pat)?, repl.to_string());
                if which == "account" {
                    self.journal.account_rewrite_mappings.push(entry);
                } else {
                    self.journal.payee_rewrite_mappings.push(entry);
                }
            }
            "actual" => self.other_on("limit", w, "actual")?,
            "add_budget" => self.report.budget_flags |= BUDGET_BUDGETED | BUDGET_UNBUDGETED,
            "amount_" | "total_" | "display_account_" | "display_amount_" | "display_total_" => {
                if let Some(e) = self.opts.state_mut(i).expr.as_mut() {
                    e.append(s);
                }
            }
            "average" => {
                self.flag_on("empty", w)?;
                self.other_on("display-total", w, "count>0?(display_total/count):0")?;
            }
            "basis" => {
                self.flag_on("revalued", w)?;
                self.opts.expr_mut("amount").set_base_expr("rounded(cost)");
            }
            "begin_" => {
                if let Some(dt) = datetime::try_parse_datetime(s) {
                    self.other_on("limit", w, &format!("datetime>=to_datetime(\"{}\")", dt.written()))?;
                    self.widen_origin(dt.date());
                    return Ok(());
                }
                let interval = DateInterval::parse(s)?;
                let Some(mut begin) = interval.begin() else {
                    return Err(Error::new(msg::cannot_begin(s)));
                };
                if !interval.range.is_some_and(|r| r.begin_has_year()) && begin > datetime::current_date() {
                    begin = begin.add_years(-1);
                }
                self.other_on("limit", w, &format!("date>=[{}]", iso(begin)))?;
                self.widen_origin(begin);
            }
            "budget" => self.report.budget_flags |= BUDGET_BUDGETED,
            "cleared" => self.other_on("limit", w, "cleared")?,
            "collapse" => self.other_on("display", w, "post|depth<=1")?,
            "collapse_if_zero" => self.flag_on("collapse", w)?,
            "current" => self.other_on("limit", w, &format!("date<=[{}]", iso(datetime::current_date())))?,
            "daily" => self.other_on("period", w, "daily")?,
            "dc" => {
                self.opts.expr_mut("amount").set_base_expr(formats::DC_AMOUNT_BASE);
                self.other_on("register-format", None, formats::DC_REGISTER_FORMAT)?;
                self.other_on("balance-format", None, formats::DC_BALANCE_FORMAT)?;
                self.other_on("csv-format", None, formats::DC_CSV_FORMAT)?;
            }
            "depth_" => self.other_on("display", w, &format!("depth<={}", s))?,
            "deviation" => self.other_on("display-total", w, "display_amount-display_total")?,
            "display_" | "limit_" | "only_" => self.combine(i, true, s),
            "end_" => {
                if let Some(dt) = datetime::try_parse_datetime(s) {
                    self.other_on("limit", w, &format!("datetime<to_datetime(\"{}\")", dt.written()))?;
                    self.report.terminus = DateTime::from_unix(dt.unix() - 1);
                    return Ok(());
                }
                let Some(end) = DateInterval::parse(s)?.begin() else {
                    return Err(Error::new(msg::cannot_end(s)));
                };
                self.other_on("limit", w, &format!("date<[{}]", iso(end)))?;
                self.report.terminus = DateTime::from_date(end.add_days(-1));
            }
            "exchange_" => self.flag_on("market", w)?,
            "flat" => self.other_on("total", w, formats::FLAT_TOTAL_EXPR)?,
            "gain" => {
                self.flag_on("revalued", w)?;
                self.opts.expr_mut("amount").set_base_expr("(amount, cost)");
                self.other_on("display-amount", w, formats::GAIN_DISPLAY_AMOUNT)?;
                self.other_on("revalued-total", w, formats::GAIN_REVALUED_TOTAL)?;
                self.other_on("display-total", w, formats::GAIN_DISPLAY_TOTAL)?;
            }
            "gain_since_" => {
                let Some(d) = DateInterval::parse(s)?.begin() else {
                    return Err(Error::new(msg::cannot_gain_date(s)));
                };
                self.report.gain_from = Some(DateTime::from_date(d));
            }
            "historical" => {
                self.flag_on("market", w)?;
                self.other_on("amount", w, formats::HISTORICAL_AMOUNT)?;
            }
            "ignore_diacritics" => self.ignore_diacritics = true,
            "invert" => {
                self.other_on("display-amount", w, "-display_amount")?;
                self.other_on("display-total", w, "-display_total")?;
            }
            "average_lot_prices" => {
                self.flag_on("lot-prices", w)?;
                self.other_on("display-amount", w, "averaged_lots(display_amount)")?;
                self.other_on("display-total", w, "averaged_lots(display_total)")?;
            }
            "lots_fifo" | "lots_lifo" => {
                let f = if defs()[i].name == "lots_fifo" { "fifo_lots" } else { "lifo_lots" };
                self.flag_on("lot-prices", w)?;
                self.flag_on("lot-dates", w)?;
                self.other_on("display-amount", w, &format!("{}(display_amount)", f))?;
                self.other_on("display-total", w, &format!("{}(display_total)", f))?;
            }
            "market" => {
                self.flag_on("revalued", w)?;
                self.other_on("display-amount", w, "market(display_amount, value_date, exchange)")?;
                self.other_on("display-total", w, "market(display_total, value_date, exchange)")?;
            }
            "monthly" => self.other_on("period", w, "monthly")?,
            "no_color" => self.opts.off("color"),
            "no_group_by" => self.opts.off("group-by"),
            "no_revalued" => self.opts.off("revalued"),
            "now_" => {
                let when = match datetime::try_parse_datetime(s) {
                    Some(dt) => dt,
                    None => match DateInterval::parse(s)?.begin() {
                        Some(d) => DateTime::from_date(d),
                        None => return Err(Error::new(msg::cannot_begin(s))),
                    },
                };
                datetime::set_epoch(Some(when));
                self.report.terminus = when;
            }
            "no_pager" => self.opts.off("pager"),
            "pending" => self.other_on("limit", w, "pending")?,
            "percent" => self.other_on("total", w, formats::PERCENT_TOTAL)?,
            "period_" => self.combine(i, false, s),
            "plopen" => {
                self.opts.expr_mut("amount").set_base_expr("(amount, cost)");
                self.other_on("display-amount", w, formats::PLOPEN_DISPLAY_AMOUNT)?;
                self.other_on("display-total", w, formats::PLOPEN_DISPLAY_TOTAL)?;
            }
            "price" => self.opts.expr_mut("amount").set_base_expr("price"),
            "quantity" => {
                self.opts.off("revalued");
                self.opts.expr_mut("amount").set_base_expr("amount");
                self.opts.expr_mut("total").set_base_expr("total");
            }
            "quarterly" => self.other_on("period", w, "quarterly")?,
            "real" => self.other_on("limit", w, "real")?,
            "related_all" => self.flag_on("related", w)?,
            "sort_" => self.opts.off("sort-all"),
            "sort_all_" => {
                self.other_on("sort", w, s)?;
                self.opts.off("sort-xacts");
            }
            "sort_xacts_" => self.opts.off("sort-all"),
            "time_report" => self.other_on("balance-format", None, formats::TIME_REPORT_FORMAT)?,
            "truncate_" => {
                let style = match s {
                    "leading" => crate::format::Elision::Leading,
                    "middle" => crate::format::Elision::Middle,
                    "trailing" => crate::format::Elision::Trailing,
                    _ => return Err(Error::new(msg::unknown_truncation(s))),
                };
                crate::format::truncate::set_default_style(style);
            }
            "unbudgeted" => self.report.budget_flags |= BUDGET_UNBUDGETED,
            "uncleared" => self.other_on("limit", w, "uncleared|pending")?,
            "round" => {
                self.other_on("amount", w, "roundto_commodity(amount_expr)")?;
                self.other_on("total", w, "roundto_commodity(total_expr)")?;
            }
            "unround" => {
                self.other_on("amount", w, "unrounded(amount_expr)")?;
                self.other_on("total", w, "unrounded(total_expr)")?;
            }
            "weekly" => self.other_on("period", w, "weekly")?,
            "wide" => self.other_on("columns", w, "132")?,
            "yearly" => self.other_on("period", w, "yearly")?,
            _ => {}
        }
        Ok(())
    }

    fn widen_origin(&mut self, d: Date) {
        if self.report.origin.is_none_or(|o| d < o) {
            self.report.origin = Some(d);
        }
    }
}
