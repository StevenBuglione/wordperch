use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use tokio::sync::{Notify, watch};
use wordperch_core::utf16;
use wordperch_harness_api::{Input, WorkState};
use wordperch_intelligence_api::voice::Pages;
use wordperch_voice_api::{
    Asked, FINISH, GO_ON, LiveTool, LiveTools, OpenPage, Pending, Said, Sight, Talking, Unmet, Wrote,
};

pub(super) use going::Leaving;
use words::Words;

use super::session::timings::Tools;
use super::stage::{self, Book, Stage, Touched};

mod going;
mod words;

const HEARING: Duration = Duration::from_millis(2_500);
const PAINTING: Duration = Duration::from_secs(4);
const SAVING: Duration = Duration::from_secs(6);
const OPENED: &str = "The reader has just opened a page of their notebook. The agent can read it with read_page.";
const CLOSED: &str = "The reader has just left the page of their notebook.";
const MOST_TURNS: u32 = 60;
const WORK: [&str; 4] = ["show", "thinking", "step", "card"];

#[derive(Debug, Default)]
struct Painted {
    last: u32,
    away: Vec<(u32, Sight)>,
}

impl Painted {
    fn sight(&self, number: u32) -> Sight {
        let away = self.away.iter().find(|(known, _)| *known == number);
        away.map_or(Sight::Showing, |(_, sight)| *sight)
    }
}

#[derive(Debug)]
struct State {
    stage: Stage,
    turn: u32,
    unsure: bool,
    cut: bool,
    working: bool,
    turns: u32,
    frames: Vec<Value>,
}

#[derive(Debug)]
pub(super) struct Board {
    state: Mutex<State>,
    ready: Notify,
    tells: bool,
    cards: bool,
    asked: watch::Sender<Option<Asked>>,
    words: watch::Sender<Words>,
    pages: Mutex<Pages>,
    wrote: AtomicU32,
    painted: watch::Sender<Painted>,
    going: Option<Mutex<going::Going>>,
    pub(super) tools: Tools,
}

fn refused(reason: &'static str, words: &str) -> Unmet {
    Unmet {
        reason,
        words: words.to_owned(),
    }
}

impl Board {
    pub(super) fn new(book: Option<Book>, tells: bool, pages: Pages) -> Self {
        Self {
            state: Mutex::new(State {
                stage: Stage::new(book),
                turn: 0,
                unsure: false,
                cut: false,
                working: false,
                turns: 0,
                frames: Vec::new(),
            }),
            ready: Notify::new(),
            tells,
            cards: false,
            asked: watch::Sender::new(None),
            words: watch::Sender::new(Words::default()),
            pages: Mutex::new(pages),
            wrote: AtomicU32::new(0),
            painted: watch::Sender::new(Painted::default()),
            going: None,
            tools: Tools::default(),
        }
    }

    pub(super) const fn with_cards(mut self, cards: bool) -> Self {
        self.cards = cards;
        self
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn pages(&self) -> MutexGuard<'_, Pages> {
        self.pages.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn turned_to(&self, pages: Pages) -> Option<&'static str> {
        let mut now = self.pages();
        if !now.follows {
            return None;
        }
        let (before, page) = (now.page.clone(), pages.page.clone());
        *now = Pages { follows: true, ..pages };
        drop(now);
        match page {
            page if page == before => None,
            Some(_) => Some(OPENED),
            None => Some(CLOSED),
        }
    }

    pub(super) fn painted(&self, number: u32, out_of_sight: Option<&str>) {
        let sight = match out_of_sight {
            None => Sight::Showing,
            Some("above") => Sight::Above,
            Some("below") => Sight::Below,
            Some(_) => Sight::Unknown,
        };
        if number > self.wrote.load(Ordering::Acquire) {
            return;
        }
        self.painted.send_if_modified(|painted| {
            if number <= painted.last {
                return false;
            }
            painted.last = number;
            if sight != Sight::Showing {
                painted.away.push((number, sight));
            }
            true
        });
    }

    pub(super) fn typed(&self, text: &str) {
        self.words.send_modify(|words| words.typed(text));
    }

    fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let mut state = self.state();
        let out = change(&mut state);
        let shown = state.stage.take();
        state.frames.extend(shown);
        let wake = !state.frames.is_empty();
        drop(state);
        if wake {
            self.ready.notify_one();
        }
        out
    }

    pub(super) async fn ready(&self) {
        self.ready.notified().await;
    }

    pub(super) fn take(&self) -> Vec<Value> {
        std::mem::take(&mut self.state().frames)
    }

    pub(super) async fn tell_refused(&self, talking: &mut dyn Talking) {
        let refused = self.state().stage.refused();
        let (asked, quiet): (Vec<_>, Vec<_>) = refused.into_iter().partition(|one| one.asks);
        for refused in quiet {
            talking.say(Input::Noticed(refused.words)).await;
        }
        for refused in asked {
            let (call, text) = (refused.call, refused.words);
            talking.say(Input::Returned { call, text }).await;
        }
    }

    pub(super) fn follows(&self) -> bool {
        self.pages().follows
    }

    pub(super) fn working(&self) -> bool {
        self.state().working()
    }

    pub(super) fn shows(&self) -> bool {
        self.state().stage.ready()
    }

    pub(super) fn turn(&self) -> u32 {
        self.state().turn
    }

    pub(super) fn turns(&self) -> u32 {
        self.state().turns
    }

    pub(super) fn saved(&self, saved: Option<Asked>) {
        self.asked.send_replace(saved);
    }

    pub(super) fn unsure(&self) -> bool {
        self.state().unsure
    }

    pub(super) fn moves_on(&self, turn: u32, text: &str) -> bool {
        let state = self.state();
        (state.unsure || turn > state.turn) && !utf16::trim(text).is_empty()
    }

    pub(super) fn heard(&self, turn: u32, text: &str, last: bool) {
        self.words.send_modify(|words| words.heard(turn, text, last));
        self.change(|state| {
            if turn > state.turn {
                state.turn = turn;
                state.unsure = true;
                state.stage.paused();
                state.forget(&["show"]);
            }
            if state.unsure && !utf16::trim(text).is_empty() {
                state.turned();
            }
            state.unsure &= !last;
        });
    }

    pub(super) fn replies(&self, answer: u32) -> bool {
        let state = self.state();
        state.unsure && state.stage.begins(answer)
    }

    pub(super) fn moved_on(&self) {
        self.change(|state| {
            state.turned();
        });
    }

    pub(super) fn stopped(&self) {
        self.words.send_modify(Words::stopped);
        self.change(|state| {
            state.cut = true;
            state.unsure = false;
            state.stage.stopped();
            state.forget(&WORK);
        });
    }

    pub(super) fn answered(&self, answer: u32, text: &str, last: bool) {
        let working = self.change(|state| {
            state.stage.hear(answer, text, last);
            state.working
        });
        self.words.send_modify(|words| {
            words.answered(answer, text, last);
            if last && !working {
                words.rests();
            }
        });
    }

    pub(super) fn sounded(&self, answer: u32, bytes: usize) {
        self.change(|state| state.stage.sounds(answer, bytes));
    }

    pub(super) fn called(&self, answer: u32, asked: (&str, &str), arguments: &str) {
        self.change(|state| state.stage.called(answer, asked, arguments));
    }

    pub(super) fn worked(&self, now: WorkState) {
        self.words.send_modify(|words| words.worked(now == WorkState::Started));
        let tells = self.tells;
        self.change(|state| {
            let working = now == WorkState::Started;
            state.cut = matches!(now, WorkState::Stopped | WorkState::Failed);
            state.turns += u32::from(working);
            if state.cut {
                state.stage.dropped();
                state.forget(&WORK);
            }
            if !working {
                state.stage.look(None);
            }
            if tells && (working || state.working) {
                state.frames.push(json!({"type": "working", "on": working}));
            }
            state.working = working;
        });
    }

    pub(super) fn spent(&self) -> bool {
        self.state().turns > MOST_TURNS
    }

    pub(super) fn touched(&self, touch: &Map<String, Value>) -> Option<Touched> {
        self.change(|state| state.stage.touched(touch))
    }
}

