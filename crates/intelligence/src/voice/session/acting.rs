use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension as _};
use serde_json::{Map, Value, json};
use wordperch_intelligence_api::voice::session::Reading;
use wordperch_intelligence_api::voice::{Place, place_valid, string, whole};
use wordperch_library_api::notes::{self, Notes as _};
use wordperch_store::{Error, Result, Store};
use wordperch_voice_api::ActionGate;

use super::calls::Act;
use super::frames::{code, edge, failed, outcome, place, unclear, with};
use super::order::{Mark, Order};
use crate::voice::commands::{self, Asked, Command, Kept, Unclear};
use crate::voice::places::{self, Edge, Target};

const REMEMBERED: usize = 16;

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
    Act(Box<Wish>),
}

#[derive(Debug, Clone)]
pub(super) struct Wish {
    pub(super) command: Command,
    pub(super) plays: bool,
    pub(super) sure: bool,
    pub(super) at: Option<Place>,
    pub(super) withdrew: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Request {
    pub(super) id: String,
    pub(super) nth: u64,
}

#[derive(Debug)]
pub(super) struct Question {
    pub(super) id: String,
    about: Waiting,
    aloud: bool,
}

#[derive(Debug)]
pub(super) enum Did {
    Moved,
    Saved { id: String, kind: Kept },
}

#[derive(Debug)]
pub(super) struct Last {
    did: Did,
    request: Option<Request>,
    after: u64,
}

pub(super) struct Acting<'a> {
    pub(super) gate: ActionGate,
    pub(super) store: &'a Store,
    pub(super) tasks: &'a crate::tasks::store::Tasks,
    pub(super) reader: &'a str,
    pub(super) book: &'a str,
    talk: String,
    pub(super) reading: &'a Reading,
    pub(super) able: &'a [String],
    pub(super) edition: Option<String>,
    pub(super) at: Place,
    pub(super) order: Arc<Order>,
    pub(super) said: String,
    pub(super) said_mark: Mark,
    turn: Option<(u32, Option<String>)>,
    pub(super) acts: Vec<Act>,
    before: Option<Place>,
    sent: Vec<Sent>,
    pub(super) steered: u64,
    pub(super) question: Option<Question>,
    pub(super) last: Option<Last>,
}

impl<'a> Acting<'a> {
    pub(super) fn new<C: crate::Config>(
        talk: &'a super::Talk,
        id: String,
        offered: Vec<String>,
        order: Arc<Order>,
    ) -> Self {
        let store = talk.tasks.store().as_ref();
        let book = talk.book.as_deref().unwrap_or_default();
        let edition = store.read(|db| Ok::<_, Error>(C::Notes::edition_for(db, &talk.reader, book)?));
        let at = Place {
            href: talk.reading.href.clone(),
            offset: talk.reading.offset,
        };
        order.stands(Some(at.clone()));
        Self {
            gate: ActionGate::new(offered),
            store,
            tasks: talk.tasks.as_ref(),
            reader: &talk.reader,
            book,
            talk: id,
            reading: &talk.reading,
            able: &talk.actions,
            edition: edition.ok().flatten(),
            at,
            order,
            said: String::new(),
            said_mark: Mark::default(),
            turn: None,
            acts: Vec::new(),
            before: None,
            sent: Vec::new(),
            steered: 0,
            question: None,
            last: None,
        }
    }

    pub(super) fn heard<C: crate::Config>(&mut self, turn: u32, text: &str, last: bool) -> Vec<Value> {
        if self.turn.as_ref().is_none_or(|(begun, _)| *begun < turn) {
            self.turn = Some((turn, self.question.as_ref().map(|question| question.id.clone())));
        }
        if last && text.trim().is_empty() {
            self.gate.unheard(turn);
            return Vec::new();
        }
        if !self.gate.heard(turn, last) {
            return Vec::new();
        }
        self.said_now(text);
        let faced = self.turn.as_ref().and_then(|(_, question)| question.as_ref());
        let aloud = self
            .question
            .as_mut()
            .filter(|question| Some(&question.id) == faced)
            .is_some_and(|question| std::mem::take(&mut question.aloud));
        let Some(yes) = aloud.then(|| commands::agreed(text)).flatten() else {
            return Vec::new();
        };
        self.gate.take();
        self.answers_for_now();
        self.answered::<C>(yes)
    }

    pub(super) fn wrote(&mut self, text: &str) {
        self.gate.wrote();
        self.said_now(text);
    }

    fn said_now(&mut self, text: &str) {
        text.clone_into(&mut self.said);
        self.said_mark = self.order.said();
    }

    pub(super) fn spoken_request(&self) -> Request {
        let nth = self.said_mark.nth;
        Request {
            id: format!("said-{nth}"),
            nth,
        }
    }

    pub(super) fn request_of(&self, act: &str) -> Option<Request> {
        let asked = self.acts.iter().find(|asked| asked.id == act);
        asked.map(|asked| asked.request.clone())
    }

    fn moving(&self) -> bool {
        self.sent.iter().any(|sent| sent.command.moves())
    }

