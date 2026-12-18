//! Option lookup tables transcribed from the original `lookup_option` functions, in their
//! original order: the first entry that matches wins.

use super::Scope;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    /// `OPT`: the exact name.
    Opt,
    /// `OPT_ALT`: the name or an alternative.
    Alt(&'static str),
    /// `OPT_`: the name, or the first letter alone.
    Short,
    /// `OPT_CH`: the case letter alone.
    Ch,
}

/// (switch case letter, match kind, internal name; a trailing `_` means it takes an argument)
pub(super) type Entry = (char, Kind, &'static str);

pub(super) const GLOBAL_LOOKUP: &[Entry] = &[
    ('a', Kind::Opt, "args_only"),
    ('d', Kind::Opt, "debug_"),
    ('h', Kind::Short, "help"),
    ('i', Kind::Short, "init_file_"),
    ('o', Kind::Opt, "options"),
    ('s', Kind::Opt, "script_"),
    ('t', Kind::Opt, "trace_"),
    ('v', Kind::Short, "verbose"),
    ('v', Kind::Opt, "verify"),
    ('v', Kind::Opt, "verify_memory"),
    ('v', Kind::Opt, "version"),
];

pub(super) const SESSION_LOOKUP: &[Entry] = &[
    ('Q', Kind::Ch, "download"),
    ('Z', Kind::Ch, "price_exp_"),
    ('a', Kind::Opt, "account_value_expr_"),
    ('c', Kind::Opt, "check_in_file_order"),
    ('c', Kind::Opt, "check_payees"),
    ('c', Kind::Opt, "commodity_value_expr_"),
    ('d', Kind::Opt, "download"),
    ('d', Kind::Opt, "decimal_comma"),
    ('d', Kind::Opt, "day_break"),
    ('e', Kind::Opt, "explicit"),
    ('f', Kind::Short, "file_"),
    ('g', Kind::Short, "getquote_"),
    ('h', Kind::Opt, "hashes_"),
    ('i', Kind::Opt, "input_date_format_"),
    ('l', Kind::Alt("leeway_"), "price_exp_"),
    ('l', Kind::Opt, "lot_matching_"),
    ('m', Kind::Opt, "master_account_"),
    ('n', Kind::Opt, "no_aliases"),
    ('p', Kind::Opt, "price_db_"),
    ('p', Kind::Opt, "price_exp_"),
    ('p', Kind::Opt, "pedantic"),
    ('p', Kind::Opt, "pedantic_commodity"),
    ('p', Kind::Opt, "permissive"),
    ('r', Kind::Opt, "recursive_aliases"),
    ('s', Kind::Opt, "strict"),
    ('s', Kind::Opt, "strict_commodity"),
    ('t', Kind::Opt, "time_colon"),
    ('t', Kind::Opt, "time_round_"),
    ('v', Kind::Opt, "value_expr_"),
];

pub(super) const REPORT_LOOKUP: &[Entry] = &[
    ('%', Kind::Ch, "percent"),
    ('A', Kind::Ch, "average"),
    ('B', Kind::Ch, "basis"),
    ('C', Kind::Ch, "cleared"),
    ('D', Kind::Ch, "daily"),
    ('E', Kind::Ch, "empty"),
    ('F', Kind::Ch, "format_"),
    ('G', Kind::Ch, "gain"),
    ('H', Kind::Ch, "historical"),
    ('I', Kind::Ch, "price"),
    ('J', Kind::Ch, "total_data"),
    ('L', Kind::Ch, "actual"),
    ('M', Kind::Ch, "monthly"),
    ('O', Kind::Ch, "quantity"),
    ('P', Kind::Ch, "by_payee"),
    ('R', Kind::Ch, "real"),
    ('S', Kind::Ch, "sort_"),
    ('T', Kind::Ch, "total_"),
    ('U', Kind::Ch, "uncleared"),
    ('V', Kind::Ch, "market"),
    ('W', Kind::Ch, "weekly"),
    ('X', Kind::Ch, "exchange_"),
    ('Y', Kind::Ch, "yearly"),
    ('a', Kind::Opt, "abbrev_len_"),
    ('a', Kind::Short, "account_"),
    ('a', Kind::Opt, "account_rewrite_"),
    ('a', Kind::Opt, "actual"),
    ('a', Kind::Opt, "add_budget"),
    ('a', Kind::Opt, "amount_"),
    ('a', Kind::Opt, "amount_data"),
    ('a', Kind::Alt("actual_dates"), "primary_date"),
    ('a', Kind::Opt, "align_intervals"),
    ('a', Kind::Opt, "anon"),
    ('a', Kind::Opt, "append_format_"),
    ('a', Kind::Alt("ansi"), "color"),
    ('a', Kind::Opt, "auto_match"),
    ('a', Kind::Opt, "aux_date"),
    ('a', Kind::Opt, "average"),
    ('a', Kind::Opt, "account_width_"),
    ('a', Kind::Opt, "amount_width_"),
    ('a', Kind::Opt, "average_lot_prices"),
    ('b', Kind::Opt, "balance_format_"),
    ('b', Kind::Opt, "base"),
    ('b', Kind::Opt, "basis"),
    ('b', Kind::Short, "begin_"),
    ('b', Kind::Opt, "bold_if_"),
    ('b', Kind::Opt, "both_directions"),
    ('b', Kind::Opt, "budget"),
    ('b', Kind::Opt, "budget_format_"),
    ('b', Kind::Opt, "by_payee"),
    ('c', Kind::Opt, "csv_format_"),
    ('c', Kind::Opt, "csv_separator_"),
    ('c', Kind::Alt("change"), "gain"),
    ('c', Kind::Opt, "cleared"),
    ('c', Kind::Opt, "cleared_format_"),
    ('c', Kind::Opt, "collapse"),
    ('c', Kind::Opt, "collapse_if_"),
    ('c', Kind::Opt, "collapse_if_zero"),
    ('c', Kind::Opt, "color"),
    ('c', Kind::Opt, "columns_"),
    ('c', Kind::Alt("cost"), "basis"),
    ('c', Kind::Short, "current"),
    ('c', Kind::Opt, "count"),
    ('d', Kind::Opt, "daily"),
    ('d', Kind::Opt, "date_"),
    ('d', Kind::Opt, "date_format_"),
    ('d', Kind::Opt, "datetime_format_"),
    ('d', Kind::Opt, "dc"),
    ('d', Kind::Opt, "decimal_places_"),
    ('d', Kind::Opt, "depth_"),
    ('d', Kind::Opt, "deviation"),
    ('d', Kind::Alt("detail"), "rich_data"),
    ('d', Kind::Short, "display_"),
    ('d', Kind::Opt, "display_account_"),
    ('d', Kind::Opt, "display_amount_"),
    ('d', Kind::Opt, "display_total_"),
    ('d', Kind::Alt("days_of_week"), "dow"),
    ('d', Kind::Opt, "date_width_"),
    ('e', Kind::Opt, "empty"),
    ('e', Kind::Short, "end_"),
    ('e', Kind::Opt, "equity"),
    ('e', Kind::Opt, "exact"),
    ('e', Kind::Opt, "exchange_"),
    ('e', Kind::Alt("effective"), "aux_date"),
    ('f', Kind::Opt, "flat"),
    ('f', Kind::Alt("forecast_"), "forecast_while_"),
    ('f', Kind::Opt, "forecast_years_"),
    ('f', Kind::Opt, "format_"),
    ('f', Kind::Opt, "force_color"),
    ('f', Kind::Opt, "force_pager"),
    ('f', Kind::Alt("first_"), "head_"),
    ('g', Kind::Opt, "gain"),
    ('g', Kind::Opt, "gain_since_"),
    ('g', Kind::Opt, "group_by_"),
    ('g', Kind::Opt, "group_by_cumulative"),
    ('g', Kind::Opt, "group_title_format_"),
    ('g', Kind::Opt, "generated"),
    ('h', Kind::Opt, "head_"),
    ('h', Kind::Opt, "historical"),
    ('i', Kind::Opt, "invert"),
    ('i', Kind::Opt, "inject_"),
    ('i', Kind::Opt, "ignore_diacritics"),
    ('i', Kind::Opt, "immediate"),
    ('j', Kind::Ch, "amount_data"),
    ('l', Kind::Short, "limit_"),
    ('l', Kind::Opt, "latest"),
    ('l', Kind::Opt, "lisp_date_format_"),
    ('l', Kind::Opt, "lot_dates"),
    ('l', Kind::Opt, "lot_prices"),
    ('l', Kind::Alt("lot_tags"), "lot_notes"),
    ('l', Kind::Opt, "lots"),
    ('l', Kind::Opt, "lots_actual"),
    ('l', Kind::Opt, "lots_fifo"),
    ('l', Kind::Opt, "lots_lifo"),
    ('l', Kind::Alt("last_"), "tail_"),
    ('m', Kind::Opt, "market"),
    ('m', Kind::Opt, "monthly"),
    ('m', Kind::Opt, "meta_"),
    ('m', Kind::Opt, "meta_width_"),
    ('n', Kind::Ch, "collapse"),
    ('n', Kind::Opt, "no_color"),
    ('n', Kind::Opt, "no_group_by"),
    ('n', Kind::Opt, "no_pager"),
    ('n', Kind::Opt, "no_revalued"),
    ('n', Kind::Opt, "no_rounding"),
    ('n', Kind::Opt, "no_titles"),
    ('n', Kind::Opt, "no_total"),
    ('n', Kind::Opt, "now_"),
    ('o', Kind::Opt, "only_"),
    ('o', Kind::Short, "output_"),
    ('p', Kind::Opt, "pager_"),
    ('p', Kind::Opt, "payee_"),
    ('p', Kind::Opt, "payee_rewrite_"),
    ('p', Kind::Opt, "pending"),
    ('p', Kind::Opt, "percent"),
    ('p', Kind::Short, "period_"),
    ('p', Kind::Alt("period_sort_"), "sort_xacts_"),
    ('p', Kind::Opt, "pivot_"),
    ('p', Kind::Opt, "pivot_only_"),
    ('p', Kind::Opt, "plopen"),
    ('p', Kind::Opt, "plot_amount_format_"),
    ('p', Kind::Opt, "plot_total_format_"),
    ('p', Kind::Opt, "price"),
    ('p', Kind::Opt, "prices_format_"),
    ('p', Kind::Opt, "pricedb_format_"),
    ('p', Kind::Opt, "primary_date"),
    ('p', Kind::Opt, "payee_width_"),
    ('p', Kind::Opt, "period_shift_"),
    ('p', Kind::Opt, "prepend_format_"),
    ('p', Kind::Opt, "prepend_width_"),
    ('q', Kind::Opt, "quantity"),
    ('q', Kind::Opt, "quarterly"),
    ('r', Kind::Opt, "raw"),
    ('r', Kind::Opt, "real"),
    ('r', Kind::Opt, "register_format_"),
    ('r', Kind::Short, "related"),
    ('r', Kind::Opt, "related_all"),
    ('r', Kind::Opt, "revalued"),
    ('r', Kind::Opt, "revalued_only"),
    ('r', Kind::Opt, "revalued_total_"),
    ('r', Kind::Opt, "rich_data"),
    ('r', Kind::Opt, "round"),
    ('s', Kind::Opt, "sort_"),
    ('s', Kind::Opt, "sort_all_"),
    ('s', Kind::Opt, "sort_xacts_"),
    ('s', Kind::Short, "subtotal"),
    ('s', Kind::Opt, "start_of_week_"),
    ('s', Kind::Opt, "seed_"),
    ('t', Kind::Ch, "amount_"),
    ('t', Kind::Opt, "tail_"),
    ('t', Kind::Opt, "total_"),
    ('t', Kind::Opt, "total_data"),
    ('t', Kind::Opt, "truncate_"),
    ('t', Kind::Opt, "total_width_"),
    ('t', Kind::Opt, "time_report"),
    ('u', Kind::Opt, "unbudgeted"),
    ('u', Kind::Opt, "uncleared"),
    ('u', Kind::Opt, "unrealized"),
    ('u', Kind::Opt, "unrealized_gains_"),
    ('u', Kind::Opt, "unrealized_losses_"),
    ('u', Kind::Opt, "unround"),
    ('v', Kind::Alt("value"), "market"),
    ('v', Kind::Opt, "values"),
    ('w', Kind::Opt, "weekly"),
    ('w', Kind::Short, "wide"),
    ('y', Kind::Ch, "date_format_"),
    ('y', Kind::Opt, "yearly"),
];

pub(super) fn table(scope: Scope) -> &'static [Entry] {
    match scope {
        Scope::Global => GLOBAL_LOOKUP,
        Scope::Session => SESSION_LOOKUP,
        Scope::Report => REPORT_LOOKUP,
    }
}

