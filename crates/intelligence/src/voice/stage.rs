use std::collections::VecDeque;

use serde_json::{Map, Value, json};
use wordperch_core::utf16;
use wordperch_voice_api::Unmet;

use draw::{draw, edge, passage, unmet};
use known::{Known, Subject};
use picture::{Cue, Kind, Picture};
use words::{Said, Word, words};

pub(super) use ahead::ahead;
pub(super) use book::Book;
pub(super) use tools::{HOW, tools};

mod ahead;
mod asked;
mod book;
mod check;
mod draw;
mod known;
mod picture;
#[cfg(test)]
mod tests;
mod tools;
mod words;

const MOST_ASKED: usize = 12;
const MOST_KEPT: usize = 40;
const MOST_WAITING: usize = 6;
const LONGEST_ID: usize = 60;

#[derive(Debug)]
struct Surface {
    id: String,
    asked: Option<Map<String, Value>>,
    moved: Option<f64>,
    picture: Picture,
}

#[derive(Debug)]
struct Held {
    words: Vec<Word>,
    call: String,
    tool: String,
    fields: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Refused {
    pub(super) call: String,
    pub(super) asks: bool,
    pub(super) words: String,
}

#[derive(Debug, Default)]
struct Answer {
    number: u32,
    said: Said,
    known: Known,
    held: Vec<Held>,
    asked: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Touched {
    Asked(String),
    Moved(String),
}

#[derive(Debug, Default)]
pub(super) struct Stage {
    book: Option<Book>,
    answer: Answer,
    open: bool,
    drawn: bool,
    surfaces: VecDeque<Surface>,
    up: Option<String>,
    waiting: Vec<(String, Option<String>)>,
    looking: Option<i64>,
    made: usize,
    out: Vec<Value>,
    refused: Vec<Refused>,
}

#[derive(Debug)]
struct Drawn {
    id: String,
    asked: Map<String, Value>,
    moved: Option<f64>,
    picture: Picture,
}

fn text(fields: &Map<String, Value>, key: &str) -> String {
    let said = fields.get(key).and_then(Value::as_str).unwrap_or_default();
    utf16::trim(said).to_owned()
}

fn named(picture: &str) -> Result<String, Unmet> {
    let id: String = picture
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(LONGEST_ID)
        .collect();
    if id.chars().any(|c| c.is_ascii_alphanumeric()) {
        Ok(format!("agent-{id}"))
    } else {
        Err(unmet(
            "invalid_picture",
            "Give the picture a short name in picture, such as web.",
        ))
    }
}

fn questions(tool: &str, fields: &Map<String, Value>) -> bool {
    tool == "ask" && !text(fields, "text").trim().is_empty()
}

fn ids(picture: &Picture) -> Vec<&str> {
    ["people", "nodes", "places", "moments"]
        .iter()
        .filter_map(|key| picture.data.get(*key)?.as_array())
        .flatten()
        .filter_map(|one| one.get("id")?.as_str())
        .collect()
}

fn grown(before: &Picture, after: &Picture) -> Option<String> {
    if before.quoted.is_some() && before.quoted == after.quoted {
        return Some("quote".to_owned());
    }
    let there = ids(before);
    let focus = after.data.get("focus").and_then(Value::as_str);
    let wanted = focus.into_iter().chain(ids(after));
    let mut both = wanted.filter(|id| !id.starts_with("moment-") && there.contains(id));
    both.next().map(str::to_owned)
}

fn control(picture: &Picture) -> Option<(String, f64)> {
    let control = picture.data.get("control")?;
    Some((
        control.get("label")?.as_str()?.to_owned(),
        control.get("value")?.as_f64()?,
    ))
}

fn answered(fields: &mut Map<String, Value>, picture: &mut Picture) -> bool {
    fields.remove("question");
    picture.data.remove("ask").is_some_and(|ask| !ask.is_null())
}

impl Stage {
    pub(super) fn new(book: Option<Book>) -> Self {
        Self {
            book,
            ..Self::default()
        }
    }

