use std::cmp::Ordering;
use std::rc::Rc;

use crate::datetime::{parse_date, Date};
use crate::error::{Error, Result};
use crate::value::Value;

pub const ITEM_NORMAL: u32 = 0x00;
pub const ITEM_GENERATED: u32 = 0x01;
pub const ITEM_TEMP: u32 = 0x02;
pub const ITEM_NOTE_ON_NEXT_LINE: u32 = 0x04;
pub const ITEM_INFERRED: u32 = 0x08;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Uncleared,
    Cleared,
    Pending,
}

/// Source span of an item: byte offsets into the file and 1-based line numbers.
#[derive(Clone, Debug, Default)]
pub struct Position {
    pub pathname: Rc<str>,
    pub beg_pos: u64,
    pub beg_line: usize,
    pub end_pos: u64,
    pub end_line: usize,
    pub sequence: usize,
}

#[derive(Clone, Debug)]
pub struct TagData {
    pub value: Option<Value>,
    /// Set when the tag came from a note comment (print skips re-emitting it).
    pub from_note: bool,
}

/// Tags kept in case-insensitive key order, as the original's metadata map.
#[derive(Clone, Debug, Default)]
pub struct Metadata {
    entries: Vec<(String, TagData)>,
}

fn icmp(a: &str, b: &str) -> Ordering {
    let la = a.bytes().map(|c| c.to_ascii_lowercase());
    let lb = b.bytes().map(|c| c.to_ascii_lowercase());
    la.cmp(lb)
}

impl Metadata {
    pub fn iter(&self) -> impl Iterator<Item = &(String, TagData)> {
        self.entries.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut (String, TagData)> {
        self.entries.iter_mut()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, key: &str) -> Option<&TagData> {
        self.entries.iter().find(|(k, _)| icmp(k, key) == Ordering::Equal).map(|(_, v)| v)
    }

    pub fn remove(&mut self, key: &str) {
        self.entries.retain(|(k, _)| icmp(k, key) != Ordering::Equal);
    }

    /// Inserts or (when `overwrite`) replaces a tag; returns the stored entry.
    pub fn set(&mut self, key: &str, value: Option<Value>, overwrite: bool) -> &mut TagData {
        let data = match value {
            Some(Value::Null) => None,
            Some(Value::String(s)) if s.is_empty() => None,
            v => v,
        };
        match self.entries.binary_search_by(|(k, _)| icmp(k, key)) {
            Ok(i) => {
                if overwrite {
                    self.entries[i].1 = TagData { value: data, from_note: false };
                }
                &mut self.entries[i].1
            }
            Err(i) => {
                self.entries.insert(i, (key.to_string(), TagData { value: data, from_note: false }));
                &mut self.entries[i].1
            }
        }
    }
}

/// State shared by transactions and postings (the original `item_t`).
#[derive(Clone, Debug, Default)]
pub struct Item {
    pub flags: u32,
    pub state: State,
    pub date: Option<Date>,
    pub date_aux: Option<Date>,
    pub note: Option<String>,
    pub metadata: Option<Metadata>,
    pub pos: Option<Position>,
}

impl Item {
    pub fn has_flags(&self, f: u32) -> bool {
        self.flags & f == f
    }

    pub fn has_any(&self, f: u32) -> bool {
        self.flags & f != 0
    }

    pub fn add_flags(&mut self, f: u32) {
        self.flags |= f;
    }

    pub fn drop_flags(&mut self, f: u32) {
        self.flags &= !f;
    }

    pub fn set_tag(&mut self, key: &str, value: Option<Value>, overwrite: bool) -> &mut TagData {
        self.metadata.get_or_insert_with(Metadata::default).set(key, value, overwrite)
    }

    pub fn get_tag(&self, key: &str) -> Option<&TagData> {
        self.metadata.as_ref().and_then(|m| m.get(key))
    }

    pub fn has_tag(&self, key: &str) -> bool {
        self.get_tag(key).is_some()
    }

    /// The `[date]` / `[date=aux]` part of a note, honoured only before any colon.
    pub fn parse_note_dates(&mut self, p: &str) -> Result<()> {
        let d = p.trim_start_matches([' ', '\t', ';']);
        if let Some(b) = d.find('[') {
            let after = &d[b + 1..];
            let next_ok = after.starts_with(|c: char| c.is_ascii_digit() || c == '=');
            if next_ok && !d[..b].contains(':') {
                if let Some(e) = after.find(']') {
                    if e < 256 {
                        let mut buf = &after[..e];
                        if let Some(eq) = buf.find('=') {
                            self.date_aux = Some(parse_date(&buf[eq + 1..]).map_err(Error::new)?);
                            buf = &buf[..eq];
                        }
                        if !buf.is_empty() {
                            self.date = Some(parse_date(buf).map_err(Error::new)?);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// One parsed tag from a note: either `:a:b:` names or a `Key:`/`Key::` setting.
pub enum ParsedTag {
    Names(Vec<String>),
    Setting { key: String, field: String, by_value: bool },
}

/// Splits a note body into tag settings the way `parse_metadata_tags` does.
pub fn scan_metadata_tags(p: &str) -> Vec<ParsedTag> {
    let p = p.trim_start_matches([' ', '\t', ';']);
    let mut out = Vec::new();
    if !p.contains(':') {
        return out;
    }
    let bytes = p.as_bytes();
    let mut pos = 0;
    let mut first = true;
    while pos < bytes.len() {
        while pos < bytes.len() && (bytes[pos] == b' ' || bytes[pos] == b'\t') {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let mut end = pos;
        while end < bytes.len() && bytes[end] != b' ' && bytes[end] != b'\t' {
            end += 1;
        }
        let token = &p[pos..end];
        if token.len() < 2 {
            pos = end;
            continue;
        }
        if token.starts_with(':') && token.ends_with(':') {
            let inner = &token[1..token.len() - 1];
            out.push(ParsedTag::Names(inner.split(':').filter(|s| !s.is_empty()).map(String::from).collect()));
        } else if first && token.ends_with(':') {
            let by_value = token.as_bytes()[token.len() - 2] == b':';
            let key = token[..token.len() - if by_value { 2 } else { 1 }].to_string();
            let field = p[end..].trim().to_string();
            out.push(ParsedTag::Setting { key, field, by_value });
            break;
        }
        first = false;
        pos = end;
    }
    out
}
