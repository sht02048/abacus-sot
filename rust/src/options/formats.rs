//! Default format strings and expressions the original's option handlers install.

pub const FLAT_TOTAL_EXPR: &str = concat!(
    "is_account & parent ? (has_children_to_display ? amount : total) : total"
);

pub const BALANCE_FORMAT: &str = concat!(
    "%(ansify_if(",
    "  justify(scrub(display_total), max(int(amount_width),20),",
    "          max(int(amount_width),20) + int(prepend_width), true, color,",
    "          true),",
    "            bold if should_bold))",
    "  %(!options.flat ? depth_spacer : \"\")",
    "%-(ansify_if(",
    "   ansify_if(partial_account(options.flat), blue if color),",
    "             bold if should_bold))\n%/",
    "%$1\n%/",
    "%(prepend_width ? \" \" * int(prepend_width) : \"\")",
    "%(\"-\" * max(int(amount_width),20))\n"
);

pub const BUDGET_FORMAT: &str = concat!(
    "%(justify(scrub(get_at(display_total, 0)), int(amount_width), -1, true, color))",
    " %(justify(-scrub(get_at(display_total, 1)), int(amount_width), ",
    "           int(amount_width) + 1 + int(amount_width), true, color))",
    " %(justify(scrub((get_at(display_total, 1) || 0) + ",
    "                 (get_at(display_total, 0) || 0)), int(amount_width), ",
    "           int(amount_width) + 1 + int(amount_width) + 1 + int(amount_width), ",
    "true, color))",
    " %(ansify_if(",
    "   justify((get_at(display_total, 1) and ",
    "            quantity(scrub(get_at(display_total, 1))) ? ",
    "            (100% * quantity(scrub(get_at(display_total, 0)))) / ",
    "             -quantity(scrub(get_at(display_total, 1))) : 0), ",
    "           5, -1, true, false),",
    "   magenta if (color and get_at(display_total, 1) and ",
    "               quantity(scrub(get_at(display_total, 1))) and ",
    "               (abs(quantity(scrub(get_at(display_total, 0))) / ",
    "                    quantity(scrub(get_at(display_total, 1)))) >= 1))))",
    "  %(!options.flat ? depth_spacer : \"\")",
    "%-(ansify_if(partial_account(options.flat), blue if color))\n",
    "%/%$1 %$2 %$3 %$4\n%/",
    "%(prepend_width ? \" \" * int(prepend_width) : \"\")",
    "%(\"-\" * int(amount_width)) %(\"-\" * int(amount_width))",
    " %(\"-\" * int(amount_width)) -----\n"
);

pub const CLEARED_FORMAT: &str = concat!(
    "%(justify(scrub(get_at(display_total, 0)), 16, 16 + int(prepend_width), ",
    " true, color))  %(justify(scrub(get_at(display_total, 1)), 18, ",
    " 36 + int(prepend_width), true, color))",
    "    %(justify(latest_cleared ? format_date(latest_cleared) : \"\",",
    " int(date_width)))",
    "    %(!options.flat ? depth_spacer : \"\")",
    "%-(ansify_if(partial_account(options.flat), blue if color))\n%/",
    "%$1  %$2    %$3\n%/",
    "%(prepend_width ? \" \" * int(prepend_width) : \"\")",
    "----------------  ------------------    %(\"-\" * int(date_width))\n"
);

pub const CSV_FORMAT: &str = concat!(
    "%(quoted(date)),",
    "%(quoted(code)),",
    "%(quoted(payee)),",
    "%(quoted(display_account)),",
    "%(quoted(commodity(scrub(display_amount)))),",
    "%(quoted(quantity(scrub(display_amount)))),",
    "%(quoted(cleared ? \"*\" : (pending ? \"!\" : \"\"))),",
    "%(quoted(join(note | xact.note)))\n"
);

pub const DC_AMOUNT_BASE: &str = concat!(
    "is_seq(amount) ? amount :",
    " (amount > 0 ? amount : 0, amount < 0 ? amount : 0)"
);

