/// Byte cursor with the peek/get/unget/seek operations the original's stream parsers use.
#[derive(Clone, Debug)]
pub struct Cursor<'a> {
    pub buf: &'a [u8],
    pub pos: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(s: &'a str) -> Cursor<'a> {
        Cursor { buf: s.as_bytes(), pos: 0 }
    }

    pub fn from_bytes(buf: &'a [u8]) -> Cursor<'a> {
        Cursor { buf, pos: 0 }
    }

    pub fn eof(&self) -> bool {
        self.pos >= self.buf.len()
    }

    pub fn peek(&self) -> Option<u8> {
        self.buf.get(self.pos).copied()
    }

    pub fn get(&mut self) -> Option<u8> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    pub fn unget(&mut self) {
        if self.pos > 0 {
            self.pos -= 1;
        }
    }

    pub fn peek_next_nonws(&mut self) -> Option<u8> {
        while let Some(c) = self.peek() {
            if !is_space(c) {
                break;
            }
            self.pos += 1;
        }
        self.peek()
    }

    pub fn rest(&self) -> &'a [u8] {
        &self.buf[self.pos.min(self.buf.len())..]
    }

    /// Reads bytes while `cond` holds, stopping at newline and decoding backslash escapes
    /// the way the original `READ_INTO` macro does. Returns the next unread byte.
    pub fn read_into(&mut self, out: &mut Vec<u8>, cond: impl Fn(u8) -> bool) -> Option<u8> {
        loop {
            let Some(c) = self.peek() else { return None };
            if c == b'\n' || !cond(c) {
                return Some(c);
            }
            self.pos += 1;
            let mut v = c;
            if v == b'\\' {
                let Some(e) = self.get() else { return None };
                v = match e {
                    b'b' => 8,
                    b'f' => 12,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'v' => 11,
                    other => other,
                };
            }
            out.push(v);
        }
    }
}

pub fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 11 | 12)
}
