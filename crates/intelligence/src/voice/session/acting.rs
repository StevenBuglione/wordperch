use rusqlite::{Connection, OptionalExtension as _};
use serde_json::{Map, Value, json};
use wordperch_intelligence_api::voice::session::Reading;
use wordperch_intelligence_api::voice::{Place, place_valid, string, whole};
use wordperch_library_api::ReaderEdition;
use wordperch_library_api::bookmarks::{self, Bookmarks as _};
use wordperch_library_api::notes::{self, Notes as _};
use wordperch_store::{Error, Result, Store};
use wordperch_voice_api::ActionGate;

use crate::voice::commands::{self, Asked, Command, Kept, Unclear};
use crate::voice::places::{self, Edge, Target};
use crate::voice::receipts::{self, Saving};

#[derive(Debug)]
struct Sent {
    id: String,
    command: Command,
    from: Place,
    to: Option<Place>,
    edge: Option<Edge>,
}

#[derive(Debug)]
struct Jump {
    command: Command,
    to: Place,
    edge: Option<Edge>,
    plays: bool,
}

#[derive(Debug)]
enum Waiting {
    Note(Box<notes::Input>),
    Jump(Box<Jump>),
}

#[derive(Debug)]
struct Question {
    id: String,
    about: Waiting,
    aloud: bool,
}

#[derive(Debug)]
enum Last {
    Moved,
    Saved { id: String, kind: Kept },
}

pub(super) struct Acting<'a> {
    pub(super) gate: ActionGate,
    store: &'a Store,
    reader: &'a str,
    book: &'a str,
    talk: String,
    reading: &'a Reading,
    edition: Option<String>,
    at: Place,
    said: String,
    said_at: Option<Place>,
    before: Option<Place>,
    sent: Vec<Sent>,
    question: Option<Question>,
    last: Option<Last>,
}

const fn edge(edge: Edge) -> &'static str {
    match edge {
        Edge::First => "first",
        Edge::Last => "last",
    }
}

const fn reason(unclear: Unclear) -> &'static str {
    match unclear {
        Unclear::Action => "action",
        Unclear::Back => "back",
        Unclear::Chapter => "chapter",
        Unclear::Passage => "passage",
        Unclear::Words => "words",
    }
}

fn place(place: &Place) -> Value {
    json!({"href": place.href, "offset": place.offset})
}

fn unclear(why: Unclear) -> Value {
    json!({"type": "unclear", "reason": reason(why)})
}

fn outcome(id: &str, action: &str, state: &str, more: Value) -> Value {
    let mut frame = json!({"type": "outcome", "id": id, "action": action, "state": state});
    if let (Some(frame), Value::Object(more)) = (frame.as_object_mut(), more) {
        frame.extend(more.into_iter().filter(|(_, value)| !value.is_null()));
    }
    frame
}

fn failed(id: &str, action: &str, why: &str) -> Value {
    outcome(id, action, "failed", json!({"reason": why}))
}

const fn code(error: &Error) -> &'static str {
    match error {
        Error::Failure(code) => code,
        Error::Store(_) | Error::Random(_) | Error::Internal(_) | Error::Unhandled(_) => "voice_action_failed",
    }
}

impl<'a> Acting<'a> {
    pub(super) fn new<C: crate::Config>(talk: &'a super::Talk, id: String, offered: Vec<String>) -> Self {
        let store = talk.tasks.store().as_ref();
        let edition = store.read(|db| Ok::<_, Error>(C::Notes::edition_for(db, &talk.reader, &talk.book)?));
        Self {
            gate: ActionGate::new(offered),
            store,
            reader: &talk.reader,
            book: &talk.book,
            talk: id,
            reading: &talk.reading,
            edition: edition.ok().flatten(),
            at: Place {
                href: talk.reading.href.clone(),
                offset: talk.reading.offset,
            },
            said: String::new(),
            said_at: None,
            before: None,
            sent: Vec::new(),
            question: None,
            last: None,
        }
    }

    pub(super) fn heard<C: crate::Config>(&mut self, turn: u32, text: &str, last: bool) -> Vec<Value> {
        if last && text.trim().is_empty() {
            self.gate.unheard(turn);
            return Vec::new();
        }
        if !self.gate.heard(turn, last) {
            return Vec::new();
        }
        text.clone_into(&mut self.said);
        let moving = self.sent.iter().any(|sent| sent.command.moves());
        self.said_at = (!moving).then(|| self.at.clone());
        let aloud = self
            .question
            .as_mut()
            .is_some_and(|question| std::mem::take(&mut question.aloud));
        let Some(yes) = aloud.then(|| commands::agreed(text)).flatten() else {
            return Vec::new();
        };
        self.gate.stopped();
        self.answered::<C>(yes)
    }

