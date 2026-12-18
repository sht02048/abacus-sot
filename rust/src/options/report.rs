//! `--options`: the options taking part in a report, scope by scope, as the original
//! `report_options` prints them before the command's output.

use super::{defs, desc, Options, Scope};

const GLOBAL: &[&str] = &[
    "args_only", "debug_", "init_file_", "script_", "trace_", "verbose", "verify", "verify_memory",
];

const SESSION: &[&str] = &[
    "account_value_expr_", "check_in_file_order", "check_payees", "commodity_value_expr_",
    "day_break", "time_round_", "download", "decimal_comma", "time_colon", "file_", "hashes_",
    "input_date_format_", "explicit", "master_account_", "pedantic", "pedantic_commodity",
    "permissive", "price_db_", "price_exp_", "recursive_aliases", "no_aliases", "strict",
    "strict_commodity", "value_expr_", "lot_matching_",
];

const REPORT: &[&str] = &[
    "abbrev_len_", "account_", "account_rewrite_", "actual", "add_budget", "align_intervals",
    "amount_", "amount_data", "anon", "append_format_", "auto_match", "aux_date", "average",
    "balance_format_", "base", "basis", "begin_", "both_directions", "budget", "budget_format_",
    "by_payee", "cleared", "cleared_format_", "color", "collapse", "collapse_if_",
    "collapse_if_zero", "columns_", "csv_format_", "csv_separator_", "current", "daily", "date_",
    "date_format_", "datetime_format_", "dc", "decimal_places_", "depth_", "deviation", "display_",
    "display_account_", "display_amount_", "display_total_", "dow", "empty", "end_", "equity",
    "exact", "exchange_", "flat", "force_color", "force_pager", "forecast_while_",
    "forecast_years_", "format_", "gain", "gain_since_", "generated", "group_by_",
    "group_by_cumulative", "group_title_format_", "head_", "immediate", "inject_", "invert",
    "latest", "limit_", "lisp_date_format_", "lot_dates", "lot_prices", "average_lot_prices",
    "lots_fifo", "lots_lifo", "lot_notes", "lots", "lots_actual", "market", "meta_", "monthly",
    "no_group_by", "no_pager", "no_rounding", "no_titles", "no_total", "now_", "only_", "output_",
    "pager_", "payee_", "payee_rewrite_", "pending", "percent", "period_", "period_shift_",
    "pivot_", "pivot_only_", "plot_amount_format_", "plot_total_format_", "prepend_format_",
    "prepend_width_", "price", "prices_format_", "pricedb_format_", "primary_date", "quantity",
    "quarterly", "raw", "real", "register_format_", "related", "related_all", "revalued",
    "revalued_only", "revalued_total_", "rich_data", "round", "seed_", "sort_", "sort_all_",
    "sort_xacts_", "start_of_week_", "subtotal", "tail_", "time_report", "total_", "total_data",
    "truncate_", "unbudgeted", "uncleared", "unrealized", "unrealized_gains_", "unrealized_losses_",
    "unround", "weekly", "wide", "yearly", "meta_width_", "date_width_", "payee_width_",
    "account_width_", "amount_width_", "total_width_", "values",
];

const RULE: &str = "===============================================================================\n";

fn report_scope(opts: &Options, scope: Scope, names: &[&str], out: &mut String) {
    for name in names {
        let Some(i) = defs().iter().position(|d| d.scope == scope && d.name == *name) else { continue };
        let st = opts.state(i);
        let (true, Some(source)) = (st.handled, &st.source) else { continue };
        out.push_str(&format!("{:>24}", desc(i)));
        if defs()[i].wants_arg {
            out.push_str(&format!(" = {:<42}", st.value));
        } else {
            out.push_str(&format!("{:<45}", " "));
        }
        out.push_str(source);
        out.push('\n');
    }
}

pub fn report_options(opts: &Options) -> String {
    let mut out = String::from(RULE);
    out.push_str("[Global scope options]\n");
    report_scope(opts, Scope::Global, GLOBAL, &mut out);
    out.push_str("\n[Session scope options]\n");
    report_scope(opts, Scope::Session, SESSION, &mut out);
    out.push_str("\n[Report scope options]\n");
    report_scope(opts, Scope::Report, REPORT, &mut out);
    out.push_str(RULE);
    out
}