    fn stands(&self) {
        self.order.stands((!self.moving()).then(|| self.at.clone()));
    }

    pub(super) fn did(&mut self, act: &str, did: Did) {
        self.last = Some(Last {
            did,
            request: self.request_of(act),
            after: self.order.requests(),
        });
    }

    pub(super) fn undoes(&self, act: &str) -> Option<&Did> {
        let (last, request) = (self.last.as_ref()?, self.request_of(act)?);
        let own = last.request.as_ref().is_some_and(|did| did.id == request.id);
        (own || last.after < request.nth).then_some(&last.did)
    }

    fn answers_for_now(&mut self) {
        let request = self.spoken_request();
        let id = self.question.as_ref().map(|question| question.id.clone());
        if let Some(act) = self.acts.iter_mut().find(|act| Some(&act.id) == id.as_ref()) {
            act.request.id = request.id;
        }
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
        let name = command.name();
        let mut wish = Wish {
            command,
            plays,
            sure: true,
            at: self.said_mark.at.clone(),
            withdrew: false,
        };
        let mut frames = self.withdraw(&mut wish);
        frames.extend(self.start::<C>(wish, name, self.spoken_request(), Some(turn)));
        self.settled::<C>(&frames);
        frames
    }

    pub(super) fn start<C: crate::Config>(
        &mut self,
        wish: Wish,
        name: &'static str,
        request: Request,
        turn: Option<u32>,
    ) -> Option<Value> {
        let id = wordperch_store::uuid().ok()?;
        let (did, moves) = (wish.command.name(), wish.command.moves());
        if self.acts.len() >= REMEMBERED {
            self.acts.remove(0);
        }
        self.acts.push(Act {
            request,
            name,
            id: id.clone(),
            moves,
            frame: Value::Null,
            waiting: Vec::new(),
        });
        let frame = match self.ready::<C>() {
            Ok(edition) => self
                .begin::<C>(&id, &edition, wish, turn)
                .unwrap_or_else(|error| failed(&id, did, code(&error))),
            Err(error) => failed(&id, did, code(&error)),
        };
        if let Some(act) = self.acts.last_mut() {
            act.frame = frame.clone();
        }
        Some(frame)
    }

    fn offers(&self, command: &Command) -> bool {
        self.gate.offered().iter().any(|offered| offered == command.name())
    }

    fn unsure(&self, why: Unclear) -> Vec<Value> {
        self.reading.tracked.then(|| unclear(why)).into_iter().collect()
    }

    pub(super) fn withdraw(&mut self, wish: &mut Wish) -> Vec<Value> {
        let Some(question) = self.question.take() else {
            return Vec::new();
        };
        let about = question.about.action();
        wish.withdrew =
            matches!(wish.command, Command::Undo(wanted) if wanted.is_none_or(|wanted| wanted.name() == about));
        vec![outcome(&question.id, about, "dismissed", Value::Null)]
    }

