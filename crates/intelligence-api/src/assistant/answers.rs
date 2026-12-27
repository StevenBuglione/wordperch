use crate::rules::ask::AskAnswer;
use crate::rules::scope::label;
use crate::rules::words::WordLookup;
use serde_json::{Map, Value, json};
use wordperch_core::utf16;

use crate::rules::plain::first_line;
use crate::tasks::model::{Part, Scope};
use crate::threads::Answer;

fn lean(value: &Value, defaults: &[(&str, Value)]) -> Value {
    let Value::Object(map) = value else {
        return value.clone();
    };
    let mut out = Map::new();
    for (key, v) in map {
        if !defaults.iter().any(|(k, d)| k == key && d == v) {
            out.insert(key.clone(), v.clone());
        }
    }
    Value::Object(out)
}

fn lean_list(value: &Value, defaults: &[(&str, Value)]) -> Value {
    value.as_array().map_or_else(
        || value.clone(),
        |list| Value::Array(list.iter().map(|v| lean(v, defaults)).collect()),
    )
}

pub fn ask_card(answer: &AskAnswer) -> Value {
    let full = serde_json::to_value(answer).unwrap_or(Value::Null);
    let mut out = lean(
        &full,
        &[
            ("bookTitle", json!("")),
            ("upTo", Value::Null),
            ("subtitle", Value::Null),
            ("facts", json!([])),
            ("because", Value::Null),
            ("momentsLabel", json!("Moments so far")),
            ("moments", json!([])),
            ("note", Value::Null),
            ("chapters", json!([])),
            ("usedNote", json!(false)),
            ("followUps", json!([])),
            ("written", json!(false)),
            ("empty", Value::Null),
            ("parts", json!([])),
            ("openUi", Value::Null),
            ("components", json!([])),
        ],
    );
    if let Some(note) = out.get_mut("note") {
        *note = lean(note, &[("chapter", Value::Null)]);
    }
    if let Some(parts) = out.get_mut("parts") {
        let mut list = lean_list(
            parts,
            &[
                ("caption", Value::Null),
                ("columns", json!([])),
                ("rows", json!([])),
                ("tabs", json!([])),
                ("bars", json!([])),
                ("notes", json!([])),
                ("quiz", json!([])),
            ],
        );
        for part in list.as_array_mut().into_iter().flatten() {
            if let Some(notes) = part.get_mut("notes") {
                *notes = lean_list(notes, &[("chapter", Value::Null)]);
            }
            let tabs = part.get_mut("tabs").and_then(Value::as_array_mut).into_iter().flatten();
            for entries in tabs.filter_map(|tab| tab.get_mut("entries")) {
                *entries = lean_list(entries, &[("chapter", Value::Null)]);
            }
        }
        *parts = list;
    }
    out
}

pub fn word_card(word: &WordLookup) -> Value {
    let full = serde_json::to_value(word).unwrap_or(Value::Null);
    lean(
        &full,
        &[
            ("partOfSpeech", Value::Null),
            ("definition", Value::Null),
            ("definedBy", Value::Null),
            ("defineReason", Value::Null),
            ("translateTo", Value::Null),
            ("translation", Value::Null),
            ("sentenceTranslation", Value::Null),
            ("translateReason", Value::Null),
            ("needsAccount", json!(false)),
            ("upTo", Value::Null),
            ("count", json!(0)),
            ("firstChapter", Value::Null),
            ("moments", json!([])),
        ],
    )
}

fn printed(chapter: i32, reached: Option<i32>) -> Option<i32> {
    reached.and(Some(chapter)).filter(|&chapter| chapter > 0)
}

#[derive(Clone, Copy)]
struct Cited<'a> {
    chapter: Option<i32>,
    quote: &'a str,
    before: Option<&'a str>,
    after: Option<&'a str>,
    href: &'a str,
    start: i32,
    end: i32,
}

fn citation(label: String, at: Cited<'_>, n: Option<i32>) -> Part {
    Part::Citation {
        label,
        chapter: at.chapter,
        chapter_title: None,
        quote: Some(at.quote.to_owned()),
        before: at.before.map(str::to_owned),
        after: at.after.map(str::to_owned),
        href: Some(at.href.to_owned()),
        start: Some(at.start),
        end: Some(at.end),
        n,
        origin: None,
        thread: None,
        message_id: None,
        page: None,
        block: None,
        book: None,
    }
}

pub(super) fn opening(prose: &str) -> Option<String> {
    first_line(prose).map(|line| utf16::take(&line, 160).into_owned())
}

pub fn chat_parts(text: String) -> Answer {
    Answer {
        line: opening(&text),
        depends: Vec::new(),
        drew_on: Vec::new(),
        parts: vec![Part::Text { text }],
        scope: None,
    }
}