pub const DC_REGISTER_FORMAT: &str = concat!(
    "%(ansify_if(",
    "  ansify_if(justify(format_date(date), int(date_width)),",
    "            green if color and date > today),",
    "            bold if should_bold))",
    " %(ansify_if(",
    "   ansify_if(justify(truncated(payee, int(payee_width)), int(payee_width)), ",
    "             bold if color and !cleared and actual),",
    "             bold if should_bold))",
    " %(ansify_if(",
    "   ansify_if(justify(truncated(display_account, int(account_width), ",
    "                               int(abbrev_len)), int(account_width)),",
    "             blue if color),",
    "             bold if should_bold))",
    " %(ansify_if(",
    "   justify(scrub(abs(get_at(display_amount, 0) || 0)), int(amount_width), ",
    "           3 + int(meta_width) + int(date_width) + int(payee_width)",
    "             + int(account_width) + int(amount_width) + int(prepend_width),",
    "           true, color),",
    "           bold if should_bold))",
    " %(ansify_if(",
    "   justify(scrub(abs(get_at(display_amount, 1) || 0)), int(amount_width), ",
    "           4 + int(meta_width) + int(date_width) + int(payee_width)",
    "             + int(account_width) + int(amount_width) + int(amount_width) + ",
    "int(prepend_width),",
    "           true, color),",
    "           bold if should_bold))",
    " %(ansify_if(",
    "   justify(scrub((get_at(display_total, 0) || 0) + (get_at(display_total, ",
    "1) || 0)), ",
    "int(total_width), ",
    "           5 + int(meta_width) + int(date_width) + int(payee_width)",
    "             + int(account_width) + int(amount_width) + int(amount_width) + ",
    "int(total_width)",
    "             + int(prepend_width), true, color),",
    "           bold if should_bold))\n%/",
    "%(justify(\" \", int(date_width)))",
    " %(ansify_if(",
    "   justify(truncated(payee_changed ? payee : \" \", ",
    "                     int(payee_width)), int(payee_width)),",
    "             bold if should_bold))",
    " %$3 %$4 %$5 %$6\n"
);

pub const DC_BALANCE_FORMAT: &str = concat!(
    "%(ansify_if(",
    "  justify(scrub(abs(get_at(display_total, 0) || 0)), 14,",
    "          14 + int(prepend_width), true, color),",
    "            bold if should_bold)) ",
    "%(ansify_if(",
    "  justify(scrub(abs(get_at(display_total, 1) || 0)), 14,",
    "          14 + 1 + int(prepend_width) + int(total_width), true, color),",
    "            bold if should_bold)) ",
    "%(ansify_if(",
    "  justify(scrub((get_at(display_total, 0) || 0) + (get_at(display_total, 1) ",
    "|| 0)), 14,",
    "          14 + 2 + int(prepend_width) + int(total_width) + ",
    "int(total_width), true, color),",
    "            bold if should_bold))",
    "  %(!options.flat ? depth_spacer : \"\")",
    "%-(ansify_if(",
    "   ansify_if(partial_account(options.flat), blue if color),",
    "             bold if should_bold))\n%/",
    "%$1 %$2 %$3\n%/",
    "%(prepend_width ? \" \" * int(prepend_width) : \"\")",
    "-------------- -------------- --------------\n"
);

pub const DC_CSV_FORMAT: &str = concat!(
    "%(quoted(date)),",
    "%(quoted(code)),",
    "%(quoted(payee)),",
    "%(quoted(display_account)),",
    "%(quoted(commodity(scrub(",
    "get_at(display_amount, 0) || get_at(display_amount, 1) || 0)))),",
    "%(quoted(quantity(scrub(abs(get_at(display_amount, 0) || 0))))),",
    "%(quoted(quantity(scrub(abs(get_at(display_amount, 1) || 0))))),",
    "%(quoted(cleared ? \"*\" : (pending ? \"!\" : \"\"))),",
    "%(quoted(join(note | xact.note)))\n"
);

pub const GAIN_DISPLAY_AMOUNT: &str = concat!(
    "use_direct_amount ? amount :",
    " (is_seq(get_at(amount_expr, 0)) ?",
    "  (get_at(get_at(amount_expr, 0), 1) ?",
    "    market(get_at(get_at(amount_expr, 0), 0), value_date, exchange)",
    "    - get_at(get_at(amount_expr, 0), 1) :",
    "    get_at(get_at(amount_expr, 0), 0)) :",
    "  market(get_at(amount_expr, 0), value_date, exchange)",
    "  - get_at(amount_expr, 1))"
);

pub const GAIN_REVALUED_TOTAL: &str = concat!(
    "(market(get_at(total_expr, 0), value_date, exchange), ",
    "get_at(total_expr, 1))"
);

pub const GAIN_DISPLAY_TOTAL: &str = concat!(
    "use_direct_amount ? total_expr :",
    " market(get_at(total_expr, 0), value_date, exchange)",
    " - get_at(total_expr, 1)"
);

pub const GROUP_TITLE_FORMAT: &str = concat!(
    "%(value)\n"
);

pub const HISTORICAL_AMOUNT: &str = concat!(
    "nail_down(amount_expr, ",
    "market(amount_expr, value_date, exchange))"
);

