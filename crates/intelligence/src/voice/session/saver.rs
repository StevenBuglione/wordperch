use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wordperch_core::utf16;
use wordperch_harness_api::WorkState;
use wordperch_intelligence_api::spaces::Mark;
use wordperch_intelligence_api::threads::Spoken;
use wordperch_store::Error;
use wordperch_voice_api::Asked;

use super::super::board::Board;
use super::opening::provider;
use super::{Saves, Talk};
use crate::spaces;
use crate::tasks::model::{Message, Part, Role, Scope};
pub(super) use said::whole_words;
use said::{LONGEST_SILENCE, Said, Sound};
use work::Work;

mod said;
mod work;

mod told;

const BYTES_IN_A_MILLISECOND: usize = 48;

#[derive(Debug)]
struct Turn {
    number: u32,
    words: Option<String>,
    due: Instant,
}

#[derive(Debug)]
enum Line {
    Reader(Turn),
    Voice(Box<Said>),
    Work(Vec<Part>),
}

pub(super) struct Saver<'a> {
    talk: &'a Talk,
    saves: Option<&'a Saves>,
    thread: Option<String>,
    task: String,
    lines: VecDeque<Line>,
    over: u32,
    sounding: Option<Instant>,
    told: bool,
    asked: Option<String>,
    board: Arc<Board>,
    work: Work,
    late: Vec<Value>,
    kept: Vec<Value>,
}

impl<'a> Saver<'a> {
    pub(super) fn new(talk: &'a Talk, from: String, board: Arc<Board>) -> Self {
        Self {
            talk,
            saves: talk.saves.as_ref().filter(|_| talk.live),
            thread: talk.thread.clone(),
            task: from,
            lines: VecDeque::new(),
            over: 0,
            sounding: None,
            told: false,
            asked: None,
            board,
            work: Work::default(),
            late: Vec::new(),
            kept: Vec::new(),
        }
    }

    pub(super) const fn saves(&self) -> bool {
        self.saves.is_some()
    }

    pub(super) fn begins(&mut self, turn: u32, now: Instant) {
        if self.saves.is_none() {
            return;
        }
        self.board.saved(None);
        self.turns(Turn {
            number: turn,
            words: None,
            due: now + LONGEST_SILENCE,
        });
    }

    pub(super) fn hears(&mut self, turn: u32, text: &str, last: bool, now: Instant) {
        if self.saves.is_none() {
            return;
        }
        let due = now + LONGEST_SILENCE;
        let open = self.lines.iter_mut().find_map(|line| match line {
            Line::Reader(one) if one.number == turn && one.words.is_none() => Some(one),
            Line::Reader(_) | Line::Voice(_) | Line::Work(_) => None,
        });
        let words = last.then(|| text.to_owned());
        match open {
            Some(open) => {
                open.due = due;
                open.words = words;
            }
            None if last => {
                self.board.saved(None);
                self.turns(Turn {
                    number: turn,
                    words,
                    due,
                });
            }
            None => {}
        }
    }

    pub(super) fn wrote(&mut self, words: &str, now: Instant) {
        if self.saves.is_none() {
            return;
        }
        self.board.saved(None);
        self.turns(Turn {
            number: 0,
            words: Some(words.to_owned()),
            due: now,
        });
    }

    fn said(&mut self, answer: u32) -> Option<&mut Said> {
        self.lines.iter_mut().rev().find_map(|line| match line {
            Line::Voice(said) if said.answer == answer => Some(said.as_mut()),
            Line::Voice(_) | Line::Reader(_) | Line::Work(_) => None,
        })
    }

    fn saying(&mut self, answer: u32, aloud: bool) -> Option<&mut Said> {
        if answer <= self.over || self.saves.is_none() {
            return None;
        }
        if self.said(answer).is_none() {
            let mut said = Said::new(answer, aloud);
            said.pictures = std::mem::take(&mut self.late);
            self.lines.push_back(Line::Voice(Box::new(said)));
            self.work.joins(answer);
        }
        self.said(answer)
    }

    pub(super) fn answered(&mut self, answer: u32, text: &str, last: bool, aloud: bool) {
        let Some(said) = self.saying(answer, aloud) else {
            return;
        };
        said.aloud = aloud;
        let begins = !text.is_empty();
        if !last || said.text.is_empty() {
            said.text.push_str(text);
        }
        if last {
            said.last = Some(Instant::now());
        }
        if begins {
            self.work.answered(answer, self.talk.tasks.now());
        }
    }

