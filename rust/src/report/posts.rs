//! `format_posts`: one formatted line (or block) per posting, as `register` prints.

use crate::error::Result;
use crate::format::Format;
use crate::journal::{ObjRef, PostId, XactId};

use super::chain::{Ctx, PostHandler};
use super::{POST_EXT_DISPLAYED, POST_EXT_PAYEE_CHANGED};

/// A format split at `%/` into up to three parts; later parts may refer to the first
/// part's fields with `%$N`.
pub fn split_format(fmt: &str) -> Result<(Format, Format, Option<Format>)> {
    match fmt.find("%/") {
        Some(i) => {
            let first = Format::parse(&fmt[..i])?;
            let rest = &fmt[i + 2..];
            match rest.find("%/") {
                Some(j) => {
                    let second = Format::parse_with(&rest[..j], Some(&first))?;
                    let third = Format::parse_with(&rest[j + 2..], Some(&first))?;
                    Ok((first, second, Some(third)))
                }
                None => {
                    let second = Format::parse_with(rest, Some(&first))?;
                    Ok((first, second, None))
                }
            }
        }
        None => Ok((Format::parse(fmt)?, Format::parse(fmt)?, None)),
    }
}

/// Writes `formatted`, putting the append format's text before its final newline.
pub fn write_with_append(cx: &mut Ctx, formatted: String, append: Option<&Format>, obj: ObjRef) -> Result<()> {
    let Some(append) = append.filter(|a| !a.is_empty()) else {
        cx.out.push_str(&formatted);
        return Ok(());
    };
    if formatted.is_empty() {
        return Ok(());
    }
    let extra = {
        let mut env = cx.report.env(cx.journal);
        env.push_obj(obj);
        append.calc(&mut env)?
    };
    if let Some(body) = formatted.strip_suffix('\n') {
        cx.out.push_str(body);
        cx.out.push_str(&extra);
        cx.out.push('\n');
    } else {
        cx.out.push_str(&formatted);
        cx.out.push_str(&extra);
    }
    Ok(())
}

/// Pads like `out.width(n) << text`.
pub fn pad_left(text: &str, width: usize) -> String {
    if text.len() >= width {
        text.to_string()
    } else {
        format!("{}{}", " ".repeat(width - text.len()), text)
    }
}

#[derive(Clone)]
pub struct FormatPosts {
    first_line: Format,
    next_lines: Format,
    between: Format,
    prepend: Option<Format>,
    prepend_width: usize,
    append: Option<Format>,
    last_xact: Option<XactId>,
    last_post: Option<PostId>,
}

impl FormatPosts {
    pub fn new(fmt: &str, prepend: Option<&str>, prepend_width: usize, append: Option<&str>) -> Result<FormatPosts> {
        let (first_line, next_lines, between) = split_format(fmt)?;
        Ok(FormatPosts {
            first_line,
            next_lines,
            between: between.unwrap_or_default(),
            prepend: prepend.map(Format::parse).transpose()?,
            prepend_width,
            append: append.map(Format::parse).transpose()?,
            last_xact: None,
            last_post: None,
        })
    }

    fn eval(cx: &Ctx, fmt: &Format, obj: ObjRef) -> Result<String> {
        let mut env = cx.report.env(cx.journal);
        env.push_obj(obj);
        fmt.calc(&mut env)
    }
}

impl PostHandler for FormatPosts {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        if cx.report.post_has(post, POST_EXT_DISPLAYED) {
            return Ok(());
        }
        let obj = ObjRef::Post(post);
        cx.report.emit_group_title(cx.journal, obj, cx.out)?;
        if let Some(prepend) = &self.prepend {
            let text = Self::eval(cx, prepend, obj)?;
            cx.out.push_str(&pad_left(&text, self.prepend_width));
        }
        let xact = cx.journal.posts[post].xact;
        if self.last_xact != xact {
            if let Some(last) = self.last_xact {
                let text = Self::eval(cx, &self.between, ObjRef::Xact(last))?;
                cx.out.push_str(&text);
            }
            let text = Self::eval(cx, &self.first_line, obj)?;
            write_with_append(cx, text, self.append.as_ref(), obj)?;
            self.last_xact = xact;
        } else if self.last_post.is_some_and(|lp| cx.report.post_date(cx.journal, lp) != cx.report.post_date(cx.journal, post)) {
            let text = Self::eval(cx, &self.first_line, obj)?;
            write_with_append(cx, text, self.append.as_ref(), obj)?;
        } else {
            if let Some(lp) = self.last_post {
                if cx.journal.post_payee(lp) != cx.journal.post_payee(post) {
                    cx.report.with_post(post, |x| x.flags |= POST_EXT_PAYEE_CHANGED);
                }
            }
            let text = Self::eval(cx, &self.next_lines, obj)?;
            write_with_append(cx, text, self.append.as_ref(), obj)?;
        }
        cx.report.with_post(post, |x| x.flags |= POST_EXT_DISPLAYED);
        self.last_post = Some(post);
        Ok(())
    }
}