pub const PERCENT_TOTAL: &str = concat!(
    "((is_account&display_parent&display_parent.total)?",
    "  percent(scrub(total), scrub(display_parent.total)):0)"
);

pub const PLOPEN_DISPLAY_AMOUNT: &str = concat!(
    "use_direct_amount ? amount :",
    " (is_seq(get_at(amount_expr, 0)) ?",
    "  (get_at(get_at(amount_expr, 0), 1) ?",
    "    market(get_at(get_at(amount_expr, 0), 0), today, exchange)",
    "    - get_at(get_at(amount_expr, 0), 1) :",
    "    get_at(get_at(amount_expr, 0), 0)) :",
    "  market(get_at(amount_expr, 0), today, exchange)",
    "  - get_at(amount_expr, 1))"
);

pub const PLOPEN_DISPLAY_TOTAL: &str = concat!(
    "use_direct_amount ? total_expr :",
    " market(get_at(total_expr, 0), today, exchange)",
    " - get_at(total_expr, 1)"
);

pub const PLOT_AMOUNT_FORMAT: &str = concat!(
    "%(format_date(date, \"%Y-%m-%d\")) %(quantity(scrub(display_amount)))\n"
);

pub const PLOT_TOTAL_FORMAT: &str = concat!(
    "%(format_date(date, \"%Y-%m-%d\")) %(quantity(scrub(display_total)))\n"
);

pub const PRICES_FORMAT: &str = concat!(
    "%(date) %-8(display_account) %(justify(scrub(",
    "options.average or options.deviation ? display_total : display_amount), 12, ",
    "    2 + 9 + 8 + 12, true, color))\n"
);

pub const PRICEDB_FORMAT: &str = concat!(
    "P %(datetime) %(display_account) %(scrub(display_amount))\n"
);

pub const REGISTER_FORMAT: &str = concat!(
    "%(ansify_if(",
    "  ansify_if(justify(format_date(date), int(date_width)),",
    "            green if color and date > today),",
    "            bold if should_bold))",
    " %(ansify_if(",
    "   ansify_if(justify(truncated(payee, int(payee_width)), int(payee_width)), ",
    "             bold if color and !cleared and actual),",
    "             bold if should_bold))",
    " %(ansify_if(",
    "   ansify_if(justify(truncated(display_account, int(account_width), ",
    "                               int(abbrev_len)), int(account_width)),",
    "             blue if color),",
    "             bold if should_bold))",
    " %(ansify_if(",
    "   justify(scrub(display_amount), int(amount_width), ",
    "           3 + int(meta_width) + int(date_width) + int(payee_width)",
    "             + int(account_width) + int(amount_width) + int(prepend_width),",
    "           true, color),",
    "           bold if should_bold))",
    " %(ansify_if(",
    "   justify(scrub(display_total), int(total_width), ",
    "           4 + int(meta_width) + int(date_width) + int(payee_width)",
    "             + int(account_width) + int(amount_width) + int(total_width)",
    "             + int(prepend_width), true, color),",
    "           bold if should_bold))\n%/",
    "%(justify(\" \", int(date_width)))",
    " %(ansify_if(",
    "   justify(truncated(payee_changed ? payee : \" \", ",
    "                     int(payee_width)), int(payee_width)),",
    "             bold if should_bold))",
    " %$3 %$4 %$5\n"
);

pub const TIME_REPORT_FORMAT: &str = concat!(
    "%(ansify_if(justify(earliest_checkin ? ",
    "     format_datetime(earliest_checkin) : \"\", 19, -1, true),",
    "     bold if latest_checkout_cleared))  ",
    "%(ansify_if(justify(latest_checkout ? ",
    "     format_datetime(latest_checkout) : \"\", 19, -1, true), ",
    "     bold if latest_checkout_cleared)) ",
    "%(latest_checkout_cleared ? \"*\" : \" \")  ",
    "%(ansify_if(",
    "  justify(scrub(display_total), 8,",
    "          8 + 4 + 19 * 2, true, color), bold if should_bold))",
    "  %(!options.flat ? depth_spacer : \"\")",
    "%-(ansify_if(",
    "   ansify_if(partial_account(options.flat), blue if color),",
    "             bold if should_bold))\n%/",
    "%$1  %$2  %$3\n%/",
    "%(prepend_width ? \" \" * int(prepend_width) : \"\")",
    "--------------------------------------------------\n"
);

pub const PERCENT_MARKET_TOTAL: &str = concat!(
    "(__tmp = market(display_parent.total, value_date, exchange);",
    " ((is_account & display_parent & __tmp) ?",
    "   percent(scrub(market(total, value_date, exchange)), ",
    "           scrub(__tmp)) : 0))"
);
