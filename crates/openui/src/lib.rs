mod catalog;
mod layout;
mod lexer;
mod parser;
mod program;
mod text;
mod value;

pub use catalog::{QUIZ_TYPES, STUDY_COMPONENTS};
pub use layout::{Composed, Form, Refused, answer, compose, forms};
pub use program::{ErrorCode, Meta, Parsed, Unsupported, parse};
pub use value::{Element, Value};

use std::sync::Arc;

use workspace_hack as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    Unsupported,
    Parse,
    Root,
    Children,
}

impl Rejection {
    pub fn stage(self) -> &'static str {
        match self {
            Rejection::Unsupported => "unsupported",
            Rejection::Parse => "parse",
            Rejection::Root => "root",
            Rejection::Children => "children",
        }
    }
}

pub fn tree(program: &str) -> Result<Vec<Arc<Element>>, Rejection> {
    let parsed = parse(program).map_err(|Unsupported| Rejection::Unsupported)?;
    let meta = &parsed.meta;
    let clean = !meta.incomplete && meta.errors.is_empty() && meta.unresolved.is_empty() && meta.orphaned.is_empty();
    let root = parsed.root.filter(|_| clean).ok_or(Rejection::Parse)?;
    if root.name != "Stack" {
        return Err(Rejection::Root);
    }
    root.children().ok_or(Rejection::Children)
}
