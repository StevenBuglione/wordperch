use serde_json::{Map, Value, json};
use wordperch_voice_api::{LiveTool, Unmet};

use super::cards::told_by_agent;
use super::draw::{listed, unmet};
use super::picture::Kind;

pub(super) const LONGEST_TOUCH: usize = 200;
const LONGEST_CALL: usize = 16 * 1_024;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Draws {
    #[default]
    Never,
    Often,
    WhenAsked,
}

const OFTEN: &str = "The reader sees a stage while you talk. For most answers about people, places, \
a quote, what caused what, or when things happen, draw one picture with show. Draw it before you answer, as soon as \
you've found what it needs, so it's up while the answer is spoken. Leave it out for small talk and one-word answers. Then \
";
const WHEN_ASKED: &str = "The reader hears nothing until you have finished everything, so every step and every picture \
keeps them waiting. Answer in words as soon as you can. There is a stage for pictures: draw one with show only when the \
reader's latest words ask to see, show or draw something. Make it small and call show once, then answer. After that \
";
const HOW: &str = "keep the same picture and change it as you go on. passage is for the book's own words, edge for where people or moments \
are in the book, ties for who or what is joined to what, place for a chart of a place, count for a number that grows. \
When the reader asks to see something, the picture shows exactly that: each of the things they \
named, such as every house, and how they are joined, and never something else in its place, such as the page they are on. \
Look up what you haven't read yet before you draw it. If the book hasn't told it so far, say so and draw nothing. Write \
titles, details and labels in the language you're answering in. Point at the part you're talking about. Use ask when the reader should guess first. Copy every quote exactly from the \
book. Say nothing in a picture that the reader hasn't read. Your spoken answer stands on its own: never mention the \
picture, its tools or that you're drawing.";

impl Draws {
    pub(in crate::voice) fn how(self) -> Option<String> {
        let first = match self {
            Self::Never => return None,
            Self::Often => OFTEN,
            Self::WhenAsked => WHEN_ASKED,
        };
        Some(format!("{first}{HOW}"))
    }
}

fn kinds(wanted: fn(Kind) -> bool) -> Vec<String> {
    let kinds = Kind::ALL.into_iter().filter(|kind| wanted(*kind));
    kinds.map(|kind| kind.name().to_lowercase()).collect()
}

fn show(spoken: bool) -> Value {
    let text = |about: &str| json!({"type": "string", "description": about});
    let texts = |about: &str| json!({"type": "array", "items": {"type": "string"}, "description": about});
    let number = |about: &str| json!({"type": "number", "description": about});
    let flag = |about: &str| json!({"type": "boolean", "description": about});
    let row = |fields: Value, about: &str| {
        json!({"type": "array", "description": about,
            "items": {"type": "object", "properties": fields, "additionalProperties": false}})
    };
    let path = json!({"type": "array", "items": {"type": "array", "items": {"type": "number"}},
        "description": "Points [x, y], x from 0 to 100 and y from 0 to 130."});
    let mut fields = json!({
        "picture": text("Your short name for this picture, such as web. Use it again to change the picture."),
        "kind": {"type": "string", "enum": kinds(|_| true)},
        "summary": text(&format!("{}: the picture in one or two sentences, for a reader who can't see it.", listed(&kinds(told_by_agent)))),
        "title": text("edge and ties: a few words, only if it helps."),
        "quote": text("The book's exact words, at least four. passage needs it. place and count grow from it."),
        "echo": text("passage: a second exact quote that answers the first."),
        "lit": text("passage: the words in the quote to dwell on. ties: the node to dwell on."),
        "names": texts("edge: one or two people, as the book names them."),
        "quotes": texts("edge: exact quotes to mark where they stand in the book."),
        "nodes": row(json!({"name": text("Who or what."), "detail": text("A few words."),
            "hidden": flag("True hides the name until the reader says it.")}), "ties: two to twelve."),
        "links": row(json!({"from": text("A node's name."), "to": text("A node's name."), "label": text("What joins them."),
            "cause": flag("True if the first brings about the second."),
            "imagined": flag("True if it isn't in the book."), "quote": text("Exact words that show it.")}), "ties: up to sixteen."),
        "ring": flag("ties: true for causes that come back round."),
        "waters": row(json!({"path": path, "width": number("1 to 100")}), "place: rivers and shores."),
        "ways": row(json!({"path": path, "state": {"type": "string", "enum": ["there", "gone", "imagined"]}}),
            "place: roads, walls and bridges."),
        "places": row(json!({"name": text("What it's called."), "x": number("0 to 100"), "y": number("0 to 130")}),
            "place: one to twelve."),
        "people": row(json!({"name": text("Who."), "at": text("The name of a place.")}), "place: who stands where."),
        "rise": number("place: how far the water has spread, 0 to 1."),
        "one": text("count: one of what is counted."),
        "many": text("count: several of them."),
        "start": number("count: how many there are at first."),
        "every": number("count: the time one round of growth takes. It doubles each round unless control says otherwise."),
        "unit": text("count: what time is counted in."),
        "time": number("count: where the clock is. Without it, it runs to the end. Use 0 to hold it at the start."),
        "end": number("count: when it ends."),
        "kept": number("count: the share still lit, 0 to 1."),
        "hidden": flag("count: true holds the number back while the reader guesses."),
        "imagined": flag("True if the picture isn't what the book says."),
        "focus": text("The name in the middle, or the one to look at.")
    });
    let control = json!({"type": "object", "additionalProperties": false,
        "description": "count: one number the reader can move: how many each one becomes in a round. Their value always stays.",
        "properties": {"label": text("What it is."), "value": number("Where it starts. 2 means doubling."),
            "min": number("The least."), "max": number("The most."), "step": number("One step."),
            "per": number("How many that number is shared by. Leave it out for each one. 2 when it's young for each pair.")}});
    fields = with(fields, "control", control);
    if spoken { with(fields, "words", said()) } else { fields }
}

