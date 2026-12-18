pub mod amount;
pub mod amount_parse;
pub mod amount_print;
pub mod annotate;
pub mod balance;
pub mod bigint;
pub mod commodity;
pub mod cursor;
pub mod datetime;
pub mod history;
pub mod pool;
pub mod rational;

pub fn run(_args: Vec<String>) -> i32 {
    0
}

#[cfg(test)]
mod amount_tests;
