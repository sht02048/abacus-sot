use std::fmt;

#[derive(Clone, Debug)]
enum ClassItem {
    Range(char, char),
    Digit(bool),
    Word(bool),
    Space(bool),
}

#[derive(Clone, Debug)]
enum Inst {
    Char(char),
    Any,
    Class(Vec<ClassItem>, bool),
    Split(usize, usize),
    Jmp(usize),
    Save(usize),
    Start,
    End,
    WordB(bool),
    Match,
}

#[derive(Clone, Debug)]
enum Node {
    Char(char),
    Any,
    Class(Vec<ClassItem>, bool),
    Start,
    End,
    WordB(bool),
    Group(Box<Node>, Option<usize>),
    Alt(Vec<Node>),
    Seq(Vec<Node>),
    Repeat(Box<Node>, u32, Option<u32>, bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegexError(pub String);

impl fmt::Display for RegexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Backtracking regex over Unicode scalar values with the Perl syntax subset journals use.
#[derive(Clone, Debug)]
pub struct Regex {
    prog: Vec<Inst>,
    icase: bool,
    groups: usize,
}

struct Parser<'a> {
    chars: &'a [char],
    pos: usize,
    groups: usize,
}

fn err(msg: &str) -> RegexError {
    RegexError(msg.to_string())
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn alt(&mut self) -> Result<Node, RegexError> {
        let mut alts = vec![self.seq()?];
        while self.peek() == Some('|') {
            self.pos += 1;
            alts.push(self.seq()?);
        }
        Ok(if alts.len() == 1 { alts.pop().unwrap() } else { Node::Alt(alts) })
    }

    fn seq(&mut self) -> Result<Node, RegexError> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            let atom = self.quantifier(atom)?;
            items.push(atom);
        }
        Ok(Node::Seq(items))
    }

    fn number(&mut self) -> Option<u32> {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        if start == self.pos {
            return None;
        }
        self.chars[start..self.pos].iter().collect::<String>().parse().ok()
    }

    fn quantifier(&mut self, atom: Node) -> Result<Node, RegexError> {
        let mut atom = atom;
        loop {
            let (min, max) = match self.peek() {
                Some('*') => {
                    self.pos += 1;
                    (0, None)
                }
                Some('+') => {
                    self.pos += 1;
                    (1, None)
                }
                Some('?') => {
                    self.pos += 1;
                    (0, Some(1))
                }
                Some('{') => {
                    let save = self.pos;
                    self.pos += 1;
                    let Some(min) = self.number() else {
                        self.pos = save;
                        return Ok(atom);
                    };
                    let max = if self.peek() == Some(',') {
                        self.pos += 1;
                        self.number()
                    } else {
                        Some(min)
                    };
                    if self.peek() != Some('}') {
                        self.pos = save;
                        return Ok(atom);
                    }
                    self.pos += 1;
                    (min, max)
                }
                _ => return Ok(atom),
            };
            if matches!(atom, Node::Start | Node::End) {
                return Err(err("Nothing to repeat"));
            }
            let mut greedy = true;
            if self.peek() == Some('?') {
                self.pos += 1;
                greedy = false;
            } else if self.peek() == Some('+') {
                self.pos += 1;
            }
            atom = Node::Repeat(Box::new(atom), min, max, greedy);
        }
    }

    fn escape_class(c: char) -> Option<ClassItem> {
        match c {
            'd' => Some(ClassItem::Digit(true)),
            'D' => Some(ClassItem::Digit(false)),
            'w' => Some(ClassItem::Word(true)),
            'W' => Some(ClassItem::Word(false)),
            's' => Some(ClassItem::Space(true)),
            'S' => Some(ClassItem::Space(false)),
            _ => None,
        }
    }

    fn escape_char(c: char) -> char {
        match c {
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            'f' => '\x0c',
            'v' => '\x0b',
            'e' => '\x1b',
            'a' => '\x07',
            other => other,
        }
    }

    fn atom(&mut self) -> Result<Node, RegexError> {
        let c = self.peek().unwrap();
        self.pos += 1;
        match c {
            '.' => Ok(Node::Any),
            '^' => Ok(Node::Start),
            '$' => Ok(Node::End),
            '(' => {
                let mut capture = true;
                if self.peek() == Some('?') {
                    self.pos += 1;
                    match self.peek() {
                        Some(':') => {
                            self.pos += 1;
                            capture = false;
                        }
                        _ => {
                            while self.peek().is_some_and(|c| c != ')' && c != ':') {
                                self.pos += 1;
                            }
                            if self.peek() == Some(':') {
                                self.pos += 1;
                                capture = false;
                            } else {
                                self.pos += 1;
                                return Ok(Node::Seq(Vec::new()));
                            }
                        }
                    }
                }
                let idx = if capture {
                    self.groups += 1;
                    Some(self.groups)
                } else {
                    None
                };
                let inner = self.alt()?;
                if self.peek() != Some(')') {
                    return Err(err("Unmatched ( or \\("));
                }
                self.pos += 1;
                Ok(Node::Group(Box::new(inner), idx))
            }
            '[' => self.class(),
            '\\' => {
                let Some(e) = self.peek() else { return Err(err("Trailing backslash")) };
                self.pos += 1;
                if let Some(item) = Self::escape_class(e) {
                    return Ok(Node::Class(vec![item], false));
                }
                match e {
                    'b' => Ok(Node::WordB(true)),
                    'B' => Ok(Node::WordB(false)),
                    'A' => Ok(Node::Start),
                    'z' | 'Z' => Ok(Node::End),
                    _ => Ok(Node::Char(Self::escape_char(e))),
                }
            }
            '*' | '+' | '?' => Err(err("Nothing to repeat")),
            other => Ok(Node::Char(other)),
        }
    }

    fn class(&mut self) -> Result<Node, RegexError> {
        let mut items = Vec::new();
        let mut negated = false;
        if self.peek() == Some('^') {
            self.pos += 1;
            negated = true;
        }
        let mut first = true;
        loop {
            let Some(c) = self.peek() else { return Err(err("Unmatched [ or [^")) };
            if c == ']' && !first {
                self.pos += 1;
                break;
            }
            first = false;
            self.pos += 1;
            let lo = if c == '[' && self.peek() == Some(':') {
                let rest: String = self.chars[self.pos..].iter().collect();
                if let Some(end) = rest.find(":]") {
                    let name = &rest[1..end];
                    self.pos += end + 2;
                    match name {
                        "alpha" => items.push(ClassItem::Range('a', 'z')),
                        "digit" => items.push(ClassItem::Digit(true)),
                        "alnum" | "word" => items.push(ClassItem::Word(true)),
                        "space" => items.push(ClassItem::Space(true)),
                        "upper" => items.push(ClassItem::Range('A', 'Z')),
                        "lower" => items.push(ClassItem::Range('a', 'z')),
                        _ => {}
                    }
                    if name == "alpha" {
                        items.push(ClassItem::Range('A', 'Z'));
                    }
                    continue;
                }
                c
            } else if c == '\\' {
                let Some(e) = self.peek() else { return Err(err("Unmatched [ or [^")) };
                self.pos += 1;
                if let Some(item) = Self::escape_class(e) {
                    items.push(item);
                    continue;
                }
                Self::escape_char(e)
            } else {
                c
            };
            if self.peek() == Some('-') && self.chars.get(self.pos + 1).is_some_and(|&n| n != ']') {
                self.pos += 1;
                let mut hi = self.peek().unwrap();
                self.pos += 1;
                if hi == '\\' {
                    let Some(e) = self.peek() else { return Err(err("Unmatched [ or [^")) };
                    self.pos += 1;
                    hi = Self::escape_char(e);
                }
                if hi < lo {
                    return Err(err("Invalid range end"));
                }
                items.push(ClassItem::Range(lo, hi));
            } else {
                items.push(ClassItem::Range(lo, lo));
            }
        }
        Ok(Node::Class(items, negated))
    }
}

