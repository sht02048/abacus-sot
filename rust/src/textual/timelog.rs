//! Timelog directives `i`/`I` (check in) and `o`/`O` (check out): each completed
//! check-in becomes a transaction with one posting of the elapsed seconds
//! (`timelog.cc`, `textual_directives.cc`).

use crate::amount::Amount;
use crate::datetime::{self, DateTime};
use crate::error::{Error, Result};
use crate::journal::item::{Position, State, ITEM_INFERRED};
use crate::journal::post::POST_IS_TIMELOG;
use crate::journal::{AccountId, ObjRef, Post, Xact, XactKind};

use super::{next_element, Instance};

#[derive(Clone)]
pub(super) struct TimeEvent {
    checkin: DateTime,
    completed: bool,
    account: Option<AccountId>,
    desc: String,
    note: String,
    position: Position,
}

/// The original keeps every line in one reused `std::string`; a clock line of exactly
/// 21 bytes reads its account from whatever earlier, longer lines left behind the
/// terminating NUL. `LineBuffer` replays that.
#[derive(Default)]
pub(super) struct LineBuffer {
    bytes: Vec<u8>,
}

/// libstdc++'s in-object capacity before the first heap allocation.
const SSO_CAPACITY: usize = 15;

impl LineBuffer {
    /// `getline` then `resize(len)`: `raw` is the line as read, `len` its trimmed length.
    pub(super) fn store(&mut self, raw: &[u8], len: usize) {
        let capacity = self.bytes.len().saturating_sub(1).max(SSO_CAPACITY);
        if raw.len() > capacity {
            let grown = raw.len().max(capacity * 2);
            self.bytes = vec![0; grown + 1];
        } else if self.bytes.is_empty() {
            self.bytes = vec![0; SSO_CAPACITY + 1];
        }
        self.bytes[..raw.len()].copy_from_slice(raw);
        self.bytes[raw.len()] = 0;
        self.bytes[len] = 0;
    }

    /// The NUL-terminated text starting at `at`.
    fn text_at(&self, at: usize) -> String {
        let tail = self.bytes.get(at..).unwrap_or(&[]);
        let end = tail.iter().position(|&b| b == 0).unwrap_or(tail.len());
        String::from_utf8_lossy(&tail[..end]).into_owned()
    }

    fn terminate(&mut self, at: usize) {
        if let Some(b) = self.bytes.get_mut(at) {
            *b = 0;
        }
    }
}

impl Instance<'_, '_> {
    fn clock_event(&mut self, line: &str, capitalized: bool) -> Result<TimeEvent> {
        if line.len() < 21 {
            return Err(Error::new("Clock-in/out directive is too short"));
        }
        let when_text = line.get(2..21).unwrap_or("").to_string();
        let tail = self.linebuf.text_at(22);
        let lead = tail.len() - tail.trim_start_matches([' ', '\t']).len();
        let p = &tail[lead..];
        let (account_name, rest) = next_element(p, true);
        let (desc, after) = match rest {
            Some(n) => {
                self.linebuf.terminate(22 + lead + account_name.len());
                let (desc, after) = next_element(n, true);
                if after.is_some() {
                    let at = 22 + (tail.len() - n.len()) + desc.len();
                    self.linebuf.terminate(at);
                }
                (desc.to_string(), after)
            }
            None => (String::new(), None),
        };
        let note = match after {
            Some(e) if e.starts_with(';') => super::skip_ws(&e[1..]).to_string(),
            _ => String::new(),
        };
        let account_name = account_name.to_string();
        let mut position = self.position();
        position.end_pos = self.curr_pos;
        position.end_line = self.linenum;
        let checkin = datetime::parse_datetime(&when_text).map_err(Error::new)?;
        let top = self.top_account();
        let account = self.journal.find_account_from(top, &account_name, true)?;
        Ok(TimeEvent { checkin, completed: capitalized, account, desc, note, position })
    }

    pub(super) fn clock_in_directive(&mut self, line: &str, capitalized: bool) -> Result<()> {
        let event = self.clock_event(line, capitalized)?;
        if self.timelog.iter().any(|t| t.account == event.account) {
            return Err(Error::new("Cannot double check-in to the same account"));
        }
        self.timelog.push(event);
        Ok(())
    }

    pub(super) fn clock_out_directive(&mut self, line: &str, capitalized: bool) -> Result<()> {
        let event = self.clock_event(line, capitalized)?;
        if self.timelog.is_empty() {
            return Err(Error::new("Timelog check-out event without a check-in"));
        }
        self.counts.count += self.clock_out(event)?;
        Ok(())
    }

