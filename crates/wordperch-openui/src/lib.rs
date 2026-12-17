//! A parser for openui-lang, ported from the MIT-licensed JVM library (`com.openui:openui-lang:1.3.0`), with
//! WordPerch's checks from `ReadingUi`: the answer layouts a model may choose, the study pages WordPerch composes and
//! the forms it declares.
//!
//! The port covers the static fragment of the language: statements, references, components, arrays, objects,
//! strings, numbers, booleans and `null`. That is everything WordPerch writes and everything an answer layout may
//! contain. A program that uses more (state, operators, member or index access, ternaries, builtin or reserved
//! calls, actions, code fences) is refused with [`Unsupported`] where the library would read it; the vectors in
//! `tests/fixtures/openui` mark those programs and check that both sides agree on which they are. Everything else
//! is read exactly as the library reads it, diagnostics included.
//!
//! ```
//! let layout = wordperch_openui::answer(Some("root = Stack([Summary(), Sources()])"));
//! assert_eq!(layout, ["Summary", "Sources"]);
//! ```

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

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

/// Why [`tree`] refused a program, by the step that refused it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    /// The program uses a part of the language outside the static fragment.
    Unsupported,
    /// The library reported a problem: no root, an open quote or bracket, an error, an unresolved name or an
    /// orphaned statement.
    Parse,
    /// The root isn't a `Stack`.
    Root,
    /// A child of the root isn't a component.
    Children,
}

impl Rejection {
    /// The step's name as the vectors write it.
    pub fn stage(self) -> &'static str {
        match self {
            Rejection::Unsupported => "unsupported",
            Rejection::Parse => "parse",
            Rejection::Root => "root",
            Rejection::Children => "children",
        }
    }
}

/// The components of a program WordPerch accepts (`ReadingUi.tree`): one whose root is a `Stack` of components,
/// with nothing for the library to report.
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
