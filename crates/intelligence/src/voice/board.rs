use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Map, Value, json};
use tokio::sync::Notify;
use wordperch_harness_api::WorkState;
use wordperch_voice_api::{ActionGate, LiveTool, LiveTools, Unmet};

use super::stage::{self, Book, Stage, Touched};

pub(super) const ACT: &str = "act";
const READS: &str = "get_chapter";
const MOST_TURNS: u32 = 60;

#[derive(Debug)]
struct State {
    stage: Stage,
    actions: ActionGate,
    turn: u32,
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
}

fn refused(reason: &'static str, words: &str) -> Unmet {
    Unmet {
        reason,
        words: words.to_owned(),
    }
}

fn act(actions: &[String]) -> LiveTool {
    let schema = json!({"type": "object", "additionalProperties": false, "required": ["action"],
        "properties": {"action": {"type": "string", "enum": actions}}});
    LiveTool {
        name: ACT,
        title: "Asked the app",
        description: "Does one thing in the reader's app, only when they just asked for it. Once for each request."
            .to_owned(),
        schema: schema.to_string(),
        changes: true,
    }
}

impl Board {
    pub(super) fn new(book: Option<Book>, actions: Vec<String>, tells: bool) -> Self {
        Self {
            state: Mutex::new(State {
                stage: Stage::new(book),
                actions: ActionGate::new(actions),
                turn: 0,
                cut: false,
                working: false,
                turns: 0,
                frames: Vec::new(),
            }),
            ready: Notify::new(),
            tells,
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

    pub(super) fn shows(&self) -> bool {
        self.state().stage.ready()
    }

    pub(super) fn turns(&self) -> u32 {
        self.state().turns
    }

    pub(super) fn heard(&self, turn: u32, last: bool) {
        self.change(|state| {
            if turn > state.turn {
                state.turn = turn;
                state.turned();
            }
            state.actions.heard(turn, last);
        });
    }

    pub(super) fn typed(&self) {
        self.change(|state| {
            state.turned();
            state.actions.heard(state.turn, true);
        });
    }

    pub(super) fn stopped(&self) {
        self.change(|state| {
            state.cut = true;
            state.actions.stopped();
            state.stage.stopped();
            state.forget();
        });
    }

    pub(super) fn answered(&self, answer: u32, text: &str, last: bool) {
        self.change(|state| state.stage.hear(answer, text, last));
    }

    pub(super) fn sounded(&self, answer: u32, bytes: usize) {
        self.change(|state| state.stage.sounds(answer, bytes));
    }

    pub(super) fn called(&self, answer: u32, name: &str, arguments: &str) {
        self.change(|state| state.stage.called(answer, name, arguments));
    }

    pub(super) fn proposed(&self, action: &str, turn: u32) {
        self.change(|state| state.act(action, turn));
    }

    pub(super) fn worked(&self, now: WorkState) {
        let tells = self.tells;
        self.change(|state| {
            let working = now == WorkState::Started;
            state.cut = matches!(now, WorkState::Stopped | WorkState::Failed);
            state.turns += u32::from(working);
            if state.cut {
                state.stage.dropped();
                state.forget();
            }
            if !working {
                state.stage.look(None);
            }
            if tells && state.working != working {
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
    fn turned(&mut self) {
        self.stage.turned();
        self.forget();
    }

    fn forget(&mut self) {
        self.frames.retain(|frame| frame["type"] != "show");
    }

    fn act(&mut self, action: &str, turn: u32) -> bool {
        let admitted = self.actions.admits(action, turn);
        if admitted {
            self.frames
                .push(json!({"type": "action", "action": action, "turn": turn}));
        }
        admitted
    }
}

impl LiveTools for Board {
    fn offered(&self) -> Vec<LiveTool> {
        let state = self.state();
        let mut tools = if state.stage.ready() {
            stage::tools(false)
        } else {
            Vec::new()
        };
        if !state.actions.offered().is_empty() {
            tools.push(act(state.actions.offered()));
        }
        tools
    }

    fn call(&self, name: &str, arguments: &str) -> Result<String, Unmet> {
        self.change(|state| {
            if state.cut {
                return Err(refused(
                    "stopped",
                    "The reader stopped this answer. Don't go on with it.",
                ));
            }
            if name != ACT {
                return state.stage.call(name, arguments);
            }
            let asked = super::parse(arguments).and_then(|asked| super::string(&asked, "action"));
            let turn = state.turn;
            if asked.is_some_and(|action| state.act(&action, turn)) {
                Ok("WordPerch passed it to the reader's app. The app tells the reader whether it worked.".to_owned())
            } else {
                Err(refused(
                    "not_asked",
                    "WordPerch didn't do it. The reader has to ask for it, and it happens once for each request.",
                ))
            }
        })
    }

    fn used(&self, tool: &str, input: &str) {
        if tool != READS {
            return;
        }
        let input = super::parse(input).unwrap_or_default();
        let Some(chapter) = input.get("chapter").and_then(Value::as_i64) else {
            return;
        };
        let tells = self.tells;
        self.change(|state| {
            if state.cut || !state.working {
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
}