    pub(super) const fn ready(&self) -> bool {
        self.book.is_some()
    }

    pub(super) fn take(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.out)
    }

    pub(super) fn refused(&mut self) -> Vec<Refused> {
        std::mem::take(&mut self.refused)
    }

    fn refuse(&mut self, (call, tool): (&str, &str), asks: bool, unmet: &Unmet) {
        let (what, instead) = match tool {
            "ask" if asks => ("question", "Ask it aloud now instead, in a few words,"),
            "ask" => ("question", "Carry on without it,"),
            _ => ("picture", "If it still helps, say it aloud instead,"),
        };
        let words = format!(
            "From WordPerch, not the reader: they can't see that {what}. {} {instead} with nothing they haven't read. \
             Don't mention that it's missing.",
            unmet.words
        );
        self.refused.push(Refused {
            call: call.to_owned(),
            asks,
            words,
        });
    }

    fn surface(&self, id: &str) -> Option<&Surface> {
        self.surfaces.iter().find(|one| one.id == id)
    }

    fn end(&self) -> Cue {
        let (at, sound) = self.answer.said.end();
        Cue {
            answer: self.answer.number,
            at,
            sound,
        }
    }

    fn turn_to(&mut self, answer: u32) -> bool {
        if answer > self.answer.number {
            self.answer = Answer {
                number: answer,
                ..Answer::default()
            };
            self.open = true;
            let start = Cue {
                answer,
                at: 0,
                sound: 0,
            };
            for (id, from) in std::mem::take(&mut self.waiting) {
                self.send(&id, start, from.as_deref());
            }
            if let Some(chapter) = self.looking {
                self.look(Some(chapter));
            }
        }
        answer == self.answer.number && self.open
    }

    fn send(&mut self, id: &str, cue: Cue, from: Option<&str>) {
        if let Some(surface) = self.surface(id) {
            let event = surface.picture.event(id, cue, from);
            self.out.push(event);
            self.up = Some(id.to_owned());
        }
    }

    pub(super) fn sounds(&mut self, answer: u32, bytes: usize) {
        if self.ready() && self.turn_to(answer) {
            self.answer.said.sounds(bytes);
        }
    }

    pub(super) fn hear(&mut self, answer: u32, text: &str, last: bool) {
        if !self.ready() || !self.turn_to(answer) {
            return;
        }
        self.answer.said.hear(text, last);
        self.release();
        if last {
            for held in std::mem::take(&mut self.answer.held) {
                let unsaid = "Your answer never had the words it was to appear with.";
                let asks = questions(&held.tool, &held.fields);
                self.refuse((&held.call, &held.tool), asks, &unmet("words_not_said", unsaid));
            }
        }
        self.know(last);
    }

    fn know(&mut self, last: bool) {
        let Some(book) = self.book.as_ref().filter(|_| !self.drawn) else {
            return;
        };
        let found = self.answer.known.hear(book, &self.answer.said, last);
        let mut pictures = Vec::new();
        for one in found {
            let picture = match one.subject {
                Subject::Quote(quote) => passage(book, quote, None, ""),
                Subject::Names(names) => {
                    let moment: Vec<_> = book.moment(&names).into_iter().collect();
                    edge(book, &names, &moment, "", None)
                }
            };
            let cue = Cue {
                answer: self.answer.number,
                at: one.at,
                sound: one.sound,
            };
            if check::allowed(&picture) {
                pictures.push((picture, cue));
            }
        }
        for (picture, cue) in pictures {
            self.show_known(picture, cue);
        }
    }

    fn show_known(&mut self, picture: Picture, cue: Cue) {
        let made = self.made + 1;
        let up = self.up.as_deref().and_then(|up| self.surface(up));
        let same = up.filter(|up| {
            let shared = ids(&picture)
                .iter()
                .any(|id| !id.starts_with("moment-") && ids(&up.picture).contains(id));
            up.asked.is_none() && picture.kind == Kind::Edge && up.picture.kind == Kind::Edge && shared
        });
        let (id, from) = if let Some(same) = same {
            (same.id.clone(), None)
        } else {
            let from = up.and_then(|up| grown(&up.picture, &picture));
            (format!("known-{made}"), from)
        };
        self.made = made;
        self.keep(&id, None, picture);
        self.send(&id, cue, from.as_deref());
    }

