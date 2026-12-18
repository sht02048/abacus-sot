use crate::datetime::{self, DateTime};
use crate::error::{error_context, Error, Result};
use crate::journal::{CheckingStyle, Journal};
use crate::textual::{read_journal_file, ReadError, ReadSettings};
use crate::times::DateInterval;

/// The options this stage understands; ticket 02 replaces this with the full option table.
#[derive(Default)]
pub struct Options {
    pub files: Vec<String>,
    pub checking_style: CheckingStyle,
    pub permissive: bool,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub period: Option<DateInterval>,
}

fn takes_value(name: &str) -> bool {
    matches!(
        name,
        "file" | "now" | "input-date-format" | "period" | "forecast" | "begin" | "end" | "limit" | "display" | "sort"
            | "format" | "date-format" | "columns" | "depth" | "price-db" | "init-file" | "exchange" | "budget-format"
            | "register-format" | "balance-format" | "print-format" | "account" | "start-of-week"
    )
}

fn short_name(c: char) -> Option<&'static str> {
    Some(match c {
        'f' => "file",
        'p' => "period",
        'b' => "begin",
        'e' => "end",
        'l' => "limit",
        'd' => "display",
        'S' => "sort",
        'F' => "format",
        'X' => "exchange",
        _ => return None,
    })
}

fn apply_option(opts: &mut Options, name: &str, value: Option<&str>) -> Result<()> {
    match name {
        "file" => opts.files.push(value.unwrap_or("").to_string()),
        "now" => {
            let d = datetime::parse_date(value.unwrap_or("")).map_err(Error::new)?;
            datetime::set_epoch(Some(DateTime::from_date(d)));
        }
        "input-date-format" => datetime::set_input_date_format(value.unwrap_or("")),
        "strict" => opts.checking_style = CheckingStyle::Warning,
        "pedantic" => opts.checking_style = CheckingStyle::Error,
        "permissive" => {
            opts.checking_style = CheckingStyle::Permissive;
            opts.permissive = true;
        }
        "period" => opts.period = Some(DateInterval::parse(value.unwrap_or(""))?),
        _ => {}
    }
    Ok(())
}

pub fn parse_args(args: &[String]) -> Result<Options> {
    let mut opts = Options::default();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        i += 1;
        if let Some(long) = a.strip_prefix("--") {
            if long.is_empty() {
                opts.args.extend(args[i..].iter().cloned());
                break;
            }
            let (name, inline) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (long, None),
            };
            let value = if takes_value(name) && inline.is_none() {
                let v = args.get(i).cloned();
                i += 1;
                v
            } else {
                inline
            };
            apply_option(&mut opts, name, value.as_deref())?;
        } else if a.len() > 1 && a.starts_with('-') {
            let c = a[1..].chars().next().unwrap();
            if let Some(name) = short_name(c) {
                let value = if a.len() > 2 {
                    Some(a[2..].to_string())
                } else {
                    let v = args.get(i).cloned();
                    i += 1;
                    v
                };
                apply_option(&mut opts, name, value.as_deref())?;
            }
        } else if opts.command.is_none() {
            opts.command = Some(a.clone());
        } else {
            opts.args.push(a.clone());
        }
    }
    Ok(opts)
}

fn report_error(e: &Error) {
    let ctx = error_context();
    if !ctx.is_empty() {
        eprintln!("{}", ctx);
    }
    eprintln!("Error: {}", e.msg);
}

/// Reads every `-f` file in order, stopping at the first one with parse errors.
pub fn read_journal(opts: &Options) -> std::result::Result<Journal, i32> {
    let mut journal = Journal::new();
    journal.checking_style = opts.checking_style;
    let mut style = opts.checking_style;
    let mut hook = |j: &mut Journal, name: &str, _value: Option<&str>| -> Result<bool> {
        match name {
            "strict" => style = CheckingStyle::Warning,
            "pedantic" => style = CheckingStyle::Error,
            "permissive" => style = CheckingStyle::Permissive,
            _ => return Ok(false),
        }
        j.checking_style = style;
        Ok(true)
    };
    let mut settings = ReadSettings { no_assertions: opts.permissive, option_hook: Some(&mut hook) };
    if opts.files.is_empty() {
        report_error(&Error::new("No journal file was specified (please use -f)"));
        return Err(1);
    }
    for f in &opts.files {
        match read_journal_file(&mut journal, f, &mut settings) {
            Ok(_) => {}
            Err(ReadError::Count(n)) => return Err(n as i32),
            Err(ReadError::Fatal(e)) => {
                report_error(&e);
                return Err(1);
            }
        }
    }
    Ok(journal)
}

pub fn run(args: Vec<String>) -> i32 {
    let opts = match parse_args(&args) {
        Ok(o) => o,
        Err(e) => {
            report_error(&e);
            return 1;
        }
    };
    if opts.command.is_none() {
        return 0;
    }
    match read_journal(&opts) {
        Ok(_journal) => 0,
        Err(code) => code,
    }
}
