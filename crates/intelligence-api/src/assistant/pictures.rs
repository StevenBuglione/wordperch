use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;
use wordperch_core::utf16;

use super::answers::opening;
use crate::rules::conversation::PICTURE;
use crate::rules::scope::label;
use crate::tasks::model::Part;
use crate::threads::Answer;

static PLACES: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"[ \t]*\[\s*p[0-9]{1,3}(?:\s*[,;]\s*p[0-9]{1,3})*\s*\]").ok());
static ITEM: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^\s*(?:[-*+]|[0-9]{1,9}[.)])\s").ok());

pub fn citation(picture: &Value) -> Option<Part> {
    let place = picture.get("place").filter(|_| picture["source"] == "quoted")?;
    let number = |value: &Value| value.as_i64().and_then(|n| i32::try_from(n).ok());
    let chapter = number(&picture["chapter"]);
    Some(Part::Citation {
        label: label(chapter.is_some(), chapter.unwrap_or(0)),
        chapter,
        chapter_title: None,
        quote: picture["quote"].as_str().map(str::to_owned),
        before: None,
        after: None,
        href: place["href"].as_str().map(str::to_owned),
        start: number(&place["start"]),
        end: number(&place["end"]),
        n: None,
        origin: None,
        thread: None,
        message_id: None,
        page: None,
        block: None,
        book: None,
    })
}

fn named(key: &str) -> impl Iterator<Item = usize> + '_ {
    let numbers = key.split(|c: char| !c.is_ascii_digit());
    numbers.filter_map(|number| number.parse::<usize>().ok()?.checked_sub(1))
}

fn without_keys(text: &str) -> (String, Vec<(usize, usize)>) {
    let mut bare = String::with_capacity(text.len());
    let mut found = Vec::new();
    let mut from = 0;
    for key in PLACES.as_ref().into_iter().flat_map(|keys| keys.find_iter(text)) {
        bare.push_str(text.get(from..key.start()).unwrap_or_default());
        found.extend(named(key.as_str()).map(|picture| (picture, bare.len())));
        from = key.end();
    }
    bare.push_str(text.get(from..).unwrap_or_default());
    (bare, found)
}

fn fence(line: &str) -> Option<char> {
    let line = line.trim_start();
    ['`', '~']
        .into_iter()
        .find(|&mark| line.chars().take_while(|&c| c == mark).count() >= 3)
}

fn gaps(text: &str) -> Vec<Range<usize>> {
    let item = |line: &str| ITEM.as_ref().is_some_and(|item| item.is_match(line));
    let mut gaps = Vec::new();
    let (mut at, mut open, mut listed) = (0, None, false);
    let mut gap: Option<usize> = None;
    for line in text.split_inclusive('\n') {
        let blank = line.trim().is_empty();
        if open.is_none() && blank {
            gap = gap.or(Some(at));
        } else {
            let goes_on = listed && (item(line) || line.starts_with([' ', '\t']));
            if let Some(ended) = gap.take().filter(|_| !goes_on) {
                gaps.push(ended..at);
                listed = false;
            }
            listed |= open.is_none() && item(line);
            open = match (open, fence(line)) {
                (Some(mark), Some(other)) if mark == other => None,
                (None, mark) => mark,
                (open, _) => open,
            };
        }
        at += line.len();
    }
    gaps.push(gap.unwrap_or(text.len())..text.len());
    gaps
}

fn written(text: &str) -> Option<Part> {
    let text = text.trim_matches(['\n', '\r']).trim_end();
    (!utf16::is_blank(text)).then(|| Part::Text { text: text.to_owned() })
}

fn split(text: &str, pictures: &mut [Option<Value>]) -> Vec<Part> {
    let (bare, keys) = without_keys(text);
    if bare == text {
        return vec![Part::Text { text: bare }];
    }
    let gaps = gaps(&bare);
    let mut parts = Vec::new();
    let mut from = 0;
    for (picture, at) in keys {
        let Some(data) = pictures.get_mut(picture).and_then(Option::take) else {
            continue;
        };
        let to = gaps
            .iter()
            .find(|gap| gap.end >= at)
            .map_or(bare.len(), |gap| gap.start)
            .max(from);
        parts.extend(bare.get(from..to).and_then(written));
        parts.push(card(data));
        from = to;
    }
    parts.extend(bare.get(from..).and_then(written));
    parts
}

fn card(data: Value) -> Part {
    Part::Card {
        kind: PICTURE.to_owned(),
        data,
    }
}

