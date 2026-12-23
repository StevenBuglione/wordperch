use serde_json::{Map, Value};
use wordperch_core::utf16;

use super::picture::{Kind, Picture};

pub(super) const MOST_BYTES: usize = 24 * 1_024;
const LONGEST_PLAIN: usize = 1_200;
const LINE: Shape = Shape::Text(600);
const NAME: Shape = Shape::Text(80);
const SHARE: Shape = Shape::Number(0.0, 1.0);
const ANY: Shape = Shape::Number(-1.0e12, 1.0e12);
const CHAPTER: Shape = Shape::Number(1.0, 10_000.0);
const ACROSS: Shape = Shape::Number(0.0, 100.0);
const DOWN: Shape = Shape::Number(0.0, 130.0);

#[derive(Debug, Clone, Copy)]
enum Shape {
    Text(usize),
    Flag,
    Number(f64, f64),
    One(&'static [&'static str]),
    Names(usize),
    Path(usize),
    Row(&'static [(&'static str, Self)]),
    Rows(usize, &'static [(&'static str, Self)]),
}

const ON: [(&str, Shape); 3] = [("chapter", CHAPTER), ("at", SHARE), ("much", SHARE)];
const CHOICE: [(&str, Shape); 2] = [("id", NAME), ("text", Shape::Text(120))];
const ASK: (&str, Shape) = (
    "ask",
    Shape::Row(&[("text", Shape::Text(240)), ("choices", Shape::Rows(4, &CHOICE))]),
);
const PASSAGE: [(&str, Shape); 8] = [
    ("heading", NAME),
    ("text", Shape::Text(1_400)),
    ("quote", LINE),
    ("lifted", Shape::Flag),
    ("lit", LINE),
    ("echo", LINE),
    ("echoFrom", NAME),
    ASK,
];
const EDGE: [(&str, Shape); 7] = [
    ("title", NAME),
    (
        "chapters",
        Shape::Rows(400, &[("number", CHAPTER), ("title", NAME), ("size", SHARE)]),
    ),
    (
        "people",
        Shape::Rows(2, &[("id", NAME), ("name", NAME), ("on", Shape::Rows(200, &ON))]),
    ),
    (
        "moments",
        Shape::Rows(
            8,
            &[
                ("id", NAME),
                ("who", Shape::Names(2)),
                ("chapter", CHAPTER),
                ("at", SHARE),
                ("quote", LINE),
            ],
        ),
    ),
    ("open", NAME),
    ("left", SHARE),
    ASK,
];
const TIES: [(&str, Shape); 8] = [
    ("title", NAME),
    (
        "nodes",
        Shape::Rows(12, &[("id", NAME), ("name", NAME), ("detail", Shape::Text(160))]),
    ),
    (
        "links",
        Shape::Rows(
            16,
            &[
                ("from", NAME),
                ("to", NAME),
                ("label", NAME),
                ("kind", Shape::One(&["tie", "cause"])),
                ("source", Shape::One(&["quoted", "reading", "whatif"])),
            ],
        ),
    ),
    ("focus", NAME),
    ("shape", Shape::One(&["web", "ring"])),
    ("blanks", Shape::Names(12)),
    ("lit", Shape::Names(12)),
    ASK,
];
const PLACE: [(&str, Shape); 8] = [
    ("line", LINE),
    (
        "waters",
        Shape::Rows(4, &[("path", Shape::Path(24)), ("width", Shape::Number(1.0, 100.0))]),
    ),
    (
        "ways",
        Shape::Rows(
            10,
            &[
                ("id", NAME),
                ("path", Shape::Path(24)),
                ("state", Shape::One(&["there", "gone", "imagined"])),
            ],
        ),
    ),
    (
        "places",
        Shape::Rows(12, &[("id", NAME), ("name", NAME), ("x", ACROSS), ("y", DOWN)]),
    ),
    ("people", Shape::Rows(12, &[("id", NAME), ("name", NAME), ("at", NAME)])),
    ("rise", SHARE),
    ("focus", NAME),
    ASK,
];
const COUNT: [(&str, Shape); 12] = [
    ("line", LINE),
    ("one", NAME),
    ("many", NAME),
    ("start", ANY),
    ("every", ANY),
    ("unit", NAME),
    ("time", ANY),
    ("end", ANY),
    ("kept", SHARE),
    ("hidden", Shape::Flag),
    (
        "control",
        Shape::Row(&[
            ("id", NAME),
            ("label", NAME),
            ("value", ANY),
            ("min", ANY),
            ("max", ANY),
            ("step", ANY),
            ("per", ANY),
        ]),
    ),
    ASK,
];

const fn shapes(kind: Kind) -> &'static [(&'static str, Shape)] {
    match kind {
        Kind::Passage => &PASSAGE,
        Kind::Edge => &EDGE,
        Kind::Ties => &TIES,
        Kind::Place => &PLACE,
        Kind::Count => &COUNT,
    }
}