    fn ready<C: crate::Config>(&self) -> Result<String> {
        if let Some(lost) = (self.reading.lost)() {
            return Err(Error::Failure(lost.code()));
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
            if crate::gate::privacy(db, self.reader, Some(self.book))?.1 {
                return Err(Error::Failure("book_private"));
            }
            let edition = C::Notes::edition_for(db, self.reader, self.book)?;
            edition
                .filter(|edition| self.edition.as_ref() == Some(edition))
                .ok_or(Error::Failure("voice_book_changed"))
        })
    }

    fn begin<C: crate::Config>(&mut self, id: &str, edition: &str, wish: Wish, turn: Option<u32>) -> Result<Value> {
        if wish.withdrew {
            return Ok(outcome(id, wish.command.name(), "dismissed", Value::Null));
        }
        if wish.command == Command::Undo(None) && (self.moving() || self.question.is_some()) {
            return Ok(unclear(Unclear::Action));
        }
        let command = match (wish.command, self.undoes(id), &self.before) {
            (Command::Undo(None), Some(Did::Moved), Some(_)) => Command::Return,
            (command, ..) => command,
        };
        let name = command.name();
        if !wish.sure && !command.moves() && !matches!(command, Command::Note(_)) {
            let about = if command == Command::Bookmark {
                wish.at.as_ref()
            } else {
                Some(&self.at)
            };
            let Some(about) = about else {
                return Ok(unclear(Unclear::Passage));
            };
            let frame = json!({"type": "question", "id": id, "action": name, "place": place(about)});
            let about = Waiting::Act(Box::new(Wish {
                command,
                sure: true,
                ..wish
            }));
            return self.ask(id, about, frame);
        }
        let from = self.at.clone();
        let (target, clamped) = match &command {
            Command::Pause | Command::Continue => return Ok(self.send(id, turn, command, None)),
            Command::Back { bare: true, .. } if self.before.is_some() => return Ok(unclear(Unclear::Back)),
            Command::Back { passages, .. } => self.stepped(edition, &from, *passages, false)?,
            Command::Forward { passages } => self.stepped(edition, &from, *passages, true)?,
            Command::Chapter(chapter) => {
                let chapter = *chapter;
                let found = self
                    .store
                    .read(|db| places::chapter::<C>(db, edition, &from, chapter))?;
                (found, None)
            }
            Command::Return => match self.before.clone() {
                Some(before) => (Target::Found(before), None),
                None => return Ok(failed(id, name, "voice_nowhere_to_return")),
            },
            Command::Note(body) => return self.preview::<C>(id, edition, body, wish.at.as_ref()),
            Command::Bookmark => return self.bookmark::<C>(id, edition, wish.at.as_ref()),
            Command::Undo(kind) => return Ok(self.undo::<C>(id, *kind)),
        };
        let to = match target {
            Target::Unknown => return Ok(unclear(Unclear::Chapter)),
            Target::OnlyNamed => return Ok(unclear(Unclear::OnlyNamed)),
            Target::Edge(at) => return Ok(outcome(id, name, "edge", json!({"reason": edge(at)}))),
            Target::Found(to) => to,
        };
        let ahead = command != Command::Return
            && self
                .store
                .read(|db| places::ahead::<C>(db, self.reader, edition, &to))?;
        if ahead || !wish.sure {
            let mut frame = json!({"type": "question", "id": id, "action": name, "place": place(&to)});
            if ahead {
                frame = with(frame, "ahead", true);
            }
            let about = Waiting::Jump(Box::new(Jump {
                command,
                to,
                edge: clamped,
                plays: wish.plays,
            }));
            return self.ask(id, about, frame);
        }
        Ok(self.send(id, turn, command, Some((to, clamped, wish.plays))))
    }

    fn ask(&mut self, id: &str, about: Waiting, frame: Value) -> Result<Value> {
        if self.question.is_some() {
            return Err(Error::Failure("voice_question_open"));
        }
        self.question = Some(Question {
            id: id.to_owned(),
            about,
            aloud: true,
        });
        Ok(frame)
    }

    fn stepped(&self, edition: &str, from: &Place, passages: u32, forward: bool) -> Result<(Target, Option<Edge>)> {
        self.store.read(|db| places::step(db, edition, from, passages, forward))
    }

    fn send(
        &mut self,
        id: &str,
        turn: Option<u32>,
        command: Command,
        going: Option<(Place, Option<Edge>, bool)>,
    ) -> Value {
        let mut frame = json!({"type": "action", "action": command.name(), "id": id});
        if let Some(turn) = turn {
            frame = with(frame, "turn", turn);
        }
        if let Some((to, _, plays)) = &going {
            frame = with(frame, "place", place(to));
            if *plays {
                frame = with(frame, "play", true);
            }
        }
        let by = self.request_of(id).map_or(0, |request| request.nth);
        self.steered = self.steered.max(by);
        let (to, edge) = going.map_or((None, None), |(to, edge, _)| (Some(to), edge));
        self.sent.push(Sent {
            id: id.to_owned(),
            command,
            from: self.at.clone(),
            to,
            edge,
        });
        self.stands();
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
            author: None,
        };
        C::Notes::validate(&input)?;
        let place = json!({"href": input.href, "offset": input.start});
        let frame = json!({"type": "question", "id": id, "action": "note", "place": place,
            "quote": input.quote, "words": input.body});
        self.ask(id, Waiting::Note(Box::new(input)), frame)
    }

    fn answered<C: crate::Config>(&mut self, yes: bool) -> Vec<Value> {
        let Some(question) = self.question.take() else {
            return Vec::new();
        };
        let frame = self.decided::<C>(question, yes);
        self.settled::<C>(std::slice::from_ref(&frame));
        vec![frame]
    }

    fn decided<C: crate::Config>(&mut self, question: Question, yes: bool) -> Value {
        let (id, name) = (question.id, question.about.action());
        if !yes {
            return outcome(&id, name, "dismissed", Value::Null);
        }
        let edition = match self.ready::<C>() {
            Ok(edition) => edition,
            Err(error) => return failed(&id, name, code(&error)),
        };
        let done = match question.about {
            Waiting::Jump(jump) => {
                let Jump {
                    command,
                    to,
                    edge,
                    plays,
                } = *jump;
                Ok(self.send(&id, None, command, Some((to, edge, plays))))
            }
            Waiting::Note(input) => self.note::<C>(&id, &edition, &input),
            Waiting::Act(wish) => self.begin::<C>(&id, &edition, *wish, None),
        };
        done.unwrap_or_else(|error| failed(&id, name, code(&error)))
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
            Some("performed") => {
                let told: Vec<Value> = self.performed(id.as_ref(), message).into_iter().collect();
                self.settled::<C>(&told);
                told
            }
            _ => Vec::new(),
        }
    }

    fn moved(&mut self, to: Place) {
        let left = std::mem::replace(&mut self.at, to);
        if self.before.as_ref() == Some(&self.at) {
            self.before = Some(left);
        }
        self.stands();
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
        self.stands();
        if !flag("done") || !arrived {
            return Some(failed(&sent.id, name, "voice_reader_did_not"));
        }
        if sent.command.moves() {
            self.before = Some(sent.from);
            self.did(&sent.id, Did::Moved);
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
            Self::Act(wish) => wish.command.name(),
        }
    }
}
