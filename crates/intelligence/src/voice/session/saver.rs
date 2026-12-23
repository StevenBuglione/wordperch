use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::conversation::PICTURE;
use wordperch_intelligence_api::spaces::Mark;
use wordperch_intelligence_api::threads::Spoken;
use wordperch_store::Error;
use wordperch_voice_api::Asked;

use super::super::board::Board;
use super::opening::provider;
use super::{Saves, Talk};
use crate::spaces;
use crate::tasks::model::{Message, Part, Role, Scope};

mod told;

const BYTES_IN_A_MILLISECOND: usize = 48;
const PATIENCE: Duration = Duration::from_secs(3);
const LONGEST_SILENCE: Duration = Duration::from_secs(10);
const MOST_PICTURES: usize = 6;
const ENDS: [char; 4] = ['.', '?', '!', '…'];

#[derive(Debug, Clone, Copy)]
struct Sound {
    began: Instant,
    ends: Instant,
}

#[derive(Debug)]
struct Said {
    answer: u32,
    text: String,
    last: Option<Instant>,
    aloud: bool,
    sound: Option<Sound>,
    cut: Option<(Instant, usize)>,
    heard: Option<usize>,
    pictures: Vec<Value>,
}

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
}

const fn wordy(c: char) -> bool {
    !c.is_whitespace()
}

fn whole_words(text: &str, at: usize) -> &str {
    let taken = utf16::take(text, at).len();
    let (before, after) = text.split_at_checked(taken).unwrap_or((text, ""));
    if after.starts_with(wordy) && before.ends_with(wordy) {
        let start = before.rfind(char::is_whitespace).unwrap_or(0);
        return before.get(..start).unwrap_or_default();
    }
    before
}

impl Said {
    fn new(answer: u32, aloud: bool) -> Self {
        Self {
            answer,
            text: String::new(),
            last: None,
            aloud,
            sound: None,
            cut: None,
            heard: None,
            pictures: Vec::new(),
        }
    }

    fn length(&self) -> usize {
        utf16::utf16_len(&self.text)
    }

    fn likely(&self, now: Instant) -> usize {
        let whole = self.length();
        if !self.aloud {
            return whole;
        }
        let Some(sound) = self.sound else { return 0 };
        let all = sound.ends.saturating_duration_since(sound.began).as_millis();
        let heard = now.saturating_duration_since(sound.began).as_millis();
        if heard >= all {
            return whole;
        }
        let part = u128::try_from(whole).unwrap_or(0).saturating_mul(heard);
        usize::try_from(part.checked_div(all).unwrap_or(0)).unwrap_or(whole)
    }

    fn due(&self) -> Option<Instant> {
        if self.heard.is_some() {
            return self.last.or(self.cut.map(|(at, _)| at));
        }
        if let Some((at, _)) = self.cut {
            return Some(at + PATIENCE);
        }
        if self.text.is_empty() {
            return self.last.map(|last| last + LONGEST_SILENCE);
        }
        let ends = self.sound.map(|sound| sound.ends);
        self.last
            .map(|last| ends.map_or(last, |ends| ends.max(last)) + PATIENCE)
    }

    fn reached(&self) -> usize {
        let guess = self.cut.map_or_else(|| self.length(), |(_, guess)| guess);
        self.heard.unwrap_or(guess).min(self.length())
    }

    fn parts(self) -> Vec<Part> {
        let reached = self.reached();
        let words = whole_words(&self.text, reached);
        let stopped = words.len() < self.text.len();
        let words = utf16::trim(words);
        if words.is_empty() {
            return Vec::new();
        }
        let open = stopped && !words.ends_with(ENDS);
        let text = format!("{words}{}", if open { "…" } else { "" });
        let mut seen: Vec<Value> = Vec::new();
        for picture in self.pictures {
            let at = picture
                .get("at")
                .and_then(Value::as_u64)
                .and_then(|at| usize::try_from(at).ok());
            if at.is_none_or(|at| at > reached) {
                continue;
            }
            seen.retain(|one| one.get("surface") != picture.get("surface"));
            seen.push(picture);
        }
        let mut seen = once_quoted(seen);
        let seen = seen.split_off(seen.len().saturating_sub(MOST_PICTURES));
        let cited: Vec<Part> = seen.iter().filter_map(citation).collect();
        let shown = seen.into_iter().map(|mut data| {
            if let Some(Value::Object(model)) = data.pointer_mut("/messages/0/createSurface/dataModel") {
                model.remove("ask");
            }
            Part::Card {
                kind: PICTURE.to_owned(),
                data,
            }
        });
        std::iter::once(Part::Text { text }).chain(shown).chain(cited).collect()
    }
}

fn quoted_from(picture: &Value) -> Option<(&str, i64, i64)> {
    let place = picture.get("place").filter(|_| picture["source"] == "quoted")?;
    Some((
        place["href"].as_str()?,
        place["start"].as_i64()?,
        place["end"].as_i64()?,
    ))
}

