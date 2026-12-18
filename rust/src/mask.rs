use std::fmt;
use std::rc::Rc;

use crate::error::Error;
use crate::regex::Regex;

/// Case-insensitive search pattern (the original `mask_t`).
#[derive(Clone)]
pub struct Mask {
    pattern: String,
    re: Rc<Regex>,
}

impl Mask {
    pub fn new(pattern: &str) -> Result<Mask, Error> {
        let re = Regex::new(pattern, true).map_err(|e| Error::new(e.0))?;
        Ok(Mask { pattern: pattern.to_string(), re: Rc::new(re) })
    }

    /// Shell glob (`?`, `*`, `[...]`), matched case-sensitively against a whole name.
    pub fn glob(pattern: &str) -> Result<Mask, Error> {
        let mut re = String::from("^");
        let mut in_class = false;
        for c in pattern.chars() {
            match c {
                '?' if !in_class => re.push('.'),
                '*' if !in_class => re.push_str(".*"),
                '[' => {
                    in_class = true;
                    re.push('[');
                }
                ']' => {
                    in_class = false;
                    re.push(']');
                }
                '\\' | '.' | '+' | '(' | ')' | '{' | '}' | '|' | '^' | '$' if !in_class => {
                    re.push('\\');
                    re.push(c);
                }
                _ => re.push(c),
            }
        }
        re.push('$');
        let r = Regex::new(&re, false).map_err(|e| Error::new(e.0))?;
        Ok(Mask { pattern: pattern.to_string(), re: Rc::new(r) })
    }

    pub fn str(&self) -> &str {
        &self.pattern
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.re.is_match(text)
    }

    pub fn match_groups(&self, text: &str) -> Option<Vec<Option<String>>> {
        self.re.captures(text)
    }

    pub fn group_count(&self) -> usize {
        self.re.group_count()
    }
}

impl fmt::Display for Mask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.pattern)
    }
}

impl fmt::Debug for Mask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Mask({})", self.pattern)
    }
}