    pub(super) fn proposed<C: crate::Config>(&mut self, action: &str, turn: u32) -> Vec<Value> {
        if !self.gate.admits(action, turn) {
            return Vec::new();
        }
        let (command, plays) = match commands::read(&self.said, action) {
            Asked::Clearly { command, plays } if command.agrees(action) && self.offers(&command) => (command, plays),
            Asked::Declined => return Vec::new(),
            Asked::Clearly { .. } => return self.unsure(Unclear::Action),
            Asked::Unclearly(why) => return self.unsure(why),
        };
        if !self.reading.tracked {
            return vec![json!({"type": "action", "action": action, "turn": turn})];
        }
        let mut frames = self.withdraw();
        let Ok(id) = wordperch_store::uuid() else {
            return frames;
        };
        let name = command.name();
        frames.push(match self.ready::<C>() {
            Ok(edition) => self
                .begin::<C>(&id, &edition, command, plays, turn)
                .unwrap_or_else(|error| failed(&id, name, code(&error))),
            Err(error) => failed(&id, name, code(&error)),
        });
        frames
    }

    fn offers(&self, command: &Command) -> bool {
        self.gate.offered().iter().any(|offered| offered == command.name())
    }

    fn unsure(&self, why: Unclear) -> Vec<Value> {
        self.reading.tracked.then(|| unclear(why)).into_iter().collect()
    }

    fn withdraw(&mut self) -> Vec<Value> {
        let waiting = self.question.take();
        waiting
            .map(|question| outcome(&question.id, question.about.action(), "dismissed", Value::Null))
            .into_iter()
            .collect()
    }

    fn ready<C: crate::Config>(&self) -> Result<String> {
        if !(self.reading.signed_in)() {
            return Err(Error::Failure("sign_in_required"));
        }
        self.store.read(|db| {
            let newest: Option<String> = db
                .query_row(
                    "SELECT id FROM ai_task WHERE principal_id=? AND kind='talk' AND status IN ('queued','running') ORDER BY rowid DESC LIMIT 1",
                    [self.reader],
                    |r| r.get(0),
                )
                .optional()?;
            if newest.is_some_and(|newest| newest != self.talk) {
                return Err(Error::Failure("voice_moved_device"));
            }
            if crate::usage::privacy(db, self.reader, self.book)?.private {
                return Err(Error::Failure("book_private"));
            }
            let edition = C::Notes::edition_for(db, self.reader, self.book)?;
            edition
                .filter(|edition| self.edition.as_ref() == Some(edition))
                .ok_or(Error::Failure("voice_book_changed"))
        })
    }

    fn begin<C: crate::Config>(
        &mut self,
        id: &str,
        edition: &str,
        command: Command,
        plays: bool,
        turn: u32,
    ) -> Result<Value> {
        let command = match (command, &self.last, &self.before) {
            (Command::Undo(None), Some(Last::Moved), Some(_)) => Command::Return,
            (command, ..) => command,
        };
        let spoken_at = self.said_at.clone();
        let name = command.name();
        let send = |acting: &mut Self, command, to: Option<Place>, edge, plays| {
            let frame = json!({"type": "action", "action": name, "turn": turn, "id": id});
            acting.send(id, frame, command, (to, edge), plays)
        };
        let from = self.at.clone();
        let (target, clamped) = match &command {
            Command::Pause | Command::Continue => return Ok(send(self, command, None, None, false)),
            Command::Back { bare: true, .. } if self.before.is_some() => return Ok(unclear(Unclear::Back)),
            Command::Back { passages, .. } => self.stepped(edition, &from, *passages, false)?,
            Command::Forward { passages } => self.stepped(edition, &from, *passages, true)?,
            Command::Chapter(chapter) => {
                let chapter = *chapter;
                let found = self.store.read(|db| places::chapter(db, edition, &from, chapter))?;
                (found, None)
            }
            Command::Return => match self.before.clone() {
                Some(before) => (Target::Found(before), None),
                None => return Ok(failed(id, name, "voice_nowhere_to_return")),
            },
            Command::Note(body) => return self.preview::<C>(id, edition, body, spoken_at.as_ref()),
            Command::Bookmark => return self.bookmark::<C>(id, edition, spoken_at.as_ref()),
            Command::Undo(kind) => return Ok(self.undo::<C>(id, *kind)),
        };
        let to = match target {
            Target::Unknown => return Ok(unclear(Unclear::Chapter)),
            Target::Edge(at) => return Ok(outcome(id, name, "edge", json!({"reason": edge(at)}))),
            Target::Found(to) => to,
        };
        let ahead = command != Command::Return
            && self
                .store
                .read(|db| places::ahead::<C>(db, self.reader, edition, &to))?;
        if ahead {
            let frame = json!({"type": "question", "id": id, "action": name, "place": place(&to)});
            self.question = Some(Question {
                id: id.to_owned(),
                about: Waiting::Jump(Box::new(Jump {
                    command,
                    to,
                    edge: clamped,
                    plays,
                })),
                aloud: true,
            });
            return Ok(frame);
        }
        Ok(send(self, command, Some(to), clamped, plays))
    }