pub(super) fn plain(text: &str, longest: usize) -> bool {
    let shown = text.chars().all(|c| !c.is_control() || c == '\n');
    let hidden = text
        .chars()
        .any(|c| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'));
    let link = text.contains("://") || text.to_lowercase().contains("www.");
    shown && !hidden && !link && utf16::utf16_len(text) <= longest
}

fn within(value: &Value, least: f64, most: f64) -> bool {
    value.as_f64().is_some_and(|number| (least..=most).contains(&number))
}

fn point(value: &Value) -> bool {
    matches!(value.as_array().map(Vec::as_slice), Some([x, y]) if within(x, 0.0, 100.0) && within(y, 0.0, 130.0))
}

fn list(value: &Value, most: usize, each: impl FnMut(&Value) -> bool) -> bool {
    value
        .as_array()
        .is_some_and(|list| list.len() <= most && list.iter().all(each))
}

fn row(fields: &Map<String, Value>, shapes: &[(&str, Shape)]) -> bool {
    fields.iter().all(|(key, value)| {
        let shape = shapes.iter().find(|(name, _)| name == key);
        shape.is_some_and(|(_, shape)| fits(value, *shape))
    })
}

fn fits(value: &Value, shape: Shape) -> bool {
    match shape {
        Shape::Text(longest) => value.as_str().is_some_and(|text| plain(text, longest)),
        Shape::Flag => value.is_boolean(),
        Shape::Number(least, most) => within(value, least, most),
        Shape::One(names) => value.as_str().is_some_and(|name| names.contains(&name)),
        Shape::Names(most) => list(value, most, |one| fits(one, NAME)),
        Shape::Path(most) => list(value, most, point),
        Shape::Row(shapes) => value.is_null() || value.as_object().is_some_and(|fields| row(fields, shapes)),
        Shape::Rows(most, shapes) => list(value, most, |one| {
            one.as_object().is_some_and(|fields| row(fields, shapes))
        }),
    }
}

pub(super) fn allowed(picture: &Picture) -> bool {
    let sized = serde_json::to_string(&picture.data).is_ok_and(|text| text.len() <= MOST_BYTES);
    let said = !utf16::is_blank(&picture.plain) && plain(&picture.plain, LONGEST_PLAIN);
    sized && said && row(&picture.data, shapes(picture.kind))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::picture::Source;
    use super::*;

    fn picture(kind: Kind, data: Value) -> Picture {
        let Value::Object(data) = data else {
            unreachable!("a picture's data is an object")
        };
        Picture {
            kind,
            source: Source::Known,
            plain: "Jory keeps the key.".into(),
            quoted: None,
            data,
        }
    }

    fn drawn(kind: Kind, data: Value) -> bool {
        allowed(&picture(kind, data))
    }

    #[test]
    fn every_property_the_app_draws_has_a_shape_and_nothing_else_does() {
        for kind in Kind::ALL {
            let mut shaped: Vec<&str> = shapes(kind).iter().map(|(name, _)| *name).collect();
            let mut drawn = kind.props().to_vec();
            drawn.push("ask");
            shaped.sort_unstable();
            drawn.sort_unstable();
            assert_eq!(shaped, drawn, "{kind:?}");
        }
    }

    #[test]
    fn only_known_fields_of_the_right_shape_are_drawn() {
        assert!(drawn(
            Kind::Passage,
            json!({"quote": "He keeps the key.", "lifted": true})
        ));
        assert!(!drawn(Kind::Passage, json!({"onOpen": {"event": "buy"}})));
        assert!(!drawn(Kind::Passage, json!({"quote": {"@path": "/other"}})));
        assert!(!drawn(Kind::Passage, json!({"lifted": "yes"})));
        assert!(!drawn(
            Kind::Edge,
            json!({"people": [{"id": "a"}, {"id": "b"}, {"id": "c"}]})
        ));
        assert!(!drawn(
            Kind::Edge,
            json!({"people": [{"id": "a", "on": [{"chapter": 1, "at": 1.4}]}]})
        ));
        assert!(!drawn(
            Kind::Ties,
            json!({"links": [{"from": "a", "to": "b", "kind": "secret"}]})
        ));
        assert!(drawn(
            Kind::Place,
            json!({"waters": [{"path": [[0, 0], [100, 130]], "width": 9}]})
        ));
        assert!(!drawn(Kind::Place, json!({"waters": [{"path": [[0, 0], [101, 130]]}]})));
        assert!(!drawn(Kind::Place, json!({"waters": [{"path": [[0, 0, 0]]}]})));
        assert!(drawn(Kind::Count, json!({"control": null, "ask": null, "start": 2})));
    }

    #[test]
    fn sizes_links_and_hidden_characters_are_refused() {
        let quote = |text: String| drawn(Kind::Passage, json!({ "quote": text }));
        assert!(quote("a".repeat(600)));
        assert!(!quote("a".repeat(601)));
        assert!(!quote("see https://elsewhere.example".into()));
        assert!(!quote("see WWW.elsewhere.example".into()));
        assert!(!quote("\u{202e}yroJ".into()));
        assert!(!quote("\u{7}".into()));
        let mut silent = picture(Kind::Passage, json!({}));
        silent.plain = " ".into();
        assert!(!allowed(&silent), "there is always a form in words");
        let chapters: Vec<Value> = (1..=400)
            .map(|number| json!({"number": number, "title": "a".repeat(80), "size": 0.1}))
            .collect();
        assert!(
            !drawn(Kind::Edge, json!({ "chapters": chapters })),
            "too large as a whole"
        );
    }
}
