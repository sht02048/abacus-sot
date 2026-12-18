//! `--group-by EXPR` (the original `post_splitter`): postings are bucketed by the
//! expression's value and each bucket runs through its own report chain, in value order,
//! with the value as a group title.

use crate::error::Result;
use crate::expr::Expr;
use crate::journal::{ObjRef, PostId};
use crate::value::Value;

use super::chain::{Ctx, Handler, PostHandler};

/// Builds the chain one group's postings go through.
pub type ChainFactory = Box<dyn FnMut(&Ctx) -> Result<Handler>>;
/// Runs after a group's chain is flushed (the accounts report prints its tree here).
pub type PostFlush = Box<dyn FnMut(&mut Ctx) -> Result<()>>;

pub struct PostSplitter {
    expr: Expr,
    groups: Vec<(Value, Vec<PostId>)>,
    factory: ChainFactory,
    postflush: Option<PostFlush>,
}

impl PostSplitter {
    pub fn new(text: &str, factory: ChainFactory, postflush: Option<PostFlush>) -> Result<PostSplitter> {
        Ok(PostSplitter { expr: Expr::parse(text)?, groups: Vec::new(), factory, postflush })
    }
}

/// `std::map<value_t, …>` order: the first key not less than `key`.
fn position(groups: &[(Value, Vec<PostId>)], key: &Value) -> (usize, bool) {
    for (i, (k, _)) in groups.iter().enumerate() {
        if !k.is_less_than(key).unwrap_or(false) {
            let equal = !key.is_less_than(k).unwrap_or(false);
            return (i, equal);
        }
    }
    (groups.len(), false)
}

impl PostHandler for PostSplitter {
    fn handle(&mut self, cx: &mut Ctx, post: PostId) -> Result<()> {
        let mut env = cx.report.env(cx.journal);
        env.push_obj(ObjRef::Post(post));
        let key = self.expr.calc(&mut env)?;
        if key.is_null() {
            return Ok(());
        }
        match position(&self.groups, &key) {
            (i, true) => self.groups[i].1.push(post),
            (i, false) => self.groups.insert(i, (key, vec![post])),
        }
        Ok(())
    }

    fn flush(&mut self, cx: &mut Ctx) -> Result<()> {
        let cumulative = cx.report.handled("group-by-cumulative");
        let mut chain: Option<Handler> = None;
        for (key, posts) in std::mem::take(&mut self.groups) {
            if !cx.report.handled("no-titles") {
                *cx.report.group_title.borrow_mut() = Some(key.print(-1, -1, 0));
            }
            if chain.is_none() {
                chain = Some((self.factory)(cx)?);
            }
            let handler = chain.as_mut().expect("just built");
            for p in posts {
                handler.handle(cx, p)?;
            }
            handler.flush(cx)?;
            if let Some(post) = &mut self.postflush {
                post(cx)?;
            }
            if !cumulative {
                chain = None;
            }
        }
        Ok(())
    }
}
