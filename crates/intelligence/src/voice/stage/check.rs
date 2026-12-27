use serde_json::{Map, Value};
use wordperch_core::utf16;

use super::cards::{EVERY, fields};
use super::picture::Picture;

pub(super) const MOST_BYTES: usize = 24 * 1_024;
const LONGEST_PLAIN: usize = 1_200;
const NAME: Shape = Shape::Text(80);

#[derive(Debug, Clone, Copy)]
pub(super) enum Shape {
    Text(usize),
    Flag,
    Number(f64, f64),
    One(&'static [&'static str]),
    Names(usize),
    Path(usize),
    Row(&'static [(&'static str, Self)]),
    Rows(usize, &'static [(&'static str, Self)]),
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

fn row(fields: &Map<String, Value>, shapes: &[(&str, Shape)], every: &[(&str, Shape)]) -> bool {
    fields.iter().all(|(key, value)| {
        let shape = shapes.iter().chain(every).find(|(name, _)| name == key);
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
        Shape::Row(shapes) => value.is_null() || value.as_object().is_some_and(|fields| row(fields, shapes, &[])),
        Shape::Rows(most, shapes) => list(value, most, |one| {
            one.as_object().is_some_and(|fields| row(fields, shapes, &[]))
        }),
    }
}

pub(super) fn allowed(picture: &Picture) -> bool {
    let sized = serde_json::to_string(&picture.data).is_ok_and(|text| text.len() <= MOST_BYTES);
    let said = !utf16::is_blank(&picture.plain) && plain(&picture.plain, LONGEST_PLAIN);
    sized && said && row(&picture.data, fields(picture.kind), EVERY)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::picture::{Kind, Source};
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
    fn the_sample_cards_the_app_is_tested_with_are_ones_the_server_would_send() {
        let samples = include_str!("../../../../../tests/fixtures/cards/stage.json");
        let samples: Value = serde_json::from_str(samples).unwrap_or_default();
        let cards = samples["cards"].as_array().cloned().unwrap_or_default();
        let mut shown = Vec::new();
        for card in cards {
            let kind = card["card"].as_str().and_then(Kind::read).expect("a known card");
            let mut sample = picture(kind, card["data"].clone());
            card["plain"].as_str().unwrap_or_default().clone_into(&mut sample.plain);
            let missing = fields(kind).iter().find(|(name, _)| !sample.data.contains_key(*name));
            assert!(allowed(&sample) && missing.is_none(), "{card} {missing:?}");
            shown.push((card["book"].clone(), kind));
        }
        let every = ["novel", "handbook"].map(|book| Kind::ALL.map(|kind| (json!(book), kind)));
        assert_eq!(shown, every.concat(), "each card with two very different books");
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