fn with(mut fields: Value, name: &str, value: Value) -> Value {
    if let Some(fields) = fields.as_object_mut() {
        fields.insert(name.to_owned(), value);
    }
    fields
}

fn said() -> Value {
    json!({"type": "string", "description": "The exact words of your answer this belongs to. It appears as you say them."})
}

fn schema(fields: &Value, required: &[&str]) -> String {
    json!({"type": "object", "properties": fields, "required": required, "additionalProperties": false}).to_string()
}

pub(in crate::voice) fn tools(spoken: bool) -> Vec<LiveTool> {
    let picture = json!({"type": "string", "description": "The picture's name."});
    let on = |fields: Value| {
        let fields = with(fields, "picture", picture.clone());
        if spoken { with(fields, "words", said()) } else { fields }
    };
    let point = on(json!({"at": {"type": "string",
        "description": "passage: words in the quote. edge: one of its quotes. ties and place: a name in it."}}));
    let ask = on(
        json!({"text": {"type": "string", "description": "A short question. Leave it empty to take the question away."},
        "choices": {"type": "array", "items": {"type": "string"}, "description": "Two to four short answers."}}),
    );
    let tool = |name, title, description: &str, schema| LiveTool {
        name,
        title,
        description: description.to_owned(),
        schema,
        changes: true,
    };
    let shown = show(spoken);
    let drawing = "Draws a new picture for the reader, only from what they have read. Call it before you answer.";
    let changing =
        "Changes a picture you drew. Give only what changes, and lists whole. A new kind needs all that kind needs.";
    let pointing = "Lights one thing in a picture you drew, while you talk about it.";
    let asking = "Asks the reader a question over a picture you drew, with short answers to choose from.";
    vec![
        tool("show", "Drew a picture", drawing, schema(&shown, &["picture", "kind"])),
        tool("change", "Changed the picture", changing, schema(&shown, &["picture"])),
        tool(
            "point",
            "Pointed at something",
            pointing,
            schema(&point, &["picture", "at"]),
        ),
        tool("ask", "Asked you something", asking, schema(&ask, &["picture", "text"])),
    ]
}

pub(super) fn written() -> LiveTool {
    let description = "Draws a picture to stand in your written answer, only from what the reader has read. Call it before you \
write. It gives you the key that says where the picture goes. The same name again replaces that picture.";
    LiveTool {
        name: "show",
        title: "Drew a picture",
        description: description.to_owned(),
        schema: schema(&show(false), &["picture", "kind"]),
        changes: true,
    }
}

pub(super) fn fields(arguments: &str) -> Result<Map<String, Value>, Unmet> {
    let wrong = || unmet("invalid_picture", "That call is too large or isn't an object.");
    let read = (arguments.len() <= LONGEST_CALL).then(|| serde_json::from_str(arguments).ok());
    read.flatten().ok_or_else(wrong)
}

pub(super) fn changes(
    tool: &str,
    before: &Map<String, Value>,
    mut fields: Map<String, Value>,
) -> Result<Map<String, Value>, Unmet> {
    let kind = before.get("kind").and_then(Value::as_str).unwrap_or_default();
    let mut changed = Map::new();
    match tool {
        "point" if kind.eq_ignore_ascii_case("count") => {
            return Err(unmet(
                "invalid_picture",
                "A count has nothing to point at. Change its time instead.",
            ));
        }
        "point" => {
            let at = fields.remove("at").unwrap_or_default();
            let key = if kind.eq_ignore_ascii_case("passage") {
                "lit"
            } else {
                "focus"
            };
            changed.insert(key.to_owned(), at);
        }
        "ask" => {
            let (text, choices) = (fields.remove("text"), fields.remove("choices"));
            let question = json!({"text": text.unwrap_or_default(), "choices": choices.unwrap_or_else(|| json!([]))});
            changed.insert("question".to_owned(), question);
        }
        _ => changed = fields,
    }
    Ok(changed)
}