fn once_quoted(pictures: Vec<Value>) -> Vec<Value> {
    let mut kept: Vec<Value> = Vec::new();
    for picture in pictures {
        if let Some((href, start, end)) = quoted_from(&picture) {
            let shared = |one: &Value| {
                quoted_from(one)
                    .filter(|(other, from, to)| *other == href && *from < end && start < *to)
                    .map(|(_, from, to)| to - from)
            };
            if kept.iter().filter_map(shared).any(|length| length > end - start) {
                continue;
            }
            kept.retain(|one| shared(one).is_none());
        }
        kept.push(picture);
    }
    kept
}

fn citation(picture: &Value) -> Option<Part> {
    let place = picture.get("place").filter(|_| picture["source"] == "quoted")?;
    let number = |value: &Value| value.as_i64().and_then(|n| i32::try_from(n).ok());
    let chapter = number(&picture["chapter"])?;
    Some(Part::Citation {
        label: format!("Chapter {chapter}"),
        chapter: Some(chapter),
        quote: picture["quote"].as_str().map(str::to_owned),
        href: place["href"].as_str().map(str::to_owned),
        start: number(&place["start"]),
        end: number(&place["end"]),
        n: None,
        origin: None,
        thread: None,
        message_id: None,
    })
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
        self.lines.push_back(Line::Reader(Turn {
            number: turn,
            words: None,
            due: now + LONGEST_SILENCE,
        }));
    }

    pub(super) fn hears(&mut self, turn: u32, text: &str, last: bool, now: Instant) {
        if self.saves.is_none() {
            return;
        }
        let due = now + LONGEST_SILENCE;
        let open = self.lines.iter_mut().find_map(|line| match line {
            Line::Reader(one) if one.number == turn && one.words.is_none() => Some(one),
            Line::Reader(_) | Line::Voice(_) => None,
        });
        let words = last.then(|| text.to_owned());
        match open {
            Some(open) => {
                open.due = due;
                open.words = words;
            }
            None if last => {
                self.board.saved(None);
                self.lines.push_back(Line::Reader(Turn {
                    number: turn,
                    words,
                    due,
                }));
            }
            None => {}
        }
    }

    pub(super) fn wrote(&mut self, words: &str, now: Instant) {
        if self.saves.is_none() {
            return;
        }
        self.board.saved(None);
        self.lines.push_back(Line::Reader(Turn {
            number: 0,
            words: Some(words.to_owned()),
            due: now,
        }));
    }

    fn said(&mut self, answer: u32) -> Option<&mut Said> {
        self.lines.iter_mut().rev().find_map(|line| match line {
            Line::Voice(said) if said.answer == answer => Some(said.as_mut()),
            Line::Voice(_) | Line::Reader(_) => None,
        })
    }

    fn saying(&mut self, answer: u32, aloud: bool) -> Option<&mut Said> {
        if answer <= self.over || self.saves.is_none() {
            return None;
        }
        if self.said(answer).is_none() {
            self.lines.push_back(Line::Voice(Box::new(Said::new(answer, aloud))));
        }
        self.said(answer)
    }

    pub(super) fn answered(&mut self, answer: u32, text: &str, last: bool, aloud: bool) {
        let Some(said) = self.saying(answer, aloud) else {
            return;
        };
        said.aloud = aloud;
        if !last || said.text.is_empty() {
            said.text.push_str(text);
        }
        if last {
            said.last = Some(Instant::now());
        }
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
        if frame["type"] != "show" || frame.get("messages").is_none() {
            return;
        }
        let answer = frame["answer"].as_u64().and_then(|n| u32::try_from(n).ok());
        if let Some(said) = answer.and_then(|answer| self.saying(answer, true)) {
            said.pictures.push(frame.clone());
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
        };
        due.map(|due| due.saturating_duration_since(now))
    }

    pub(super) fn settle<C: crate::Config>(&mut self, now: Instant) -> Option<Value> {
        while let Some(line) = self.lines.front() {
            let ready = match line {
                Line::Reader(turn) => turn.words.is_some() || turn.due <= now,
                Line::Voice(said) => said.due().is_some_and(|due| due <= now),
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
        let Some(line) = self.lines.pop_front() else { return };
        let (role, parts) = match line {
            Line::Reader(turn) => {
                let words = turn.words.unwrap_or_default();
                let words = utf16::trim(&words);
                let text = utf16::take(words, super::MAX_TEXT).into_owned();
                (
                    Role::Reader,
                    (!text.is_empty()).then_some(Part::Text { text }).into_iter().collect(),
                )
            }
            Line::Voice(said) => {
                self.over = self.over.max(said.answer);
                (Role::Assistant, said.parts())
            }
        };
        if !parts.is_empty() {
            self.save::<C>(role, parts);
        }
    }

    fn depends<C: crate::Config>(&self) -> Option<Mark> {
        let book = self.talk.book.as_deref()?;
        let furthest = |db: &rusqlite::Connection| spaces::furthest::<C>(db, &self.talk.reader, book);
        self.talk.tasks.store().read(furthest).ok().flatten()
    }

    fn place<C: crate::Config>(&self) {
        let Some(book) = self.talk.book.as_deref() else {
            return;
        };
        if spaces::place_new::<C>(self.talk.tasks.store(), &self.talk.reader, book).is_err() {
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
            depends: self.depends::<C>().filter(|_| voice),
        };
        let (first, id) = (self.thread.is_none(), said.message.id.clone());
        let words = told::words(&said.message.parts);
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

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = 48_000;

    fn said(text: &str, seconds: usize, began: Instant) -> Said {
        Said {
            text: text.to_owned(),
            sound: Some(Sound {
                began,
                ends: began + Duration::from_millis(u64::try_from(seconds * SECOND / 48).unwrap()),
            }),
            ..Said::new(1, true)
        }
    }

    fn text(said: Said) -> Option<String> {
        said.parts().into_iter().find_map(|part| {
            if let Part::Text { text } = part {
                Some(text)
            } else {
                None
            }
        })
    }

    #[test]
    fn only_whole_words_that_were_heard_are_kept() {
        let began = Instant::now();
        let after = |millis: u64| {
            let mut one = said("Mara left the key. Jory took it.", 2, began);
            one.cut = Some((began, one.likely(began + Duration::from_millis(millis))));
            text(one)
        };
        assert_eq!(after(0), None, "nobody heard any of it");
        assert_eq!(after(700).as_deref(), Some("Mara left…"));
        assert_eq!(after(1_150).as_deref(), Some("Mara left the key."));
        assert_eq!(after(2_000).as_deref(), Some("Mara left the key. Jory took it."));
    }

    #[test]
    fn what_the_app_says_was_heard_wins_over_the_estimate() {
        let mut one = said("Mara left the key.", 2, Instant::now());
        one.cut = Some((Instant::now(), 18));
        one.heard = Some(9);
        assert_eq!(text(one).as_deref(), Some("Mara left…"));
    }

    #[test]
    fn an_answer_only_read_is_kept_as_far_as_it_was_shown() {
        let mut one = Said::new(1, false);
        one.text = "Mara left".to_owned();
        one.cut = Some((Instant::now(), one.likely(Instant::now())));
        assert_eq!(text(one).as_deref(), Some("Mara left"));
    }

    #[test]
    fn a_picture_nobody_reached_is_not_kept_and_a_changed_one_is_kept_once() {
        let picture = |surface: &str, at: usize, plain: &str| {
            json!({"type": "show", "answer": 1, "at": at, "surface": surface, "plain": plain, "messages": [], "source": "quoted",
                "chapter": 3, "quote": "left the key", "place": {"href": "c3.xhtml", "start": 4, "end": 16}})
        };
        let mut one = said("Mara left the key. Jory took it.", 2, Instant::now());
        one.heard = Some(18);
        one.pictures = vec![
            picture("a", 0, "first"),
            picture("a", 9, "second"),
            picture("b", 20, "never seen"),
        ];
        let parts = one.parts();
        let shown: Vec<&str> = parts
            .iter()
            .filter_map(|part| {
                if let Part::Card { data, .. } = part {
                    data["plain"].as_str()
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(shown, ["second"]);
        assert!(matches!(
            &parts[2],
            Part::Citation {
                chapter: Some(3),
                start: Some(4),
                ..
            }
        ));
    }

    #[test]
    fn a_line_quoted_twice_is_kept_once_at_its_longest() {
        let line = |surface: &str, start: i64, end: i64, source: &str| {
            json!({"type": "show", "answer": 1, "at": 0, "surface": surface, "plain": surface, "messages": [],
                "source": source, "chapter": 2, "quote": "words", "place": {"href": "c2.xhtml", "start": start, "end": end}})
        };
        let kept = |pictures: Vec<Value>| -> Vec<String> {
            once_quoted(pictures)
                .iter()
                .filter_map(|picture| picture["surface"].as_str().map(str::to_owned))
                .collect()
        };
        let (short, long) = (line("heard", 10, 30, "quoted"), line("drawn", 10, 44, "quoted"));
        assert_eq!(kept(vec![short.clone(), long.clone()]), ["drawn"]);
        assert_eq!(kept(vec![long.clone(), short.clone()]), ["drawn"]);
        let next = line("next", 44, 60, "quoted");
        assert_eq!(kept(vec![long.clone(), next]), ["drawn", "next"]);
        assert_eq!(kept(vec![line("book", 10, 44, "known"), long]), ["book", "drawn"]);
    }
}
