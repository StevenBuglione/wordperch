//! WordPerch's component catalogue, as `ReadingUi` declares it to the library: every component, its params in
//! order, and each param's schema. No param is required.

/// The study components and question types (`StudyPage.components`, `StudyPage.quizTypes`).
pub const STUDY_COMPONENTS: [&str; 16] = [
    "Meaning",
    "Detail",
    "Context",
    "Definition",
    "Contrast",
    "Timeline",
    "Connections",
    "TurningPoint",
    "Evidence",
    "Highlights",
    "Question",
    "Recap",
    "Characters",
    "Reasoning",
    "Analogy",
    "Motivation",
];
pub const QUIZ_TYPES: [&str; 9] = [
    "Choice",
    "Recall",
    "Sequence",
    "Match",
    "TrueFalse",
    "Cloze",
    "Attribution",
    "Cause",
    "Motivation",
];

/// The answer blocks and the evidence among them.
pub(crate) const BLOCKS: [&str; 6] = ["Sources", "Trail", "Compare", "Summary", "Recall", "Practice"];
pub(crate) const EVIDENCE: [&str; 3] = ["Sources", "Trail", "Compare"];
const FIELDS: [&str; 6] = ["Thought", "Idea", "Reason", "Question", "Answer", "Tags"];

/// What a param accepts besides `null`: a string, or an array of anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Schema {
    String,
    Array,
}

const NONE: &[(&str, Schema)] = &[];
const STUDY: &[(&str, Schema)] = &[("slot", Schema::String)];
const ENTRY: &[(&str, Schema)] = &[("name", Schema::String), ("children", Schema::Array)];
const STACK: &[(&str, Schema)] = &[("children", Schema::Array)];

/// A component's params, `None` for a name the catalogue doesn't have.
pub(crate) fn params(name: &str) -> Option<&'static [(&'static str, Schema)]> {
    match name {
        "Stack" => Some(STACK),
        "Entry" => Some(ENTRY),
        _ if BLOCKS.contains(&name) || FIELDS.contains(&name) => Some(NONE),
        _ => name
            .strip_prefix("Study")
            .filter(|kind| STUDY_COMPONENTS.contains(kind) || QUIZ_TYPES.contains(kind))
            .map(|_| STUDY),
    }
}

/// The program that declares the forms (`ReadingUi.forms`).
pub(crate) const FORMS: &str = "root = Stack([note, reflection, card])
note = Entry(\"note\", [Thought(), Tags()])
reflection = Entry(\"reflection\", [Idea(), Reason(), Tags()])
card = Entry(\"card\", [Question(), Answer(), Tags()])";

pub(crate) fn is_field(name: &str) -> bool {
    FIELDS.contains(&name)
}