impl State {
    const fn working(&self) -> bool {
        self.working && !self.cut
    }

    fn turned(&mut self) {
        self.unsure = false;
        self.stage.turned();
        self.forget(&WORK);
    }

    fn forget(&mut self, kinds: &[&str]) {
        self.frames.retain(|frame| {
            let kind = frame["type"].as_str().unwrap_or_default();
            !kinds.contains(&kind)
        });
    }
}

impl LiveTools for Board {
    fn offered(&self) -> Vec<LiveTool> {
        let mut tools = if self.shows() { stage::tools(false) } else { Vec::new() };
        tools.extend(self.going.iter().flat_map(|_| going::tools()));
        tools
    }

    fn call(&self, name: &str, arguments: &str) -> Result<String, Unmet> {
        let cut = || refused("stopped", "The reader stopped this answer. Don't go on with it.");
        if matches!(name, GO_ON | FINISH) {
            return if self.state().cut { Err(cut()) } else { self.leave(name) };
        }
        self.change(|state| {
            if state.cut {
                return Err(cut());
            }
            state.stage.call(name, arguments)
        })
    }

    fn question(&self) -> Pending<'static, Option<Asked>> {
        let mut asked = self.asked.subscribe();
        Box::pin(async move {
            let saved = asked.wait_for(Option::is_some);
            let saved = tokio::time::timeout(SAVING, saved).await.ok()?;
            saved.ok()?.clone()
        })
    }

    fn page(&self) -> Option<OpenPage> {
        let pages = self.pages();
        Some(OpenPage {
            page: pages.page.clone()?,
            block: pages.block.clone(),
        })
    }

    fn said(&self) -> Pending<'static, Said> {
        let mut words = self.words.subscribe();
        Box::pin(async move {
            drop(tokio::time::timeout(HEARING, words.wait_for(Words::sure)).await);
            words.borrow().said()
        })
    }

    fn wrote(&self, wrote: Wrote) -> Pending<'static, Sight> {
        let (follows, open) = {
            let pages = self.pages();
            (pages.follows, pages.page.clone())
        };
        if !follows {
            return Box::pin(async { Sight::Unknown });
        }
        let number = self.wrote.fetch_add(1, Ordering::AcqRel) + 1;
        let here = open.as_ref() == Some(&wrote.page);
        let frame = json!({"type": "wrote", "number": number, "page": wrote.page, "change": wrote.change,
            "revision": wrote.revision});
        self.change(|state| state.frames.push(frame));
        let mut painted = self.painted.subscribe();
        Box::pin(async move {
            let seen = painted.wait_for(|painted| painted.last >= number);
            match tokio::time::timeout(PAINTING, seen).await {
                Ok(Ok(painted)) if here => painted.sight(number),
                _ => Sight::Unknown,
            }
        })
    }

    fn picture(&self, name: &str) -> Option<String> {
        self.state().stage.kept(name).map(|picture| picture.to_string())
    }

    fn opened(&self, chapter: i64) {
        let tells = self.tells;
        self.change(|state| {
            if !state.working() {
                return;
            }
            if tells {
                state
                    .frames
                    .push(json!({"type": "working", "on": true, "chapter": chapter}));
            }
            state.stage.look(Some(chapter));
        });
    }

    fn cards(&self) -> bool {
        self.cards
    }

    fn card(&self, card: &str) {
        let Ok(card) = serde_json::from_str::<Value>(card) else {
            return;
        };
        self.change(|state| {
            if !state.cut {
                state.frames.push(json!({"type": "card", "card": card}));
            }
        });
    }

    fn thought(&self, text: &str, summary: bool) {
        let source = if summary { "summary" } else { "raw" };
        self.change(|state| {
            if state.working() && !text.is_empty() {
                let frame = json!({"type": "thinking", "text": text, "source": source});
                state.frames.push(frame);
            }
        });
    }

    fn used(&self, step: &str) {
        let Ok(call) = serde_json::from_str::<Value>(step) else {
            return;
        };
        self.tools.used(&call, Instant::now());
        self.change(|state| {
            if state.working() {
                state.frames.push(json!({"type": "step", "call": call}));
            }
        });
    }
}
