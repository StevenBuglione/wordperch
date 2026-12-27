use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};
use tokio::task::JoinHandle;
use wordperch_core::utf16;
use wordperch_harness_api::{Input, VoiceFunction, WorkState};
use wordperch_intelligence_api::voice::session::{Backing, Question};
use wordperch_providers_api::task::Aloud;
use wordperch_signals::Trace;
use wordperch_voice_api::{Asked, LiveTool, LiveTools, OpenPage, Pending, Said, Sight, Unmet, Wrote};

use crate::voice::board::Board;
use crate::voice::stage::Draws;
use crate::voice::{Doing, work};

const ASK: &str = "ask_agent";
const LONGEST_QUESTION: usize = 2_000;
const LONGEST_ANSWER: usize = 4_000;
const HOW: &str = "Asks the agent to look something up in the reader's books or to draw a picture about it, or to \
write in their notebook. The reader \
sees the picture by themselves, so don't mention it.";
const HELPS: &str = "It also proposes changes to the reader's helpers, small things that work by themselves, such as \
picking a book every Sunday.";
const QUESTION: &str = "The reader's whole request in the language they just used, clear on its own: names in place of \
he, that or there, and everything they asked to see.";
const EMPTY: &str = "That request was empty. Ask the reader what they want to know.";
const FAILED: &str = "The agent couldn't answer. Tell the reader in a few words, and don't guess.";

#[derive(Debug)]
struct Turn {
    board: Arc<Board>,
    over: Arc<AtomicBool>,
}

impl LiveTools for Turn {
    fn offered(&self) -> Vec<LiveTool> {
        self.board.offered()
    }

    fn call(&self, name: &str, arguments: &str) -> Result<String, Unmet> {
        if self.over.load(Ordering::Acquire) {
            return Err(Unmet {
                reason: "stopped",
                words: "The reader moved on. Don't go on with it.".to_owned(),
            });
        }
        self.board.call(name, arguments)
    }

    fn question(&self) -> Pending<'static, Option<Asked>> {
        if self.over.load(Ordering::Acquire) {
            return Box::pin(async { None });
        }
        self.board.question()
    }

    fn page(&self) -> Option<OpenPage> {
        self.board.page()
    }

    fn said(&self) -> Pending<'static, Said> {
        if self.over.load(Ordering::Acquire) {
            return Box::pin(async { Said::default() });
        }
        self.board.said()
    }

    fn wrote(&self, wrote: Wrote) -> Pending<'static, Sight> {
        self.board.wrote(wrote)
    }

    fn picture(&self, name: &str) -> Option<String> {
        self.board.picture(name)
    }

    fn opened(&self, chapter: i64) {
        if !self.over.load(Ordering::Acquire) {
            self.board.opened(chapter);
        }
    }

    fn thought(&self, text: &str, summary: bool) {
        if !self.over.load(Ordering::Acquire) {
            self.board.thought(text, summary);
        }
    }

    fn cards(&self) -> bool {
        self.board.cards()
    }

    fn card(&self, card: &str) {
        if !self.over.load(Ordering::Acquire) {
            self.board.card(card);
        }
    }

    fn used(&self, step: &str) {
        if !self.over.load(Ordering::Acquire) {
            self.board.used(step);
        }
    }
}

struct Running {
    call: String,
    id: String,
    turn: Arc<Turn>,
    asked: JoinHandle<Result<String, String>>,
}

pub(super) struct Helper {
    backing: Arc<dyn Backing>,
    board: Arc<Board>,
    language: String,
    trace: Trace,
    running: Option<Running>,
}

pub(super) struct Told {
    pub(super) result: Input,
    pub(super) state: WorkState,
}

pub(super) fn function(helpers: bool) -> VoiceFunction {
    let question = json!({"type": "string", "description": QUESTION});
    let schema = json!({"type": "object", "properties": {"question": question}, "required": ["question"],
        "additionalProperties": false});
    VoiceFunction {
        name: ASK.to_owned(),
        description: if helpers {
            format!("{HOW} {HELPS}")
        } else {
            HOW.to_owned()
        },
        parameters: schema.to_string(),
        waits: true,
    }
}

fn question(arguments: &str) -> Option<String> {
    let asked: Value = serde_json::from_str(arguments).ok()?;
    let text = utf16::trim(asked.get("question")?.as_str()?).to_owned();
    (!text.is_empty()).then(|| utf16::take(&text, LONGEST_QUESTION).into_owned())
}

impl Helper {
    pub(super) fn new(backing: Arc<dyn Backing>, board: Arc<Board>, language: &str, trace: Trace) -> Self {
        Self {
            backing,
            board,
            language: language.to_owned(),
            trace,
            running: None,
        }
    }

    pub(super) fn answers(name: &str) -> bool {
        name == ASK
    }

    pub(super) const fn busy(&self) -> bool {
        self.running.is_some()
    }

    pub(super) fn begin(&mut self, call: String, arguments: &str) -> WorkState {
        self.stop();
        let id = wordperch_store::uuid().unwrap_or_else(|_| call.clone());
        let turn = Arc::new(Turn {
            board: Arc::clone(&self.board),
            over: Arc::default(),
        });
        let draws = if self.board.shows() { Draws::Often } else { Draws::Never };
        let asked = match question(arguments) {
            Some(text) => tokio::spawn(self.trace.clone().scope(self.backing.ask(Question {
                id: id.clone(),
                text,
                aloud: Aloud {
                    guide: work(
                        Doing {
                            acts: false,
                            draws,
                            pages: self.board.follows(),
                        },
                        &self.language,
                        None,
                        None,
                    ),
                    tools: Arc::<Turn>::clone(&turn),
                },
                over: Arc::clone(&turn.over),
            }))),
            None => tokio::spawn(async { Err(EMPTY.to_owned()) }),
        };
        self.running = Some(Running { call, id, turn, asked });
        WorkState::Started
    }

    pub(super) async fn done(&mut self) -> Told {
        let Some(running) = &mut self.running else {
            return std::future::pending().await;
        };
        let answered = (&mut running.asked).await;
        let call = std::mem::take(&mut running.call);
        running.turn.over.store(true, Ordering::Release);
        self.running = None;
        let (text, state) = match answered {
            Ok(Ok(answer)) => (
                format!(
                    "The agent's answer, to say in your own short sentences and in the language the reader just used:\n{}",
                    utf16::take(&answer, LONGEST_ANSWER)
                ),
                WorkState::Finished,
            ),
            Ok(Err(why)) if !why.is_empty() => (why, WorkState::Failed),
            Ok(Err(_)) | Err(_) => (FAILED.to_owned(), WorkState::Failed),
        };
        Told {
            result: Input::Returned { call, text },
            state,
        }
    }

    pub(super) fn stop(&mut self) -> bool {
        let Some(running) = self.running.take() else {
            return false;
        };
        running.turn.over.store(true, Ordering::Release);
        self.backing.stop(&running.id);
        true
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        self.stop();
    }
}