    pub(super) fn works(&mut self, state: WorkState) {
        if self.saves.is_none() {
            return;
        }
        if state != WorkState::Finished {
            self.work.ends();
            self.worked();
        }
        if state == WorkState::Started {
            self.work.begins();
        } else {
            self.work.ends();
        }
    }

    fn worked(&mut self) {
        let (answer, parts) = self.work.take(self.talk.tasks.now());
        if parts.is_empty() {
            return;
        }
        match answer.and_then(|answer| self.said(answer)) {
            Some(said) => said.work.extend(parts),
            None => self.lines.push_back(Line::Work(parts)),
        }
    }

    fn left_over(&mut self) {
        if self.late.is_empty() {
            return;
        }
        let mut said = Said::new(self.over, false);
        said.pictures = std::mem::take(&mut self.late);
        said.last = Some(Instant::now());
        said.heard = Some(0);
        if let Some(Line::Work(parts)) = self.lines.pop_back_if(|line| matches!(line, Line::Work(_))) {
            said.work = parts;
        }
        self.lines.push_back(Line::Voice(Box::new(said)));
    }

    fn turns(&mut self, turn: Turn) {
        if self.work.unanswered() {
            self.worked();
        }
        self.left_over();
        self.lines.push_back(Line::Reader(turn));
    }

    pub(super) fn sounded(&mut self, answer: u32, bytes: usize, now: Instant) {
        let lasts = Duration::from_millis(u64::try_from(bytes / BYTES_IN_A_MILLISECOND).unwrap_or(0));
        let starts = self.sounding.map_or(now, |ends| ends.max(now));
        let ends = starts + lasts;
        if let Some(said) = self.saying(answer, true) {
            let began = said.sound.map_or(starts, |sound| sound.began);
            said.sound = Some(Sound { began, ends });
            self.sounding = Some(ends);
        }
    }

    pub(super) fn showed(&mut self, frame: &Value) {
        self.work.shared(frame, self.talk.tasks.now());
        if frame["type"] != "show" || frame.get("messages").is_none() {
            return;
        }
        let answer = frame["answer"].as_u64().and_then(|n| u32::try_from(n).ok());
        let Some(answer) = answer.filter(|_| self.saves.is_some()) else {
            return;
        };
        if let Some(said) = self.saying(answer, true) {
            said.pictures.push(frame.clone());
        } else {
            let mut late = frame.clone();
            if let Some(fields) = late.as_object_mut() {
                fields.extend(["at", "sound"].map(|cue| (cue.to_owned(), 0.into())));
            }
            self.late.push(late);
        }
    }

    pub(super) fn cut(&mut self, newest: u32, now: Instant) {
        self.sounding = None;
        for line in &mut self.lines {
            if let Line::Voice(said) = line
                && said.answer <= newest
                && said.cut.is_none()
            {
                said.cut = Some((now, said.likely(now)));
            }
        }
    }

    pub(super) fn played(&mut self, answer: u32, at: usize) {
        if let Some(said) = self.said(answer) {
            said.heard = Some(at);
        }
    }

    pub(super) fn wakes(&self, now: Instant) -> Option<Duration> {
        let due = match self.lines.front()? {
            Line::Reader(turn) => Some(turn.due),
            Line::Voice(said) => said.due(),
            Line::Work(_) => Some(now),
        };
        due.map(|due| due.saturating_duration_since(now))
    }

    pub(super) fn settle<C: crate::Config>(&mut self, now: Instant) -> Option<Value> {
        while let Some(line) = self.lines.front() {
            let ready = match line {
                Line::Reader(turn) => turn.words.is_some() || turn.due <= now,
                Line::Voice(said) => said.due().is_some_and(|due| due <= now),
                Line::Work(_) => true,
            };
            if !ready {
                break;
            }
            self.save_first::<C>();
        }
        self.tells()
    }

    pub(super) fn finish<C: crate::Config>(&mut self, now: Instant) -> Option<Value> {
        self.cut(u32::MAX, now);
        self.worked();
        self.left_over();
        while !self.lines.is_empty() {
            self.save_first::<C>();
        }
        self.tells()
    }

