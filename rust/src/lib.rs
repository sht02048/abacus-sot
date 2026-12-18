pub mod amount;
pub mod amount_parse;
pub mod amount_print;
pub mod annotate;
pub mod balance;
pub mod bigint;
pub mod cli;
pub mod commands;
pub mod commodity;
pub mod cursor;
pub mod datetime;
pub mod error;
pub mod expr;
pub mod format;
pub mod history;
pub mod journal;
pub mod mask;
pub mod options;
pub mod period;
pub mod pool;
pub mod query;
pub mod rational;
pub mod regex;
pub mod report;
pub mod session;
pub mod sha1;
pub mod textual;
pub mod times;
pub mod unistring;
pub mod value;

pub fn run(args: Vec<String>) -> i32 {
    cli::run(args)
}

#[cfg(test)]
mod amount_tests;