    fn stepped(&self, edition: &str, from: &Place, passages: u32, forward: bool) -> Result<(Target, Option<Edge>)> {
        self.store.read(|db| places::step(db, edition, from, passages, forward))
    }

    fn send(
        &mut self,
        id: &str,
        mut frame: Value,
        command: Command,
        (to, edge): (Option<Place>, Option<Edge>),
        plays: bool,
    ) -> Value {
        if let (Some(fields), Some(to)) = (frame.as_object_mut(), &to) {
            fields.insert("place".into(), place(to));
            if plays {
                fields.insert("play".into(), true.into());
            }
        }
        self.sent.push(Sent {
            id: id.to_owned(),
            command,
            from: self.at.clone(),
            to,
            edge,
        });
        frame
    }

    fn preview<C: crate::Config>(
        &mut self,
        id: &str,
        edition: &str,
        body: &str,
        spoken_at: Option<&Place>,
    ) -> Result<Value> {
        let Some(at) = spoken_at else {
            return Ok(unclear(Unclear::Passage));
        };
        let begun = at.href == self.reading.href && at.offset == self.reading.offset;
        let until = self.reading.until.filter(|_| begun);
        let Some(passage) = self.store.read(|db| places::passage(db, edition, at, until))? else {
            return Ok(unclear(Unclear::Passage));
        };
        let chapter = self
            .store
            .read(|db| Ok::<_, Error>(C::Notes::chapter(db, edition, &at.href)?))?;
        let input = notes::Input {
            href: at.href.clone(),
            start: passage.start,
            end: passage.end,
            quote: passage.quote,
            body: body.to_owned(),
            chapter,
            id: Some(id.to_owned()),
        };
        C::Notes::validate(&input)?;
        let place = json!({"href": input.href, "offset": input.start});
        let frame = json!({"type": "question", "id": id, "action": "note", "place": place,
            "quote": input.quote, "words": input.body});
        self.question = Some(Question {
            id: id.to_owned(),
            about: Waiting::Note(Box::new(input)),
            aloud: true,
        });
        Ok(frame)
    }

    pub(super) fn answered<C: crate::Config>(&mut self, yes: bool) -> Vec<Value> {
        let Some(question) = self.question.take() else {
            return Vec::new();
        };
        let (id, name) = (question.id, question.about.action());
        if !yes {
            return vec![outcome(&id, name, "dismissed", Value::Null)];
        }
        let edition = match self.ready::<C>() {
            Ok(edition) => edition,
            Err(error) => return vec![failed(&id, name, code(&error))],
        };
        vec![match question.about {
            Waiting::Jump(jump) => {
                let frame = json!({"type": "action", "action": name, "id": id});
                self.send(&id, frame, jump.command, (Some(jump.to), jump.edge), jump.plays)
            }
            Waiting::Note(input) => self
                .note::<C>(&id, &edition, &input)
                .unwrap_or_else(|error| failed(&id, name, code(&error))),
        }]
    }

    fn note<C: crate::Config>(&mut self, id: &str, edition: &str, input: &notes::Input) -> Result<Value> {
        let now = wordperch_store::now();
        self.store.write(|tx| {
            let note = C::Notes::insert(tx, self.reader, self.book, edition, input, now)?;
            receipts::record(tx, &self.saving(id, Kept::Note, &note.id, true), now)
        })?;
        self.saved::<C>(id, Kept::Note, true)
    }

    fn bookmark<C: crate::Config>(&mut self, id: &str, edition: &str, spoken_at: Option<&Place>) -> Result<Value> {
        let Some(at) = spoken_at else {
            return Ok(unclear(Unclear::Passage));
        };
        let Some(excerpt) = self.store.read(|db| places::excerpt(db, edition, at))? else {
            return Ok(unclear(Unclear::Passage));
        };
        let input = bookmarks::Input {
            href: at.href.clone(),
            offset: at.offset,
            excerpt,
        };
        C::Bookmarks::validate(&input)?;
        let now = wordperch_store::now();
        let made = self.store.write(|tx| {
            let held = C::Bookmarks::for_book(tx, self.reader, self.book)?;
            let made = !held
                .iter()
                .any(|mark| mark.href == input.href && mark.offset == input.offset);
            let chapter = C::Notes::chapter(tx, edition, &input.href)?;
            let to = ReaderEdition {
                principal: self.reader,
                book: self.book,
                edition,
            };
            let mark = C::Bookmarks::insert(tx, to, &input, chapter, now)?;
            receipts::record(tx, &self.saving(id, Kept::Bookmark, &mark.id, made), now)?;
            Ok::<_, Error>(made)
        })?;
        self.saved::<C>(id, Kept::Bookmark, made)
    }