/// `is_eq`: `-` in `p` matches `_` in `n`, and a trailing `_` in `n` is optional.
pub(super) fn is_eq(p: &[u8], n: &str) -> bool {
    let n = n.as_bytes();
    let mut i = 0;
    while i < p.len() && i < n.len() {
        if !(p[i] == b'-' && n[i] == b'_') && p[i] != n[i] {
            return false;
        }
        i += 1;
    }
    (i == p.len() && i == n.len()) || (i == p.len() && i + 1 == n.len() && n[i] == b'_')
}

fn wants_arg(name: &str) -> bool {
    name.ends_with('_')
}

/// One scope's `lookup_option(p)`; returns the matching internal name.
pub(super) fn lookup(scope: Scope, p: &[u8]) -> Option<&'static str> {
    let first = *p.first()? as char;
    let one = p.len() == 1;
    for &(case, kind, name) in table(scope) {
        if case != first {
            continue;
        }
        let short = one || (wants_arg(name) && p.len() == 2 && p[1] == b'_');
        let hit = match kind {
            Kind::Opt => is_eq(p, name),
            Kind::Alt(alt) => is_eq(p, name) || is_eq(p, alt),
            Kind::Short => short || is_eq(p, name),
            Kind::Ch => short,
        };
        if hit {
            return Some(name);
        }
    }
    None
}
