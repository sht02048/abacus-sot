//! `convert FILE.csv`: CSV rows printed as journal transactions, skipping rows already
//! in the journal (`convert.cc`).

use crate::error::{add_error_context, file_context, line_context, Error, Result};
use crate::value::Value;

use super::chain::{Ctx, PostHandler};
use super::csvread::{CsvReader, NO_ACCOUNT};
use super::lookup::lookup_probable_account;
use super::print::PrintXacts;

pub fn convert(cx: &mut Ctx, args: &[String]) -> Result<()> {
    let rep = cx.report;
    let path = args.first().ok_or_else(|| Error::new("Too few arguments to function"))?;
    let bucket_name = if rep.handled("account") { rep.opts.str("account")?.to_string() } else { "Equity:Unknown".to_string() };
    let bucket = cx.journal.find_account(&bucket_name)?;
    let unknown = cx.journal.find_account("Expenses:Unknown")?;
    let current_xacts = cx.journal.xact_list.clone();

    let abs = crate::textual::absolute(std::path::Path::new(path));
    if !abs.exists() || abs.is_dir() {
        return Err(Error::new(format!("Cannot read journal file \"{}\"", abs.display())));
    }
    let data = std::fs::read(&abs).map_err(|e| Error::new(e.to_string()))?;
    let pathname = abs.to_string_lossy().into_owned();

    let mut separator = b',';
    if rep.handled("csv-separator") {
        let sep = rep.opts.str("csv-separator")?;
        if sep == "\\t" || sep == "tab" {
            separator = b'\t';
        } else if let Some(&c) = sep.as_bytes().first() {
            separator = c;
        }
    }

    let mut reader = CsvReader::new(&data, &pathname, separator)?;
    let mut formatter = PrintXacts::raw(false);
    let result = (|| -> Result<()> {
        while let Some(xid) = reader.read_xact(cx.journal, bucket, rep.handled("rich-data"))? {
            let j = &mut *cx.journal;
            if rep.handled("invert") {
                for &p in &j.xacts[xid].posts {
                    let post = &mut j.posts[p];
                    let amount = post.amount.as_ref().ok_or_else(|| Error::new("Cannot negate an uninitialized amount"))?;
                    post.amount = Some(amount.negated());
                    post.cost = post.cost.as_ref().map(|a| a.negated());
                    post.given_cost = post.given_cost.as_ref().map(|a| a.negated());
                }
            }
            let reference = match j.xacts[xid].item.get_tag("UUID") {
                Some(t) => t.value.as_ref().map(|v| v.to_string()).unwrap_or_default(),
                None => crate::sha1::sha1_hex(reader.last_line.as_bytes()),
            };
            if j.checksum_map.contains_key(&reference) {
                continue;
            }
            if rep.handled("rich-data") && !j.xacts[xid].item.has_tag("UUID") {
                j.xacts[xid].item.set_tag("UUID", Some(Value::String(reference.clone())), true);
            }
            let first = j.xacts[xid].posts[0];
            if let Some(payee) = j.payee_uuid_mappings.get(&reference).cloned() {
                if let crate::journal::XactKind::Plain { payee: p, .. } = &mut j.xacts[xid].kind {
                    *p = payee.clone();
                }
                if j.posts[first].account == NO_ACCOUNT {
                    if let Some((_, a)) = j.payees_for_unknown_accounts.iter().find(|(m, _)| m.is_match(&payee)) {
                        j.posts[first].account = *a;
                    }
                }
            }
            if j.posts[first].account == NO_ACCOUNT {
                let matched = if rep.handled("auto-match") {
                    lookup_probable_account(j, j.xacts[xid].payee(), &current_xacts, Some(bucket)).1
                } else {
                    None
                };
                j.posts[first].account = matched.unwrap_or(unknown);
            }
            if !j.add_xact(xid)? {
                return Err(Error::new("Failed to finalize derived transaction (check commodities)"));
            }
            for p in cx.journal.xacts[xid].posts.clone() {
                formatter.handle(cx, p)?;
            }
        }
        formatter.flush(cx)
    })();
    if result.is_err() {
        add_error_context(&format!("While parsing file {}", file_context(&pathname, reader.linenum)));
        add_error_context("While parsing CSV line:");
        add_error_context(&line_context(&reader.last_line, 0, 0));
    }
    result
}