pub fn ask_parts(answer: &AskAnswer) -> Answer {
    let scope = Some(Scope {
        up_to_chapter: answer.up_to,
    });
    if let Some(prose) = &answer.prose {
        let mut parts = vec![Part::Text { text: prose.clone() }];
        for (i, m) in answer.moments.iter().enumerate() {
            let n = i32::try_from(i + 1).ok();
            parts.push(citation(
                m.label.clone(),
                Cited {
                    chapter: printed(m.chapter, answer.up_to),
                    quote: &m.quote,
                    before: m.before.as_deref(),
                    after: m.after.as_deref(),
                    href: &m.href,
                    start: m.start,
                    end: m.end,
                },
                n,
            ));
        }
        let line = opening(prose);
        return Answer {
            parts,
            scope,
            line,
            depends: Vec::new(),
            drew_on: Vec::new(),
        };
    }
    let bare = |s: &str| utf16::trim(utf16::trim(s).strip_suffix('?').unwrap_or(utf16::trim(s))).to_owned();
    let asked = bare(&answer.question);
    let heading = Some(answer.title.clone()).filter(|t| !same(&bare(t), &asked));
    let words = answer
        .empty
        .clone()
        .unwrap_or_else(|| words_of(answer, heading.as_deref()));
    let mut parts = vec![Part::Text { text: words }];
    if let Some(program) = &answer.open_ui {
        parts.push(Part::OpenUi {
            program: program.clone(),
            components: answer.components.clone(),
        });
    }
    for m in &answer.moments {
        parts.push(citation(
            m.label.clone(),
            Cited {
                chapter: printed(m.chapter, answer.up_to),
                quote: &m.quote,
                before: None,
                after: None,
                href: &m.href,
                start: m.start,
                end: m.end,
            },
            None,
        ));
    }
    parts.push(Part::Card {
        kind: "ask".into(),
        data: ask_card(answer),
    });
    if !answer.follow_ups.is_empty() {
        parts.push(Part::FollowUps {
            items: answer.follow_ups.clone(),
        });
    }
    Answer {
        parts,
        scope,
        line: line_of(answer, heading),
        depends: Vec::new(),
        drew_on: Vec::new(),
    }
}

fn line_of(answer: &AskAnswer, heading: Option<String>) -> Option<String> {
    let known = answer.empty.clone().or(heading);
    known
        .or_else(|| answer.facts.first().cloned())
        .or_else(|| answer.because.clone())
}

fn same(a: &str, b: &str) -> bool {
    let up = |c: char| {
        let mut u = c.to_uppercase();
        match (u.next(), u.next()) {
            (Some(x), None) => x,
            _ => c,
        }
    };
    let low = |c: char| {
        let mut l = c.to_lowercase();
        match (l.next(), l.next()) {
            (Some(x), None) => x,
            _ => c,
        }
    };
    a.chars().count() == b.chars().count()
        && a.chars()
            .zip(b.chars())
            .all(|(x, y)| x == y || up(x) == up(y) || low(up(x)) == low(up(y)))
}

fn words_of(answer: &AskAnswer, heading: Option<&str>) -> String {
    let mut out = String::new();
    let line = |out: &mut String, sep: &str, text: &str| {
        if !out.is_empty() {
            out.push_str(sep);
        }
        out.push_str(text);
    };
    if let Some(h) = heading {
        out.push_str(h);
    }
    if let Some(s) = &answer.subtitle {
        line(&mut out, "\n", s);
    }
    for fact in &answer.facts {
        line(&mut out, "\n", &format!("• {fact}"));
    }
    if let Some(b) = &answer.because {
        line(&mut out, "\n\n", b);
    }
    if answer.facts.is_empty() && answer.because.is_none() && answer.subtitle.is_none() {
        for m in &answer.moments {
            let told = match printed(m.chapter, answer.up_to) {
                Some(chapter) => format!("• Chapter {chapter}: {}", m.quote),
                None => format!("• {}", m.quote),
            };
            line(&mut out, "\n", &told);
        }
    }
    out
}

pub fn word_parts(word: &WordLookup) -> Answer {
    let mut text = word.word.clone();
    if let Some(pos) = word.part_of_speech.as_deref().filter(|p| !utf16::is_blank(p)) {
        text = format!("{text} ({pos})");
    }
    text.push('\n');
    text.push_str(
        word.definition
            .as_deref()
            .or(word.define_reason.as_deref())
            .unwrap_or("No definition this time."),
    );
    if let Some(t) = &word.translation {
        text = format!("{text}\n{}: {t}", word.translate_to.as_deref().unwrap_or("Translation"));
    }
    let mut parts = vec![Part::Text { text }];
    for m in word.moments.iter().take(10) {
        parts.push(citation(
            label(word.up_to.is_some(), m.chapter),
            Cited {
                chapter: printed(m.chapter, word.up_to),
                quote: &m.quote,
                before: None,
                after: None,
                href: &m.href,
                start: m.start,
                end: m.end,
            },
            None,
        ));
    }
    parts.push(Part::Card {
        kind: "word".into(),
        data: word_card(word),
    });
    Answer {
        parts,
        scope: Some(Scope {
            up_to_chapter: word.up_to,
        }),
        line: Some(word.definition.clone().unwrap_or_else(|| word.word.clone())),
        depends: Vec::new(),
        drew_on: Vec::new(),
    }
}

pub fn explained(text: &str, quote: Option<&str>) -> String {
    let Some(quote) = quote.map(utf16::trim).filter(|q| !q.is_empty()) else {
        return text.to_owned();
    };
    if text.contains(utf16::take(quote, 60).as_ref()) {
        return text.to_owned();
    }
    let asked = text.trim_end_matches([':', ' ']);
    let room = 300 - i64::try_from(utf16::utf16_len(asked)).unwrap_or(i64::MAX) - 4;
    if room < 20 {
        return text.to_owned();
    }
    format!("{asked}: “{}”", utf16::take(quote, usize::try_from(room).unwrap_or(0)))
}