fn emit(node: &Node, prog: &mut Vec<Inst>) {
    match node {
        Node::Char(c) => prog.push(Inst::Char(*c)),
        Node::Any => prog.push(Inst::Any),
        Node::Class(items, neg) => prog.push(Inst::Class(items.clone(), *neg)),
        Node::Start => prog.push(Inst::Start),
        Node::End => prog.push(Inst::End),
        Node::WordB(b) => prog.push(Inst::WordB(*b)),
        Node::Group(inner, idx) => {
            if let Some(i) = idx {
                prog.push(Inst::Save(i * 2));
            }
            emit(inner, prog);
            if let Some(i) = idx {
                prog.push(Inst::Save(i * 2 + 1));
            }
        }
        Node::Seq(items) => {
            for n in items {
                emit(n, prog);
            }
        }
        Node::Alt(alts) => {
            let mut jumps = Vec::new();
            for (i, a) in alts.iter().enumerate() {
                if i + 1 < alts.len() {
                    let split = prog.len();
                    prog.push(Inst::Split(0, 0));
                    emit(a, prog);
                    jumps.push(prog.len());
                    prog.push(Inst::Jmp(0));
                    let next = prog.len();
                    prog[split] = Inst::Split(split + 1, next);
                } else {
                    emit(a, prog);
                }
            }
            let end = prog.len();
            for j in jumps {
                prog[j] = Inst::Jmp(end);
            }
        }
        Node::Repeat(inner, min, max, greedy) => {
            for _ in 0..*min {
                emit(inner, prog);
            }
            match max {
                None => {
                    let split = prog.len();
                    prog.push(Inst::Split(0, 0));
                    emit(inner, prog);
                    prog.push(Inst::Jmp(split));
                    let end = prog.len();
                    prog[split] = if *greedy { Inst::Split(split + 1, end) } else { Inst::Split(end, split + 1) };
                }
                Some(max) => {
                    let mut splits = Vec::new();
                    for _ in *min..*max {
                        splits.push(prog.len());
                        prog.push(Inst::Split(0, 0));
                        emit(inner, prog);
                    }
                    let end = prog.len();
                    for s in splits {
                        prog[s] = if *greedy { Inst::Split(s + 1, end) } else { Inst::Split(end, s + 1) };
                    }
                }
            }
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

impl ClassItem {
    fn matches(&self, c: char, icase: bool) -> bool {
        match self {
            ClassItem::Range(lo, hi) => {
                if (*lo..=*hi).contains(&c) {
                    return true;
                }
                if icase {
                    let l = fold(c);
                    let u = c.to_uppercase().next().unwrap_or(c);
                    return (*lo..=*hi).contains(&l) || (*lo..=*hi).contains(&u);
                }
                false
            }
            ClassItem::Digit(pos) => c.is_numeric() == *pos,
            ClassItem::Word(pos) => is_word(c) == *pos,
            ClassItem::Space(pos) => c.is_whitespace() == *pos,
        }
    }
}

impl Regex {
    pub fn new(pattern: &str, icase: bool) -> Result<Regex, RegexError> {
        let chars: Vec<char> = pattern.chars().collect();
        let mut p = Parser { chars: &chars, pos: 0, groups: 0 };
        let node = p.alt()?;
        if p.pos < chars.len() {
            return Err(err("Unmatched ) or \\)"));
        }
        let mut prog = vec![Inst::Save(0)];
        emit(&node, &mut prog);
        prog.push(Inst::Save(1));
        prog.push(Inst::Match);
        Ok(Regex { prog, icase, groups: p.groups })
    }

    pub fn group_count(&self) -> usize {
        self.groups
    }

    fn run(&self, text: &[char], start: usize, slots: &mut [Option<usize>]) -> bool {
        let mut stack: Vec<(usize, usize, Option<(usize, Option<usize>)>)> = vec![(0, start, None)];
        let mut steps: u64 = 0;
        while let Some((mut pc, mut sp, restore)) = stack.pop() {
            if let Some((slot, old)) = restore {
                slots[slot] = old;
                continue;
            }
            loop {
                steps += 1;
                if steps > 5_000_000 {
                    return false;
                }
                match &self.prog[pc] {
                    Inst::Char(c) => {
                        let Some(&t) = text.get(sp) else { break };
                        if t == *c || (self.icase && fold(t) == fold(*c)) {
                            pc += 1;
                            sp += 1;
                        } else {
                            break;
                        }
                    }
                    Inst::Any => {
                        if sp < text.len() && text[sp] != '\n' {
                            pc += 1;
                            sp += 1;
                        } else {
                            break;
                        }
                    }
                    Inst::Class(items, neg) => {
                        let Some(&t) = text.get(sp) else { break };
                        let hit = items.iter().any(|i| i.matches(t, self.icase));
                        if hit != *neg {
                            pc += 1;
                            sp += 1;
                        } else {
                            break;
                        }
                    }
                    Inst::Split(a, b) => {
                        stack.push((*b, sp, None));
                        pc = *a;
                    }
                    Inst::Jmp(t) => pc = *t,
                    Inst::Save(n) => {
                        if *n < slots.len() {
                            stack.push((0, 0, Some((*n, slots[*n]))));
                            slots[*n] = Some(sp);
                        }
                        pc += 1;
                    }
                    Inst::Start => {
                        if sp == 0 {
                            pc += 1;
                        } else {
                            break;
                        }
                    }
                    Inst::End => {
                        if sp == text.len() || (sp + 1 == text.len() && text[sp] == '\n') {
                            pc += 1;
                        } else {
                            break;
                        }
                    }
                    Inst::WordB(want) => {
                        let before = sp > 0 && is_word(text[sp - 1]);
                        let after = sp < text.len() && is_word(text[sp]);
                        if (before != after) == *want {
                            pc += 1;
                        } else {
                            break;
                        }
                    }
                    Inst::Match => return true,
                }
            }
        }
        false
    }

    /// Searches anywhere in `text`; returns capture spans as char-index pairs.
    pub fn captures(&self, text: &str) -> Option<Vec<Option<String>>> {
        let chars: Vec<char> = text.chars().collect();
        let nslots = (self.groups + 1) * 2;
        for start in 0..=chars.len() {
            let mut slots = vec![None; nslots];
            if self.run(&chars, start, &mut slots) {
                let mut out = Vec::new();
                for g in 0..=self.groups {
                    match (slots[g * 2], slots[g * 2 + 1]) {
                        (Some(a), Some(b)) if a <= b => out.push(Some(chars[a..b].iter().collect())),
                        _ => out.push(None),
                    }
                }
                return Some(out);
            }
        }
        None
    }

    pub fn is_match(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        let mut slots = [None, None];
        (0..=chars.len()).any(|start| self.run(&chars, start, &mut slots))
    }

    /// Replaces every non-overlapping match with `rep` taken literally.
    pub fn replace_all(&self, text: &str, rep: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i <= chars.len() {
            let mut slots = [None, None];
            if self.run(&chars, i, &mut slots) {
                let end = slots[1].unwrap_or(i);
                out.push_str(rep);
                if end == i {
                    if i < chars.len() {
                        out.push(chars[i]);
                    }
                    i += 1;
                } else {
                    i = end;
                }
            } else {
                if i < chars.len() {
                    out.push(chars[i]);
                }
                i += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        let r = Regex::new("food", true).unwrap();
        assert!(r.is_match("Expenses:Food"));
        assert!(!Regex::new("^food", true).unwrap().is_match("Expenses:Food"));
        assert!(Regex::new("^Ex.*d$", false).unwrap().is_match("Expenses:Food"));
        assert!(Regex::new("a|b", false).unwrap().is_match("xxb"));
        assert!(Regex::new("[0-9]{4}", false).unwrap().is_match("in 2024"));
        assert!(!Regex::new("[0-9]{4}", false).unwrap().is_match("in 202"));
        assert!(Regex::new("é", true).unwrap().is_match("CAFÉ"));
        let c = Regex::new("(\\w+):(\\w+)", false).unwrap().captures("Assets:Cash").unwrap();
        assert_eq!(c[2].as_deref(), Some("Cash"));
        assert_eq!(Regex::new("\\$([A-Za-z_]+)", false).unwrap().replace_all("A:$account", "X"), "A:X");
    }
}