    fn saving<'s>(&'s self, id: &'s str, kind: Kept, target: &'s str, made: bool) -> Saving<'s> {
        Saving {
            id,
            reader: self.reader,
            book: self.book,
            kind,
            target,
            made,
        }
    }

    fn saved<C: crate::Config>(&mut self, id: &str, kind: Kept, made: bool) -> Result<Value> {
        let there = self.store.read(|db| {
            let receipt = receipts::find(db, self.reader, id, wordperch_store::now())?;
            Ok::<_, Error>(match kind {
                Kept::Note => C::Notes::one(db, self.reader, &receipt.target)?.is_some(),
                Kept::Bookmark => C::Bookmarks::for_book(db, self.reader, self.book)?
                    .iter()
                    .any(|mark| mark.id == receipt.target),
            })
        })?;
        if !there {
            return Err(Error::Failure("voice_action_failed"));
        }
        if made {
            self.last = Some(Last::Saved {
                id: id.to_owned(),
                kind,
            });
        }
        let state = if made { "saved" } else { "already" };
        Ok(outcome(id, kind.name(), state, json!({"undo": made})))
    }

    fn undo<C: crate::Config>(&mut self, id: &str, wanted: Option<Kept>) -> Value {
        let (saved, kind) = match &self.last {
            Some(Last::Saved { id, kind }) if wanted.is_none_or(|wanted| wanted == *kind) => (id.clone(), *kind),
            _ => return failed(id, "undo", "voice_nothing_to_undo"),
        };
        let now = wordperch_store::now();
        let undone = self.store.write(|tx| receipts::undo::<C>(tx, self.reader, &saved, now));
        match undone {
            Ok(_) => {
                self.last = None;
                outcome(&saved, kind.name(), "undone", Value::Null)
            }
            Err(error) => failed(&saved, "undo", code(&error)),
        }
    }

    pub(super) fn told<C: crate::Config>(&mut self, message: &Map<String, Value>) -> Vec<Value> {
        if !self.reading.tracked {
            return Vec::new();
        }
        let id = string(message, "id");
        match string(message, "type").as_deref() {
            Some("place") => {
                if let Some(place) = self.placed(message) {
                    self.moved(place);
                }
                Vec::new()
            }
            Some("confirm") if self.question.as_ref().map(|question| &question.id) == id.as_ref() => {
                self.answered::<C>(message.get("yes") == Some(&Value::Bool(true)))
            }
            Some("performed") => self.performed(id.as_ref(), message).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    fn moved(&mut self, to: Place) {
        let left = std::mem::replace(&mut self.at, to);
        if self.before.as_ref() == Some(&self.at) {
            self.before = Some(left);
        }
    }

    fn placed(&self, message: &Map<String, Value>) -> Option<Place> {
        let place = Place {
            href: string(message, "href")?,
            offset: whole(message, "offset")?,
        };
        let edition = self.edition.as_deref()?;
        let there = place_valid(&place.href, place.offset)
            && self
                .store
                .read(|db: &Connection| places::exists(db, edition, &place))
                .unwrap_or(false);
        there.then_some(place)
    }

    fn performed(&mut self, id: Option<&String>, message: &Map<String, Value>) -> Option<Value> {
        let index = self.sent.iter().position(|sent| Some(&sent.id) == id)?;
        let sent = self.sent.remove(index);
        let name = sent.command.name();
        let flag = |field: &str| message.get(field) == Some(&Value::Bool(true));
        let playing = flag("playing");
        let place_now = self.placed(message);
        let arrived = match (&sent.command, &sent.to, &place_now) {
            (Command::Pause, ..) => !playing,
            (Command::Continue, ..) => playing,
            (_, Some(to), Some(now)) => to.href == now.href,
            _ => false,
        };
        if let Some(now) = place_now {
            self.at = now;
        }
        if !flag("done") || !arrived {
            return Some(failed(&sent.id, name, "voice_reader_did_not"));
        }
        if sent.command.moves() {
            self.before = Some(sent.from);
            self.last = Some(Last::Moved);
        }
        let more = json!({"place": place(&self.at), "playing": playing, "reason": sent.edge.map(edge),
            "undo": sent.command.moves()});
        Some(outcome(&sent.id, name, "done", more))
    }
}

impl Waiting {
    const fn action(&self) -> &'static str {
        match self {
            Self::Note(_) => "note",
            Self::Jump(jump) => jump.command.name(),
        }
    }
}