    fn keep(&mut self, id: &str, asked: Option<Map<String, Value>>, picture: Picture) {
        if let Some(surface) = self.surfaces.iter_mut().find(|one| one.id == id) {
            surface.asked = asked;
            surface.picture = picture;
            return;
        }
        self.surfaces.push_back(Surface {
            id: id.to_owned(),
            asked,
            moved: None,
            picture,
        });
        if self.surfaces.len() > MOST_KEPT {
            self.surfaces.pop_front();
        }
    }

    pub(super) fn called(&mut self, answer: u32, (call, tool): (&str, &str), arguments: &str) {
        if !self.turn_to(answer) || self.answer.asked > MOST_ASKED {
            return;
        }
        self.answer.asked += 1;
        if self.answer.asked > MOST_ASKED {
            return self.refuse(
                (call, tool),
                false,
                &unmet("too_many", "One answer can't show any more."),
            );
        }
        let mut fields = match tools::fields(arguments) {
            Ok(fields) => fields,
            Err(unmet) => return self.refuse((call, tool), false, &unmet),
        };
        let asks = questions(tool, &fields);
        let spoken = fields.remove("words").and_then(|said| said.as_str().map(words));
        match spoken.filter(|words| !words.is_empty()) {
            Some(words) => {
                if !self.awaited(&fields)
                    && let Err(unmet) = self.drawn(tool, fields.clone())
                {
                    return self.refuse((call, tool), asks, &unmet);
                }
                self.answer.held.push(Held {
                    words,
                    call: call.to_owned(),
                    tool: tool.to_owned(),
                    fields,
                });
                self.release();
            }
            None => {
                if let Err(unmet) = self.draw(tool, fields, None) {
                    self.refuse((call, tool), asks, &unmet);
                }
            }
        }
    }

    fn awaited(&self, fields: &Map<String, Value>) -> bool {
        let picture = named(&text(fields, "picture")).ok();
        let held = |held: &Held| named(&text(&held.fields, "picture")).ok() == picture;
        picture.is_some() && self.answer.held.iter().any(held)
    }

    fn release(&mut self) {
        let mut waiting = Vec::new();
        for held in std::mem::take(&mut self.answer.held) {
            let place = self.answer.said.find(&held.words).map(|word| (word.at, word.sound));
            let Some((at, sound)) = place else {
                waiting.push(held);
                continue;
            };
            let cue = Cue {
                answer: self.answer.number,
                at,
                sound,
            };
            let asks = questions(&held.tool, &held.fields);
            if let Err(unmet) = self.draw(&held.tool, held.fields, Some(cue)) {
                self.refuse((&held.call, &held.tool), asks, &unmet);
            }
        }
        self.answer.held = waiting;
    }

    pub(super) fn call(&mut self, tool: &str, arguments: &str) -> Result<String, Unmet> {
        let mut fields = tools::fields(arguments)?;
        fields.remove("words");
        self.draw(tool, fields, None)
    }

    fn drawn(&self, tool: &str, mut fields: Map<String, Value>) -> Result<Drawn, Unmet> {
        let id = named(&text(&fields, "picture"))?;
        fields.remove("picture");
        let there = self.surface(&id);
        let before = there.and_then(|one| one.asked.clone());
        let moved = there.and_then(|one| one.moved);
        let asked = match (tool, before) {
            ("show", _) => fields,
            ("change" | "point" | "ask", Some(mut before)) => {
                before.extend(tools::changes(tool, &before, fields)?);
                before
            }
            ("change" | "point" | "ask", None) => {
                return Err(unmet(
                    "no_such_picture",
                    "That picture isn't there. Use show first, with a name of your own.",
                ));
            }
            _ => return Err(unmet("unknown_tool", "WordPerch doesn't have that tool.")),
        };
        let Some(book) = &self.book else {
            return Err(unmet(
                "no_book",
                "There's no book in this conversation, so there's nothing to draw from.",
            ));
        };
        let picture = draw(book, &asked, moved)?;
        Ok(Drawn {
            id,
            asked,
            moved,
            picture,
        })
    }