    fn tells(&mut self) -> Option<Value> {
        let thread = self.thread.as_ref().filter(|_| self.told && self.saves.is_some())?;
        self.told = false;
        Some(json!({"type": "saved", "thread": thread}))
    }

    fn save_first<C: crate::Config>(&mut self) {
        if matches!(self.lines.front(), Some(Line::Voice(said)) if self.work.is_for(said.answer)) {
            self.worked();
        }
        let Some(line) = self.lines.pop_front() else { return };
        let (role, parts) = match line {
            Line::Reader(turn) => {
                let words = turn.words.unwrap_or_default();
                let words = utf16::trim(&words);
                let text = utf16::take(words, super::MAX_TEXT).into_owned();
                if !text.is_empty() {
                    self.kept.clear();
                }
                (
                    Role::Reader,
                    (!text.is_empty()).then_some(Part::Text { text }).into_iter().collect(),
                )
            }
            Line::Voice(said) => {
                self.over = self.over.max(said.answer);
                (Role::Assistant, said.parts(&mut self.kept))
            }
            Line::Work(parts) => (Role::Assistant, parts),
        };
        if !parts.is_empty() {
            self.save::<C>(role, parts);
        }
    }

    fn books(&self) -> Vec<String> {
        let Some(book) = self.talk.book.clone() else {
            return Vec::new();
        };
        let Some(thread) = &self.thread else {
            return vec![book];
        };
        let books = |db: &rusqlite::Connection| spaces::books_of_chat(db, &self.talk.reader, thread);
        self.talk.tasks.store().read(books).unwrap_or_else(|_| vec![book])
    }

    fn depends<C: crate::Config>(&self) -> Vec<Mark> {
        let books = self.books();
        let furthest = |db: &rusqlite::Connection| spaces::furthest::<C>(db, &self.talk.reader, &books);
        self.talk.tasks.store().read(furthest).unwrap_or_default()
    }

    fn place<C: crate::Config>(&self) {
        let books = self.books();
        if spaces::place_new::<C>(self.talk.tasks.store(), &self.talk.reader, &books).is_err() {
            tracing::warn!("words from a live talk have no place in the book yet");
        }
    }

    fn answering(&self, thread: String, message: String) {
        if !self.lines.iter().any(|line| matches!(line, Line::Reader(_))) {
            self.board.saved(Some(Asked { thread, message }));
        }
    }

    fn save<C: crate::Config>(&mut self, role: Role, parts: Vec<Part>) {
        let (Some(saves), Ok(id)) = (self.saves, wordperch_store::uuid()) else {
            return;
        };
        let voice = role == Role::Assistant;
        let up_to_chapter = self.talk.read.as_ref().and_then(|read| read.up_to);
        let message = Message {
            id,
            thread: String::new(),
            role,
            parts,
            context: Vec::new(),
            task: voice.then(|| self.task.clone()),
            provider: voice.then(|| provider(self.talk.agent.about())),
            sent: None,
            elapsed_ms: None,
            scope: (voice && self.talk.book.is_some()).then_some(Scope { up_to_chapter }),
            created_at: self.talk.tasks.now(),
        };
        let said = Spoken {
            thread: self.thread.clone(),
            book: self.talk.book.clone(),
            book_title: self.talk.book.as_ref().map(|_| self.talk.title.clone()),
            choice: saves.choice.clone(),
            message,
            answers: self.asked.clone().filter(|_| voice),
            depends: if voice { self.depends::<C>() } else { Vec::new() },
        };
        let (first, id) = (self.thread.is_none(), said.message.id.clone());
        let words = told::words(&said.message.parts, self.talk.agent.abilities().thinking.has_words());
        match saves.threads.keep(&self.talk.reader, said, saves.accounts.as_ref()) {
            Ok(kept) => {
                self.told |= first;
                self.thread = Some(kept.id.clone());
                told::tell(&self.talk.reader, &self.task, &kept.id, role, &words);
                self.place::<C>();
                if !voice {
                    self.asked = Some(id.clone());
                    self.answering(kept.id, id);
                }
            }
            Err(Error::Failure("ai_thread_not_found")) => self.saves = None,
            Err(_) => tracing::warn!("words from a live talk could not be saved"),
        }
    }
}
