use serde::Deserialize;
use serde_json::{Map, Value, json};
use wordperch_core::utf16;
use wordperch_voice_api::Unmet;

use super::book::{Book, Excerpt};
use super::check::{self, plain};
use super::picture::{Kind, Picture, Source};
use super::words::words;

const LEAST_QUOTED: usize = 4;
const LEAST_MENTIONS: usize = 3;
const LONGEST_NAME: usize = 80;
const LONGEST_DETAIL: usize = 160;
const LONGEST_SUMMARY: usize = 400;
const LONGEST_TOLD: usize = 1_000;
const CONTROL: &str = "control";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    name: String,
    #[serde(default)]
    detail: String,
    #[serde(default)]
    hidden: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    from: String,
    to: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    cause: bool,
    #[serde(default)]
    imagined: bool,
    #[serde(default)]
    quote: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Water {
    path: Vec<[f64; 2]>,
    width: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Way {
    path: Vec<[f64; 2]>,
    #[serde(default)]
    state: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Spot {
    name: String,
    x: f64,
    y: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Standing {
    name: String,
    at: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Control {
    label: String,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Question {
    text: String,
    #[serde(default)]
    choices: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[derive(Default)]
struct Asked {
    kind: String,
    title: String,
    summary: String,
    quote: String,
    echo: String,
    lit: String,
    names: Vec<String>,
    quotes: Vec<String>,
    nodes: Vec<Node>,
    links: Vec<Link>,
    ring: bool,
    waters: Vec<Water>,
    ways: Vec<Way>,
    places: Vec<Spot>,
    people: Vec<Standing>,
    rise: f64,
    one: String,
    many: String,
    start: Option<f64>,
    every: Option<f64>,
    unit: String,
    time: f64,
    end: Option<f64>,
    kept: Option<f64>,
    hidden: bool,
    control: Option<Control>,
    imagined: bool,
    focus: String,
    question: Option<Question>,
}

pub(super) fn unmet(reason: &'static str, words: impl Into<String>) -> Unmet {
    Unmet {
        reason,
        words: words.into(),
    }
}

fn wrong(words: impl Into<String>) -> Unmet {
    unmet("invalid_picture", words)
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    let first: String = chars.next().into_iter().flat_map(char::to_uppercase).collect();
    format!("{first}{}", chars.as_str())
}

pub(super) fn sentence(text: &str) -> String {
    let text = utf16::trim(text);
    if text.is_empty() || text.ends_with(['.', '!', '?', '…', '”', '"']) {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

pub(super) fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

fn shortened(lines: &[String]) -> String {
    let mut told = String::new();
    for (line, left) in lines.iter().zip((1..=lines.len()).rev()) {
        if utf16::utf16_len(&told) + utf16::utf16_len(line) > LONGEST_TOLD {
            let more = if left == 1 { "link" } else { "links" };
            return format!("{told} And {left} more {more}.").trim_start().to_owned();
        }
        if !told.is_empty() {
            told.push(' ');
        }
        told.push_str(line);
    }
    told
}

fn chapter(number: i32) -> String {
    format!("Chapter {number}")
}

fn fields(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => Map::new(),
    }
}

struct Artist<'a> {
    book: &'a Book,
}

impl Artist<'_> {
    fn text(&self, text: &str, longest: usize) -> Result<String, Unmet> {
        let text = utf16::trim(text);
        if !plain(text, longest) {
            return Err(wrong(format!("Keep every text plain and under {longest} characters.")));
        }
        self.book.stranger(text).map_or_else(
            || Ok(text.to_owned()),
            |word| {
                Err(unmet(
                    "past_the_readers_place",
                    format!(
                        "“{word}” isn't in what the reader has read. If it's an ordinary word, write it in small letters. \
                         If it's a name, leave it out."
                    ),
                ))
            },
        )
    }

    fn head(&self, text: &str) -> Result<String, Unmet> {
        self.text(text, LONGEST_NAME).map(|text| capital(&text))
    }

    fn summary(&self, asked: &Asked) -> Result<String, Unmet> {
        let summary = self.text(&asked.summary, LONGEST_SUMMARY)?;
        if summary.is_empty() {
            return Err(wrong("This kind needs a summary: the picture in one or two sentences."));
        }
        Ok(sentence(&capital(&summary)))
    }

    fn quoted(&self, line: &str) -> Result<Option<Excerpt>, Unmet> {
        let line = words(line);
        if line.is_empty() {
            return Ok(None);
        }
        let found = (line.len() >= LEAST_QUOTED).then(|| self.book.find(&line)).flatten();
        found.map(Some).ok_or_else(|| {
            unmet(
                "quote_not_found",
                "Those words aren't in what the reader has read. Copy at least four words exactly from the book.",
            )
        })
    }

    fn passage(&self, asked: &Asked) -> Result<Picture, Unmet> {
        let found = self
            .quoted(&asked.quote)?
            .ok_or_else(|| wrong("A passage needs quote: the book's exact words."))?;
        let echo = self.quoted(&asked.echo)?;
        Ok(passage(self.book, found, echo.as_ref(), &asked.lit))
    }

    fn edge(&self, asked: &Asked) -> Result<Picture, Unmet> {
        let mut names = Vec::new();
        for name in &asked.names {
            let known = self.book.known_name(name).ok_or_else(|| {
                unmet(
                    "past_the_readers_place",
                    format!("“{}” isn't a name in what the reader has read.", utf16::take(name, 40)),
                )
            })?;
            names.push(known);
        }
        let mut moments = Vec::new();
        for quote in &asked.quotes {
            moments.extend(self.quoted(quote)?);
        }
        if names.len() > 2 || (names.is_empty() && moments.is_empty()) {
            return Err(wrong(
                "The book's edge needs one or two names, or quotes to mark on it.",
            ));
        }
        let focus = words(&asked.focus);
        let pointed = (!focus.is_empty()).then(|| self.book.find(&focus)).flatten();
        let open = pointed.and_then(|one| moments.iter().position(|moment| *moment == one));
        let open = open.or_else(|| (moments.len() == 1).then_some(0));
        let title = self.head(&asked.title)?;
        Ok(edge(self.book, &names, &moments, &title, open))
    }

    fn ties(&self, asked: &Asked) -> Result<Picture, Unmet> {
        let mut nodes = Vec::new();
        let mut blanks = Vec::new();
        for node in &asked.nodes {
            let name = self.text(&node.name, LONGEST_NAME)?;
            let detail = self.text(&node.detail, LONGEST_DETAIL)?;
            if node.hidden {
                blanks.push(name.clone());
            }
            nodes.push(json!({"id": name, "name": name, "detail": detail}));
        }
        let there = |name: &str| nodes.iter().any(|node| node.get("id").is_some_and(|id| id == name));
        let (mut joined, mut lines, mut first) = (Vec::new(), Vec::new(), None);
        for link in &asked.links {
            let (from, to) = (utf16::trim(&link.from), utf16::trim(&link.to));
            if !there(from) || !there(to) || from == to {
                return Err(wrong(
                    "Every link joins two different names from nodes, written the same way.",
                ));
            }
            let label = self.text(&link.label, LONGEST_NAME)?;
            let quoted = self.quoted(&link.quote)?;
            let source = match (&quoted, link.imagined) {
                (_, true) => "whatif",
                (Some(_), false) => "quoted",
                (None, false) => "reading",
            };
            first = first.or(quoted);
            lines.push(match (label.is_empty(), link.cause) {
                (true, _) => format!("{from} and {to}."),
                (false, true) => sentence(&format!("{from}, then {to}: {label}")),
                (false, false) => sentence(&format!("{from} and {to}: {label}")),
            });
            let kind = if link.cause { "cause" } else { "tie" };
            joined.push(json!({"from": from, "to": to, "label": label, "kind": kind, "source": source}));
        }
        if nodes.len() < 2 || joined.is_empty() {
            return Err(wrong("Ties need at least two nodes and one link."));
        }
        let focus = Some(utf16::trim(&asked.focus)).filter(|focus| there(focus));
        let focus = focus.map_or_else(
            || joined.first().and_then(|link| link.get("from")).cloned(),
            |one| Some(one.into()),
        );
        let title = self.head(&asked.title)?;
        let hidden = |line: &String| blanks.iter().all(|name| !line.contains(name.as_str()));
        let told: Vec<String> = lines.into_iter().filter(hidden).collect();
        let told = if told.is_empty() {
            "Some names are hidden until the reader says them.".to_owned()
        } else {
            shortened(&told)
        };
        let lit: Vec<&str> = Some(utf16::trim(&asked.lit))
            .filter(|lit| there(lit))
            .into_iter()
            .collect();
        Ok(Picture {
            kind: Kind::Ties,
            source: imagined(asked.imagined || asked.links.iter().any(|link| link.imagined)),
            plain: format!("{} {told}", sentence(&title)).trim_start().to_owned(),
            quoted: first,
            data: fields(
                json!({"title": title, "nodes": nodes, "links": joined, "focus": focus.unwrap_or_default(),
                "shape": if asked.ring { "ring" } else { "web" }, "blanks": blanks, "lit": lit}),
            ),
        })
    }

    fn place(&self, asked: &Asked) -> Result<Picture, Unmet> {
        let quoted = self.quoted(&asked.quote)?;
        let mut places = Vec::new();
        for spot in &asked.places {
            let name = self.text(&spot.name, LONGEST_NAME)?;
            places.push(json!({"id": name, "name": name, "x": spot.x, "y": spot.y}));
        }
        let there = |name: &str| places.iter().any(|spot| spot.get("id").is_some_and(|id| id == name));
        let mut people = Vec::new();
        for one in &asked.people {
            let (name, at) = (self.text(&one.name, LONGEST_NAME)?, utf16::trim(&one.at));
            if !there(at) {
                return Err(wrong("Everyone stands at the name of one of the places."));
            }
            people.push(json!({"id": name, "name": name, "at": at}));
        }
        let mut ways = Vec::new();
        for (way, number) in asked.ways.iter().zip(1..) {
            let state = if way.state.is_empty() { "there" } else { &way.state };
            ways.push(json!({"id": format!("way-{number}"), "path": way.path, "state": state}));
        }
        let waters: Vec<Value> = asked
            .waters
            .iter()
            .map(|water| json!({"path": water.path, "width": water.width}))
            .collect();
        if places.is_empty() {
            return Err(wrong("A place needs at least one name in places."));
        }
        let focus = Some(utf16::trim(&asked.focus))
            .filter(|focus| there(focus))
            .unwrap_or_default();
        let made_up = asked.imagined || asked.ways.iter().any(|way| way.state == "imagined");
        Ok(Picture {
            kind: Kind::Place,
            source: imagined(made_up),
            plain: self.summary(asked)?,
            data: fields(
                json!({"line": mark(quoted.as_ref()), "waters": waters, "ways": ways, "places": places,
                "people": people, "rise": asked.rise, "focus": focus}),
            ),
            quoted,
        })
    }

    fn count(&self, asked: &Asked, moved: Option<f64>) -> Result<Picture, Unmet> {
        let quoted = self.quoted(&asked.quote)?;
        let (Some(start), Some(every), Some(end)) = (asked.start, asked.every, asked.end) else {
            return Err(wrong("A count needs start, every and end."));
        };
        if start < 0.0 || every <= 0.0 || end <= 0.0 || !(0.0..=end).contains(&asked.time) {
            return Err(wrong("Keep every and end above 0, and time between 0 and end."));
        }
        let control = match &asked.control {
            None => Value::Null,
            Some(control) => {
                if control.min >= control.max || control.step <= 0.0 {
                    return Err(wrong("A control needs min below max, and a step above 0."));
                }
                let value = moved.unwrap_or(control.value).clamp(control.min, control.max);
                json!({"id": CONTROL, "label": self.text(&control.label, LONGEST_NAME)?, "value": value,
                    "min": control.min, "max": control.max, "step": control.step})
            }
        };
        let mut data = json!({"line": mark(quoted.as_ref()), "one": self.text(&asked.one, LONGEST_NAME)?,
            "many": self.text(&asked.many, LONGEST_NAME)?, "start": start, "every": every,
            "unit": self.text(&asked.unit, LONGEST_NAME)?, "time": asked.time, "end": end, "hidden": asked.hidden,
            "control": control});
        if let (Some(kept), Some(data)) = (asked.kept, data.as_object_mut()) {
            data.insert("kept".to_owned(), kept.into());
        }
        Ok(Picture {
            kind: Kind::Count,
            source: imagined(asked.imagined),
            plain: self.summary(asked)?,
            data: fields(data),
            quoted,
        })
    }

    fn question(&self, question: &Question) -> Result<Value, Unmet> {
        let text = self.text(&question.text, 240)?;
        if text.is_empty() {
            return Ok(Value::Null);
        }
        if !(2..=4).contains(&question.choices.len()) {
            return Err(wrong("Offer two to four choices."));
        }
        let mut choices = Vec::new();
        for (choice, number) in question.choices.iter().zip(1..) {
            let text = capital(&self.text(choice, 120)?);
            choices.push(json!({"id": format!("choice-{number}"), "text": text}));
        }
        Ok(json!({"text": capital(&text), "choices": choices}))
    }
}

const fn imagined(yes: bool) -> Source {
    if yes { Source::WhatIf } else { Source::Reading }
}

fn mark(quoted: Option<&Excerpt>) -> &str {
    quoted.map_or("", |quoted| quoted.mark.as_str())
}

pub(super) fn passage(book: &Book, found: Excerpt, echo: Option<&Excerpt>, lit: &str) -> Picture {
    let lit = Some(utf16::trim(lit))
        .filter(|lit| found.mark.contains(lit))
        .unwrap_or_default();
    let mut plain = format!("From {}: “{}”", chapter(found.chapter).to_lowercase(), found.mark);
    if let Some(echo) = echo {
        plain = format!(
            "{plain} And from {}: “{}”",
            chapter(echo.chapter).to_lowercase(),
            echo.mark
        );
    }
    Picture {
        kind: Kind::Passage,
        source: Source::Quoted,
        plain,
        data: fields(
            json!({"heading": utf16::take(&book.heading(found.chapter), LONGEST_NAME), "text": book.page(&found),
            "quote": found.mark, "lifted": true, "lit": lit, "echo": mark(echo),
            "echoFrom": echo.map_or_else(String::new, |echo| chapter(echo.chapter))}),
        ),
        quoted: Some(found),
    }
}

fn numbers(chapters: &[i32]) -> String {
    let shown: Vec<String> = chapters.iter().take(6).map(ToString::to_string).collect();
    let more = chapters.len().saturating_sub(shown.len());
    let one = if chapters.len() == 1 { "chapter" } else { "chapters" };
    if more > 0 {
        format!("{one} {} and {more} more", shown.join(", "))
    } else {
        format!("{one} {}", listed(&shown))
    }
}

pub(super) fn edge(book: &Book, names: &[String], moments: &[Excerpt], title: &str, open: Option<usize>) -> Picture {
    let sized = book.chapters();
    let many = sized.len() > 60;
    let chapters: Vec<Value> = sized
        .iter()
        .map(|(number, size)| {
            let title = if many { String::new() } else { book.heading(*number) };
            json!({"number": number, "title": utf16::take(&title, LONGEST_NAME), "size": size})
        })
        .collect();
    let (mut people, mut told) = (Vec::new(), Vec::new());
    for name in names {
        let slices = book.slices(name);
        let mut seen: Vec<i32> = slices.iter().map(|slice| slice.chapter).collect();
        seen.dedup();
        told.push(format!("{name} is named in {}.", numbers(&seen)));
        let known = book.times(name) >= LEAST_MENTIONS;
        let on: Vec<Value> = slices
            .iter()
            .filter(|_| known)
            .map(|slice| json!({"chapter": slice.chapter, "at": slice.at, "much": slice.much}))
            .collect();
        people.push(json!({"id": name, "name": name, "on": on}));
    }
    let marked: Vec<Value> = moments
        .iter()
        .zip(1..)
        .map(|(one, number)| {
            let who: Vec<&String> = names.iter().filter(|name| one.mark.contains(name.as_str())).collect();
            told.push(format!("{}: “{}”", chapter(one.chapter), one.mark));
            json!({"id": format!("moment-{number}"), "who": who, "chapter": one.chapter, "at": book.at(one),
                "quote": one.mark})
        })
        .collect();
    let head = Some(sentence(title)).filter(|title| !title.is_empty());
    Picture {
        kind: Kind::Edge,
        source: Source::Known,
        plain: head.into_iter().chain(told).collect::<Vec<_>>().join(" "),
        quoted: moments.first().cloned(),
        data: fields(
            json!({"title": title, "chapters": chapters, "people": people, "moments": marked,
            "open": open.map_or_else(String::new, |at| format!("moment-{}", at + 1))}),
        ),
    }
}

pub(super) fn draw(book: &Book, asked: &Map<String, Value>, moved: Option<f64>) -> Result<Picture, Unmet> {
    let read: Asked = serde_json::from_value(Value::Object(asked.clone()))
        .map_err(|error| wrong(format!("That picture can't be read: {error}.")))?;
    let artist = Artist { book };
    let kind = Kind::read(&read.kind).ok_or_else(|| wrong("The kind must be passage, edge, ties, place or count."))?;
    let mut picture = match kind {
        Kind::Passage => artist.passage(&read)?,
        Kind::Edge => artist.edge(&read)?,
        Kind::Ties => artist.ties(&read)?,
        Kind::Place => artist.place(&read)?,
        Kind::Count => artist.count(&read, moved)?,
    };
    if let Some(question) = &read.question {
        picture.data.insert("ask".to_owned(), artist.question(question)?);
    }
    if check::allowed(&picture) {
        Ok(picture)
    } else {
        Err(wrong(
            "That picture is too large or has a value out of range. Keep x from 0 to 100, y from 0 to 130, and shares \
             from 0 to 1.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::super::book::tests::book;
    use super::*;

    fn drawn(asked: Value) -> Result<Picture, &'static str> {
        draw(&book(), &fields(asked), None).map_err(|unmet| unmet.reason)
    }

    fn count() -> Value {
        json!({"kind": "count", "summary": "the lamps double each year", "one": "lamp", "many": "lamps", "start": 2,
            "every": 1, "unit": "years", "end": 10, "control": {"label": "new lamps", "value": 2, "min": 0, "max": 6, "step": 1}})
    }

    #[test]
    fn a_passage_is_the_books_own_words_or_nothing() {
        let found = drawn(json!({"kind": "passage", "quote": "the tide was loud at Saltmere", "lit": "loud"}));
        let found = found.unwrap_or_else(|reason| unreachable!("{reason}"));
        assert_eq!(found.source, Source::Quoted);
        let quote = "The tide was loud at Saltmere, and Jory never looked back.";
        assert_eq!(found.data["quote"], quote);
        assert!(found.data["text"].as_str().is_some_and(|page| page.contains(quote)));
        assert_eq!(found.data["lit"], "loud");
        assert_eq!(found.quoted.map(|one| one.chapter), Some(2));
        for quote in ["the tide was quiet at Saltmere", "the tide"] {
            assert_eq!(
                drawn(json!({"kind": "passage", "quote": quote})),
                Err("quote_not_found")
            );
        }
    }

    #[test]
    fn the_books_edge_shows_where_names_are_and_claims_nothing_else() {
        let found =
            drawn(json!({"kind": "edge", "names": ["Jory", "Mara’s"], "quotes": ["Mara found the key beside"]}));
        let found = found.unwrap_or_else(|reason| unreachable!("{reason}"));
        assert_eq!(found.source, Source::Known);
        assert_eq!(found.data["people"][1]["id"], "Mara");
        assert_eq!(found.data["people"][0]["on"].as_array().map(Vec::len), Some(4));
        assert_eq!(found.data["chapters"].as_array().map(Vec::len), Some(3));
        assert_eq!(found.data["open"], "moment-1");
        assert_eq!(found.data["moments"][0]["who"], json!(["Mara"]));
        assert!(
            found.plain.starts_with("Jory is named in chapters 1, 2 and 3."),
            "{}",
            found.plain
        );
        assert_eq!(
            drawn(json!({"kind": "edge", "names": ["Corin"]})),
            Err("past_the_readers_place")
        );
    }

    #[test]
    fn a_name_seen_once_or_twice_shows_no_pages() {
        let found = edge(&book(), &["Saltmere".to_owned()], &[], "", None);
        assert_eq!(found.data["people"][0]["on"], json!([]));
    }

    #[test]
    fn ties_say_what_is_quoted_read_or_imagined() {
        let ties = |links: Value| {
            drawn(
                json!({"kind": "ties", "links": links, "nodes": [{"name": "Jory", "detail": "keeps the key"},
                {"name": "Mara"}, {"name": "the key", "hidden": true}]}),
            )
        };
        let read = ties(json!([{"from": "Jory", "to": "Mara", "label": "hides it from her"}]));
        assert!(
            matches!(read, Ok(one) if one.source == Source::Reading && one.data["focus"] == "Jory"
            && one.plain == "Jory and Mara: hides it from her.")
        );
        let whatif =
            ties(json!([{"from": "Jory", "to": "the key", "label": "loses it", "cause": true, "imagined": true}]));
        assert!(matches!(whatif, Ok(one) if one.source == Source::WhatIf && !one.plain.contains("key")));
        let quoted = ties(json!([{"from": "Jory", "to": "Mara", "quote": "She told Jory nothing at all"}]));
        assert!(matches!(quoted, Ok(one) if one.data["links"][0]["source"] == "quoted" && one.quoted.is_some()));
        assert_eq!(ties(json!([{"from": "Jory", "to": "Corin"}])), Err("invalid_picture"));
        let label = json!([{"from": "Jory", "to": "Mara", "label": "is really Corin's son"}]);
        assert_eq!(ties(label), Err("past_the_readers_place"));
    }

    #[test]
    fn a_place_stays_on_its_chart() {
        let place = |x: f64| {
            drawn(
                json!({"kind": "place", "summary": "the stair goes down to the water", "quote": "the tide was loud at Saltmere",
                "places": [{"name": "Saltmere", "x": x, "y": 20}], "people": [{"name": "Jory", "at": "Saltmere"}],
                "ways": [{"path": [[0, 0], [50, 60]], "state": "imagined"}]}),
            )
        };
        assert!(matches!(place(40.0), Ok(one) if one.source == Source::WhatIf && one.data["line"] != ""));
        assert_eq!(place(140.0), Err("invalid_picture"));
        assert_eq!(
            drawn(json!({"kind": "place", "places": [{"name": "Saltmere", "x": 1, "y": 1}]})),
            Err("invalid_picture")
        );
    }

    #[test]
    fn a_count_takes_the_readers_value_over_the_agents() {
        let value = |moved| {
            let one = draw(&book(), &fields(count()), moved).unwrap_or_else(|unmet| unreachable!("{}", unmet.words));
            one.data["control"]["value"].as_f64()
        };
        assert_eq!(value(None), Some(2.0));
        assert_eq!(value(Some(5.0)), Some(5.0));
        assert_eq!(value(Some(50.0)), Some(6.0), "never outside the control");
        let mut endless = count();
        endless["every"] = json!(0);
        assert_eq!(drawn(endless), Err("invalid_picture"));
    }

    #[test]
    fn a_question_holds_back_over_any_picture() {
        let mut asked = count();
        asked["question"] = json!({"text": "how many by then?", "choices": ["ten", "a thousand"]});
        assert!(matches!(drawn(asked), Ok(one) if one.data["ask"]["choices"][1]["text"] == "A thousand"));
        let mut one = count();
        one["question"] = json!({"text": "how many?", "choices": ["ten"]});
        assert_eq!(drawn(one), Err("invalid_picture"));
        let mut cleared = count();
        cleared["question"] = json!({"text": ""});
        assert!(matches!(drawn(cleared), Ok(one) if one.data["ask"].is_null()));
    }

    #[test]
    fn anything_else_is_refused_with_words_the_agent_can_use() {
        assert_eq!(drawn(json!({"kind": "web page"})), Err("invalid_picture"));
        assert_eq!(
            drawn(json!({"kind": "count", "link": "https://elsewhere.example"})),
            Err("invalid_picture")
        );
        let refused = draw(
            &book(),
            &fields(
                json!({"kind": "ties", "title": "Corin's plan", "nodes": [{"name": "Jory"},
            {"name": "Mara"}], "links": [{"from": "Jory", "to": "Mara"}]}),
            ),
            None,
        );
        assert!(matches!(refused, Err(unmet) if unmet.words.contains("Corin")));
    }
}