pub fn with_pictures(mut answer: Answer, pictures: &[Value]) -> Answer {
    let mut left: Vec<Option<Value>> = pictures.iter().cloned().map(Some).collect();
    let mut parts = Vec::with_capacity(answer.parts.len() + pictures.len());
    let mut end = 0;
    for part in answer.parts {
        if let Part::Text { text } = part {
            parts.extend(split(&text, &mut left));
            end = parts.len();
        } else {
            parts.push(part);
        }
    }
    let forgotten: Vec<Part> = left.iter_mut().filter_map(Option::take).map(card).collect();
    let cited = pictures.iter().filter_map(citation);
    let added: Vec<Part> = forgotten.into_iter().chain(cited).collect();
    parts.splice(end..end, added);
    answer.line = parts.iter().find_map(|part| {
        let Part::Text { text } = part else { return None };
        opening(text)
    });
    answer.parts = parts;
    answer
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::assistant::answers::chat_parts;

    fn picture(name: &str) -> Value {
        json!({"surface": name, "source": "imagined"})
    }

    fn laid(text: &str, pictures: &[Value]) -> Vec<String> {
        let answer = with_pictures(chat_parts(text.to_owned()), pictures);
        let said = answer.parts.into_iter().map(|part| {
            if let Part::Text { text } = part {
                text
            } else if let Part::Card { data, .. } = &part {
                format!("<{}>", data["surface"].as_str().unwrap())
            } else if let Part::Citation { chapter, .. } = part {
                format!("({})", chapter.unwrap())
            } else {
                format!("{part:?}")
            }
        });
        said.collect()
    }

    #[test]
    fn a_picture_stands_where_the_answer_put_its_key() {
        let two = [picture("web"), picture("map")];
        assert_eq!(
            laid("Mara owes Bell.\n\n[p1]\n\nBoth live by the quay.\n\n[p2]", &two),
            ["Mara owes Bell.", "<web>", "Both live by the quay.", "<map>"]
        );
        assert_eq!(
            laid("Mara owes Bell [p1] and knows it.\n\nThat is all.", &two[..1]),
            ["Mara owes Bell and knows it.", "<web>", "That is all."]
        );
        assert_eq!(
            laid("Mara waits.\n[p1]\nBell sleeps.\n\nThat is all.", &two[..1]),
            ["Mara waits.", "<web>", "Bell sleeps.\n\nThat is all."]
        );
        assert_eq!(
            laid("[p1]\n\nMara owes Bell.\n\n[p2]\n", &two),
            ["<web>", "Mara owes Bell.", "<map>"]
        );
    }

    #[test]
    fn an_unknown_or_repeated_key_shows_nothing() {
        assert_eq!(laid("Mara waits.\n\n[p4]", &[]), ["Mara waits."]);
        assert_eq!(laid("Mara waits [p0] here [p1].", &[]), ["Mara waits here."]);
        assert_eq!(
            laid("One.\n\n[p1]\n\nTwo.\n\n[p1]\n\nThree.", &[picture("web")]),
            ["One.", "<web>", "Two.\n\n\n\nThree."]
        );
        assert_eq!(
            laid("See [1] and [post] and [c2].", &[]),
            ["See [1] and [post] and [c2]."]
        );
    }

    #[test]
    fn a_picture_never_breaks_a_list_or_a_block_of_code() {
        let one = [picture("web")];
        assert_eq!(
            laid("1. Mara [p1]\n\n2. Bell\n\nBoth stay.", &one),
            ["1. Mara\n\n2. Bell", "<web>", "Both stay."]
        );
        assert_eq!(
            laid("```\nlet a = 1; [p1]\n\nlet b = 2;\n```\n\nDone.", &one),
            ["```\nlet a = 1;\n\nlet b = 2;\n```", "<web>", "Done."]
        );
        assert_eq!(
            laid(
                "| Who | Where |\n|---|---|\n| Mara | Quay [p1] |\n| Bell | Hall |\n\nDone.",
                &one
            ),
            [
                "| Who | Where |\n|---|---|\n| Mara | Quay |\n| Bell | Hall |",
                "<web>",
                "Done."
            ]
        );
    }

    #[test]
    fn a_picture_without_its_key_follows_the_words() {
        let mut answer = chat_parts("Mara waits.".to_owned());
        answer.parts.push(Part::FollowUps { items: Vec::new() });
        let answer = with_pictures(answer, &[picture("web")]);
        let laid = answer.parts.as_slice();
        assert!(
            matches!(laid, [Part::Text { .. }, Part::Card { .. }, Part::FollowUps { .. }]),
            "{laid:?}"
        );
    }

    #[test]
    fn a_quoted_passage_brings_its_place_and_the_preview_has_no_key() {
        let quoted = json!({"surface": "line", "source": "quoted", "chapter": 2, "quote": "The lamp is lit.",
            "place": {"href": "c2.xhtml", "start": 4, "end": 20}});
        assert_eq!(
            laid("Look.\n\n[p1]", std::slice::from_ref(&quoted)),
            ["Look.", "<line>", "(2)"]
        );
        let answer = with_pictures(chat_parts("[p1]\n\nThe lamp is lit.".to_owned()), &[quoted]);
        assert_eq!(answer.line.as_deref(), Some("The lamp is lit."));
    }
}
