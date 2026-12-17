//! WordPerch's own checks on top of the parser (`ReadingUi.answer`, `compose` and `forms`).

use std::fmt::Write as _;
use std::sync::LazyLock;

use crate::catalog::{BLOCKS, EVIDENCE, FORMS, QUIZ_TYPES, STUDY_COMPONENTS, is_field};
use crate::tree;

/// The longest answer layout read, in UTF-16 units.
const ANSWER_LIMIT: usize = 160;
/// The most parts a study page may have.
const COMPOSE_LIMIT: usize = 46;

/// The blocks of an answer layout a model chose, or nothing when the layout isn't one WordPerch shows: two to four
/// distinct answer blocks under one `Stack`, a `Summary` and exactly one piece of evidence among them, `Recall`
/// first if present, `Practice` last and never with `Recall`.
pub fn answer(source: Option<&str>) -> Vec<String> {
    let Some(source) = source.filter(|s| s.len() <= ANSWER_LIMIT && answer_shape(s)) else {
        return Vec::new();
    };
    let Ok(children) = tree(source) else {
        return Vec::new();
    };
    let names: Vec<&str> = children.iter().map(|c| c.name.as_str()).collect();
    let distinct = names.iter().enumerate().all(|(i, n)| !names[..i].contains(n));
    let has = |name: &str| names.contains(&name);
    if names.iter().any(|n| !BLOCKS.contains(n))
        || !distinct
        || !has("Summary")
        || names.iter().filter(|n| EVIDENCE.contains(n)).count() != 1
        || has("Recall") && names.first() != Some(&"Recall")
        || has("Practice") && (names.last() != Some(&"Practice") || has("Recall"))
    {
        return Vec::new();
    }
    names.into_iter().map(str::to_owned).collect()
}

/// The answer layout's shape (`ReadingUi.program`), the whole of `source`:
/// `root\s*=\s*Stack\(\[\s*[A-Za-z]+\(\)(?:\s*,\s*[A-Za-z]+\(\)){1,3}\s*]\)` with Java's `\s`.
fn answer_shape(source: &str) -> bool {
    let mut rest = source.as_bytes();
    let space = |rest: &mut &[u8]| {
        while let [b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r', tail @ ..] = rest {
            *rest = tail;
        }
    };
    let literal = |rest: &mut &[u8], text: &str| match rest.strip_prefix(text.as_bytes()) {
        Some(tail) => {
            *rest = tail;
            true
        }
        None => false,
    };
    let call = |rest: &mut &[u8]| {
        let letters = rest.iter().take_while(|b| b.is_ascii_alphabetic()).count();
        *rest = &rest[letters..];
        letters > 0 && literal(rest, "()")
    };
    if !literal(&mut rest, "root") {
        return false;
    }
    space(&mut rest);
    if !literal(&mut rest, "=") {
        return false;
    }
    space(&mut rest);
    if !literal(&mut rest, "Stack([") {
        return false;
    }
    space(&mut rest);
    if !call(&mut rest) {
        return false;
    }
    let mut more = 0;
    loop {
        space(&mut rest);
        if !literal(&mut rest, ",") {
            break;
        }
        space(&mut rest);
        if !call(&mut rest) {
            return false;
        }
        more += 1;
    }
    (1..=3).contains(&more) && rest == b"])"
}

/// A study page's parts in the order the program lays them out: indices into the blocks and the questions given
/// to [`compose`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Composed {
    pub blocks: Vec<usize>,
    pub questions: Vec<usize>,
}

/// [`compose`] was given more than 46 parts, a block that isn't a study component or a question that isn't a
/// question type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused;

/// Lays out a study page from its blocks' and questions' kinds (`ReadingUi.compose`): one program binds each part
/// to its slot, and the page comes back in the program's order. Text, actions and locators never enter the program.
pub fn compose(blocks: &[&str], questions: &[&str]) -> Result<Composed, Refused> {
    let kinds: Vec<&str> = blocks.iter().chain(questions).copied().collect();
    if kinds.len() > COMPOSE_LIMIT
        || !blocks.iter().all(|k| STUDY_COMPONENTS.contains(k))
        || !questions.iter().all(|k| QUIZ_TYPES.contains(k))
    {
        return Err(Refused);
    }
    if kinds.is_empty() {
        return Ok(Composed::default());
    }
    let refs: Vec<String> = (0..kinds.len()).map(|i| format!("part{i}")).collect();
    let mut program = format!("root = Stack([{}])\n", refs.join(", "));
    for (i, kind) in kinds.iter().enumerate() {
        let _ = writeln!(program, "part{i} = Study{kind}(\"{i}\")");
    }
    let mut slots = Vec::with_capacity(kinds.len());
    for node in tree(&program).map_err(|_| Refused)? {
        let slot = node.text("slot").and_then(|s| s.parse::<i32>().ok()).ok_or(Refused)?;
        let slot = usize::try_from(slot).ok().filter(|&i| i < kinds.len()).ok_or(Refused)?;
        if node.name.strip_prefix("Study") != Some(kinds[slot]) {
            return Err(Refused);
        }
        slots.push(slot);
    }
    let mut sorted = slots.clone();
    sorted.sort_unstable();
    if !sorted.iter().copied().eq(0..kinds.len()) {
        return Err(Refused);
    }
    let (blocks_order, questions_order) = slots.into_iter().partition::<Vec<_>, _>(|&s| s < blocks.len());
    Ok(Composed {
        blocks: blocks_order,
        questions: questions_order.into_iter().map(|s| s - blocks.len()).collect(),
    })
}

/// A form WordPerch declares: its name and its fields in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub name: String,
    pub fields: Vec<String>,
}

/// The forms (`ReadingUi.forms`): note, reflection and card, read from the same program the server declares.
pub fn forms() -> &'static [Form] {
    static FORMS_READ: LazyLock<Vec<Form>> = LazyLock::new(|| {
        let Ok(children) = tree(FORMS) else { return Vec::new() };
        children
            .iter()
            .filter(|form| form.name == "Entry")
            .filter_map(|form| {
                let fields: Vec<String> = form.children()?.iter().map(|f| f.name.clone()).collect();
                let valid = !fields.is_empty() && fields.iter().all(|f| is_field(f));
                let name = form.text("name")?.to_owned();
                valid.then_some(Form { name, fields })
            })
            .collect()
    });
    &FORMS_READ
}
