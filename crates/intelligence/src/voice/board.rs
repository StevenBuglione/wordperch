use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use tokio::sync::{Notify, watch};
use wordperch_core::utf16;
use wordperch_harness_api::{Input, WorkState};
use wordperch_voice_api::{Asked, LiveTool, LiveTools, Pending, Talking, Unmet};

use super::session::timings::Tools;
use super::stage::{self, Book, Stage, Touched};

const SAVING: Duration = Duration::from_secs(6);
const MOST_TURNS: u32 = 60;
const WORK: [&str; 3] = ["show", "thinking", "step"];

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
    asked: watch::Sender<Option<Asked>>,
    pub(super) tools: Tools,
}

fn refused(reason: &'static str, words: &str) -> Unmet {
    Unmet {
        reason,
        words: words.to_owned(),
    }
}

impl Board {
    pub(super) fn new(book: Option<Book>, tells: bool) -> Self {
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
            asked: watch::Sender::new(None),
            tools: Tools::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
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
        self.change(|state| {
            state.cut = true;
            state.unsure = false;
            state.stage.stopped();
            state.forget(&WORK);
        });
    }

    pub(super) fn answered(&self, answer: u32, text: &str, last: bool) {
        self.change(|state| state.stage.hear(answer, text, last));
    }

    pub(super) fn sounded(&self, answer: u32, bytes: usize) {
        self.change(|state| state.stage.sounds(answer, bytes));
    }

    pub(super) fn called(&self, answer: u32, asked: (&str, &str), arguments: &str) {
        self.change(|state| state.stage.called(answer, asked, arguments));
    }

    pub(super) fn worked(&self, now: WorkState) {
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
        if self.shows() { stage::tools(false) } else { Vec::new() }
    }

    fn call(&self, name: &str, arguments: &str) -> Result<String, Unmet> {
        self.change(|state| {
            if state.cut {
                return Err(refused(
                    "stopped",
                    "The reader stopped this answer. Don't go on with it.",
                ));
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
