//! Error and context strings of option processing, initialization and command dispatch.

pub const ERROR_PREFIX: &str = "Error: ";
pub const INIT_EXCEPTION_PREFIX: &str = "Exception during initialization: ";
pub const NO_JOURNAL: &str = "No journal file was specified (please use -f)";
pub const BAD_LEXICAL_CAST: &str = "bad lexical cast: source type value could not be interpreted as target";
pub const TRANSACTIONS_IN_PRICE_DB: &str = "Transactions not allowed in price history file";
pub const UNRECOGNIZED_HASH: &str = "Unrecognized hash type";
pub const STOI: &str = "stoi";
pub const BAD_BACKSLASH: &str = "Invalid use of backslash";
pub const VERSION_BANNER: &str = "Abacus 1.0.0-20260930 (Release), the command-line accounting tool
without support for gpg encrypted journals and without Python support

Internal snapshot for evaluation only.
";
pub const POP_EMPTY_STACK: &str =
    "Assertion failed in \"/opt/abacus/src/global.h\", line 129:void abacus::global_scope_t::pop_report(): !report_stack.empty()";

pub fn illegal_option_long(name: &str) -> String {
    format!("Illegal option --{}", name)
}

pub fn illegal_option_short(c: char) -> String {
    format!("Illegal option -{}", c)
}

/// The lone `-`: lower-case, and the `-` itself is printed after the dash.
pub fn illegal_option_dash() -> String {
    "illegal option --".to_string()
}

pub fn no_argument(desc: &str) -> String {
    format!("No argument provided for {}", desc)
}

pub fn while_parsing_option(name: &str) -> String {
    format!("While parsing option '{}'", name)
}

pub fn while_parsing_env(name: &str) -> String {
    format!("While parsing environment variable '{}'", name)
}

pub fn while_parsing_env_option(entry: &str) -> String {
    format!("While parsing environment variable option '{}':", entry)
}

pub fn unterminated_string(q: char) -> String {
    format!("Unterminated string, expected '{}'", q)
}

pub fn unrecognized_command(verb: &str) -> String {
    format!("Unrecognized command '{}'", verb)
}

pub fn init_file_not_found(path: &str) -> String {
    format!("Could not find specified init file \"{}\"", path)
}

pub fn transactions_in_init(path: &str) -> String {
    format!("Transactions found in initialization file '\"{}\"'", path)
}

pub fn price_db_not_found(path: &str) -> String {
    format!("Could not find specified price-db file \"{}\"", path)
}

pub fn cannot_begin(s: &str) -> String {
    format!("Could not determine beginning of period '{}'", s)
}

pub fn cannot_end(s: &str) -> String {
    format!("Could not determine end of period '{}'", s)
}

pub fn cannot_gain_date(s: &str) -> String {
    format!("Could not determine the gain reference date '{}'", s)
}

pub fn rewrite_needs_eq(opt: &str) -> String {
    format!("--{}-rewrite requires PATTERN=REPLACEMENT", opt)
}

pub fn unknown_truncation(s: &str) -> String {
    format!("Unrecognized truncation style: '{}'", s)
}

pub fn unknown_lot_policy(s: &str) -> String {
    format!("Unknown lot-matching policy '{}': must be 'fifo', 'lifo', or 'none'", s)
}

pub fn price_exp_missing() -> String {
    "Missing argument for --price-exp".to_string()
}

pub fn price_exp_bad_unit(c: char) -> String {
    format!("Invalid unit '{}' for --price-exp; expected s, m, h, d, or w", c)
}

pub fn price_exp_invalid(raw: &str) -> String {
    format!("Invalid value for --price-exp: {}", raw)
}

pub fn price_exp_negative(raw: &str) -> String {
    format!("--price-exp value must be non-negative: {}", raw)
}

pub fn price_exp_too_large(raw: &str) -> String {
    format!("--price-exp value too large: {}", raw)
}