    fn draw(&mut self, tool: &str, fields: Map<String, Value>, cue: Option<Cue>) -> Result<String, Unmet> {
        let Drawn {
            id,
            asked,
            moved,
            picture,
        } = self.drawn(tool, fields)?;
        let up = self
            .up
            .as_deref()
            .filter(|up| *up != id)
            .and_then(|up| self.surface(up));
        let from = up.and_then(|up| grown(&up.picture, &picture));
        let told = match control(&picture).filter(|_| moved.is_some()) {
            Some((label, value)) => format!("It's shown. The reader set “{label}” to {value}, and that stays."),
            None => "It's shown.".to_owned(),
        };
        self.keep(&id, Some(asked), picture);
        self.drawn = true;
        self.place(id, cue, from);
        Ok(told)
    }

    fn place(&mut self, id: String, cue: Option<Cue>, from: Option<String>) {
        if self.open {
            let cue = cue.unwrap_or_else(|| self.end());
            return self.send(&id, cue, from.as_deref());
        }
        let from = match self.waiting.iter().position(|(waiting, _)| *waiting == id) {
            Some(at) => self.waiting.remove(at).1,
            None => from,
        };
        self.waiting.push((id, from));
        if self.waiting.len() > MOST_WAITING {
            self.waiting.remove(0);
        }
    }

    pub(super) fn look(&mut self, chapter: Option<i64>) {
        let before = std::mem::replace(&mut self.looking, chapter);
        if !self.ready() || !self.open || (chapter.is_none() && before.is_none()) {
            return;
        }
        let looking = chapter.map_or(Value::Null, |chapter| json!({"chapter": chapter}));
        let up = self.up.clone().unwrap_or_default();
        let event = self.end().event(&up, json!({"plain": "", "looking": looking}));
        self.out.push(event);
    }

    pub(super) fn turned(&mut self) {
        self.stopped();
        self.drawn = false;
        let Some(id) = self.up.clone() else { return };
        let Some(surface) = self.surfaces.iter_mut().find(|one| one.id == id) else {
            return;
        };
        let asked = surface.asked.as_mut();
        if asked.is_some_and(|asked| answered(asked, &mut surface.picture)) {
            self.waiting.push((id, None));
        }
    }

    pub(super) fn stopped(&mut self) {
        self.open = false;
        self.answer.held.clear();
        self.waiting.clear();
        self.out.clear();
    }

    pub(super) fn dropped(&mut self) {
        self.waiting.clear();
        self.look(None);
    }

    pub(super) fn touched(&mut self, touch: &Map<String, Value>) -> Option<Touched> {
        let id = text(touch, "surface");
        let thing = text(touch, "thing");
        let surface = self.surfaces.iter_mut().find(|one| one.id == id)?;
        let control = surface.picture.data.get_mut("control").and_then(Value::as_object_mut);
        if let Some(control) = control.filter(|control| control.get("id").is_some_and(|id| *id == thing)) {
            let number = |key: &str| control.get(key).and_then(Value::as_f64);
            let (min, max) = (number("min")?, number("max")?);
            let value = touch.get("value")?.as_f64()?.clamp(min, max);
            let label = control.get("label")?.as_str()?.to_owned();
            control.insert("value".to_owned(), value.into());
            surface.moved = Some(value);
            return Some(Touched::Moved(format!("The reader set “{label}” to {value}.")));
        }
        let said = text(touch, "words");
        let fits = !said.is_empty() && check::plain(&said, tools::LONGEST_TOUCH);
        fits.then_some(Touched::Asked(said))
    }
}