    /// End of file: whatever is still checked in (and not in the future) is checked
    /// out now.
    pub(super) fn timelog_close(&mut self) -> Result<()> {
        if self.timelog.is_empty() {
            return Ok(());
        }
        let now = datetime::current_time();
        self.timelog.retain(|t| t.checkin <= now);
        let accounts: Vec<Option<AccountId>> = self.timelog.iter().map(|t| t.account).collect();
        for account in accounts {
            let position = self.timelog.first().map(|t| t.position.clone()).expect("an open check-in");
            let out = TimeEvent { checkin: now, completed: false, account, desc: String::new(), note: String::new(), position };
            self.counts.count += self.clock_out(out)?;
        }
        Ok(())
    }

    fn clock_out(&mut self, mut out: TimeEvent) -> Result<usize> {
        let mut event = if self.timelog.len() == 1 {
            self.timelog.pop().expect("one check-in")
        } else if self.timelog.is_empty() {
            return Err(Error::new("Timelog check-out event without a check-in"));
        } else if out.account.is_none() {
            return Err(Error::new("When multiple check-ins are active, checking out requires an account"));
        } else {
            match self.timelog.iter().position(|t| t.account == out.account) {
                Some(i) => self.timelog.remove(i),
                None => return Err(Error::new("Timelog check-out event does not match any current check-ins")),
            }
        };
        if out.checkin < event.checkin {
            return Err(Error::new("Timelog check-out date less than corresponding check-in"));
        }
        if !out.desc.is_empty() && event.desc.is_empty() {
            event.desc = std::mem::take(&mut out.desc);
        }
        if !out.note.is_empty() && event.note.is_empty() {
            event.note = out.note.clone();
        }
        if !self.journal.day_break {
            self.timelog_xact(&event, &out)?;
            return Ok(1);
        }
        let mut begin = event;
        let mut count = 0;
        while begin.checkin < out.checkin {
            let days_end = DateTime::from_date(begin.checkin.date().add_days(1));
            count += 1;
            if out.checkin <= days_end {
                self.timelog_xact(&begin, &out)?;
                break;
            }
            let mut end = out.clone();
            end.checkin = days_end;
            self.timelog_xact(&begin, &end)?;
            begin.checkin = days_end;
        }
        Ok(count)
    }

    fn timelog_xact(&mut self, start: &TimeEvent, end: &TimeEvent) -> Result<()> {
        let xid = self.journal.xacts.len();
        let mut xact = Xact::plain();
        xact.item.date = Some(start.checkin.date());
        xact.kind = XactKind::Plain { code: Some(end.desc.clone()), payee: start.desc.clone() };
        xact.item.pos = Some(start.position.clone());
        self.journal.xacts.push(xact);
        if !start.note.is_empty() {
            self.append_note(ObjRef::Xact(xid), &start.note, false)?;
        }

        let mut secs = end.checkin.seconds_since(start.checkin);
        let round = self.journal.time_round;
        if round > 0 && secs > 0 {
            secs = (secs + round - 1) / round * round;
        }
        let amount = Amount::parse_str(&format!("{}s", secs), 0).map_err(|e| Error::new(e.msg))?;
        let state = if end.completed { State::Cleared } else { State::Uncleared };

        let in_account = start.account.unwrap_or(self.journal.master);
        let pid = self.journal.posts.len();
        let mut post = Post::new(in_account);
        post.amount = Some(amount.clone());
        post.item.add_flags(POST_IS_TIMELOG);
        post.item.state = state;
        post.item.pos = Some(start.position.clone());
        post.xact = Some(xid);
        self.journal.posts.push(post);
        let name = self.journal.fullname(in_account).to_string();
        let master = self.journal.master;
        let account = self.journal.register_account(&name, Some(pid), master)?;
        self.journal.posts[pid].account = account;
        self.journal.xacts[xid].posts.push(pid);

        if let Some(bucket) = self.journal.bucket {
            let bid = self.journal.posts.len();
            let mut bp = Post::new(bucket);
            bp.amount = Some(amount.negated());
            bp.item.add_flags(POST_IS_TIMELOG | ITEM_INFERRED);
            bp.item.state = state;
            bp.xact = Some(xid);
            self.journal.posts.push(bp);
            self.journal.xacts[xid].posts.push(bid);
        }

        if !self.journal.add_xact(xid)? {
            return Err(Error::new("Failed to record 'out' timelog transaction"));
        }
        Ok(())
    }
}
