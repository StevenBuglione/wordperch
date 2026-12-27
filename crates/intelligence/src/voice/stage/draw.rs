use serde_json::{Map, Value, json};
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::ahead::Past;
use wordperch_voice_api::Unmet;

use super::asked::{Asked, Question};
use super::book::{Book, Excerpt};
use super::cards::told_by_agent;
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

pub(super) const UNREADABLE: &str = "That picture can't be read";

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

fn fields(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => Map::new(),
    }
}

fn why(past: &Past) -> String {
    match past {
        Past::Name(word) | Past::Stranger(word) | Past::Script(Some(word)) => format!(
            "“{word}” isn't in what the reader has read. If it's an ordinary word, write it in small letters. If it's a \
             name, leave it out."
        ),
        Past::Form(name) => format!(
            "The reader has met each word of “{name}”, but not that name. Use a name from what they have read, or leave \
             it out."
        ),
        Past::Chapter(chapter) => format!("The reader hasn't come to Chapter {chapter}. Leave it out."),
        Past::Words | Past::Script(None) => {
            "Those words aren't in what the reader has read. Say it another way, or leave it out.".to_owned()
        }
        Past::Unsure(_) => {
            "WordPerch can't check names in this book. Quote it, or use only words the reader has read.".to_owned()
        }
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
        self.book.past(text).map_or_else(
            || Ok(text.to_owned()),
            |past| Err(unmet("past_the_readers_place", why(&past))),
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
        if !self.book.numbered() {
            return Err(wrong(
                "This book's chapters have no numbers, so its edge can't be drawn. Show a passage or ties instead.",
            ));
        }
        let mut names = Vec::new();
        for name in &asked.names {
            let known = self.book.known_name(name).ok_or_else(|| {
                unmet(
                    "past_the_readers_place",
                    format!(
                        "“{}” isn't among the people and places listed so far.",
                        utf16::take(name, 40)
                    ),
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
            nodes.push((name, detail));
        }
        let there = |name: &str| nodes.iter().any(|(known, _)| known == name);
        let (mut joined, mut lines, mut cited) = (Vec::new(), Vec::new(), Vec::new());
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
            cited.extend(quoted);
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
        let guessed: Vec<String> = blanks.iter().map(|name| name.to_lowercase()).collect();
        let open = |line: &str| {
            let line = line.to_lowercase();
            guessed.iter().all(|name| !line.contains(name))
        };
        let told: Vec<String> = lines.into_iter().filter(|line| open(line)).collect();
        let told = if told.is_empty() {
            "Some names are hidden until the reader says them.".to_owned()
        } else {
            shortened(&told)
        };
        let headed = if open(&title) { title.as_str() } else { "" };
        let lit: Vec<&str> = Some(utf16::trim(&asked.lit))
            .filter(|lit| there(lit))
            .into_iter()
            .collect();
        let nodes: Vec<Value> = nodes
            .iter()
            .map(|(name, detail)| {
                let line = self.line(name, &cited, &blanks);
                json!({"id": name, "name": name, "detail": detail, "line": line})
            })
            .collect();
        Ok(Picture {
            kind: Kind::Ties,
            source: imagined(asked.imagined || asked.links.iter().any(|link| link.imagined)),
            plain: format!("{} {told}", sentence(headed)).trim_start().to_owned(),
            quoted: cited.into_iter().next(),
            data: fields(
                json!({"title": title, "nodes": nodes, "links": joined, "focus": focus.unwrap_or_default(),
                "shape": if asked.ring { "ring" } else { "web" }, "blanks": blanks, "lit": lit}),
            ),
        })
    }

    fn line<'a>(&self, name: &str, quotes: &'a [Excerpt], blanks: &[String]) -> &'a str {
        let tells = |quote: &Excerpt, name: &str| quote.mark.contains(name) || self.book.names_in(quote, name);
        let line = quotes
            .iter()
            .find(|quote| tells(quote, name) && !blanks.iter().any(|blank| tells(quote, blank)));
        mark(line)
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
            plain: String::new(),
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
        let held = asked.hidden || asked.question.is_some();
        let time = asked.time.unwrap_or(if held { 0.0 } else { end });
        if start < 0.0 || every <= 0.0 || end <= 0.0 || !(0.0..=end).contains(&time) {
            return Err(wrong("Keep every and end above 0, and time between 0 and end."));
        }
        let control = match &asked.control {
            None => Value::Null,
            Some(control) => {
                if control.min >= control.max || control.step <= 0.0 {
                    return Err(wrong("A control needs min below max, and a step above 0."));
                }
                let per = control.per.unwrap_or(1.0);
                if per <= 0.0 {
                    return Err(wrong("Keep per above 0."));
                }
                let value = moved.unwrap_or(control.value).clamp(control.min, control.max);
                json!({"id": CONTROL, "label": self.text(&control.label, LONGEST_NAME)?, "value": value,
                    "min": control.min, "max": control.max, "step": control.step, "per": per})
            }
        };
        let mut data = json!({"line": mark(quoted.as_ref()), "one": self.text(&asked.one, LONGEST_NAME)?,
            "many": self.text(&asked.many, LONGEST_NAME)?, "start": start, "every": every,
            "unit": self.text(&asked.unit, LONGEST_NAME)?, "time": time, "end": end, "hidden": asked.hidden,
            "control": control});
        if let (Some(kept), Some(data)) = (asked.kept, data.as_object_mut()) {
            data.insert("kept".to_owned(), kept.into());
        }
        Ok(Picture {
            kind: Kind::Count,
            source: imagined(asked.imagined),
            plain: String::new(),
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
    let said = |one: &Excerpt| {
        let chapter = one.numbered.then(|| book.called(one.chapter).to_lowercase());
        format!("{}: “{}”", chapter.as_deref().unwrap_or("the book"), one.mark)
    };
    let mut plain = format!("From {}", said(&found));
    if let Some(echo) = echo {
        plain = format!("{plain} And from {}", said(echo));
    }
    Picture {
        kind: Kind::Passage,
        source: Source::Quoted,
        plain,
        data: fields(
            json!({"heading": utf16::take(&book.heading(found.chapter), LONGEST_NAME), "text": book.page(&found),
            "quote": found.mark, "lifted": true, "lit": lit, "echo": mark(echo),
            "echoFrom": echo.map_or_else(String::new, |echo| book.called(echo.chapter))}),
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
        if book.numbered() && !seen.is_empty() {
            told.push(format!("{name} is named in {}.", numbers(&seen)));
        }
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
        .filter(|one| one.chapter > 0)
        .zip(1..)
        .map(|(one, number)| {
            let who: Vec<&String> = names.iter().filter(|name| book.names_in(one, name)).collect();
            told.push(format!("{}: “{}”", book.called(one.chapter), one.mark));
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
            json!({"title": title, "chapters": chapters, "people": people, "moments": marked, "left": book.left(),
            "open": open.map_or_else(String::new, |at| format!("moment-{}", at + 1))}),
        ),
    }
}

pub(super) fn draw(book: &Book, asked: &Map<String, Value>, moved: Option<f64>) -> Result<Picture, Unmet> {
    let read: Asked = serde_json::from_value(Value::Object(asked.clone()))
        .map_err(|error| wrong(format!("{UNREADABLE}: {error}.")))?;
    let artist = Artist { book };
    let kind = Kind::read(&read.kind).ok_or_else(|| wrong("The kind must be passage, edge, ties, place or count."))?;
    let mut picture = match kind {
        Kind::Passage => artist.passage(&read)?,
        Kind::Edge => artist.edge(&read)?,
        Kind::Ties => artist.ties(&read)?,
        Kind::Place => artist.place(&read)?,
        Kind::Count => artist.count(&read, moved)?,
    };
    if told_by_agent(kind) {
        picture.plain = artist.summary(&read)?;
    }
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
mod tests;
