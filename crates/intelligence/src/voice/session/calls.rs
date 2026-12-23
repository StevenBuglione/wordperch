use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use wordperch_intelligence_api::providers::BoxFuture;
use wordperch_intelligence_api::voice::Place;
use wordperch_intelligence_api::voice::acts::{Answer, Call, Hands, Typed};
use wordperch_library_api::notes::Notes as _;
use wordperch_store::Error;

use super::acting::{Acting, Wish};
use super::frames;
use crate::voice::commands::{self, Judged};

const CONFIRMS: Duration = Duration::from_secs(12);
const WAITING: usize = 16;

#[derive(Debug)]
pub(super) struct Asked {
    pub(super) call: Call,
    pub(super) reply: oneshot::Sender<Answer>,
}

struct Open {
    book: String,
    calls: mpsc::Sender<Asked>,
}

pub(super) fn hands(book: &str) -> (Arc<dyn Hands>, mpsc::Receiver<Asked>) {
    let (calls, asked) = mpsc::channel(WAITING);
    let book = book.to_owned();
    (Arc::new(Open { book, calls }), asked)
}

impl Hands for Open {
    fn book(&self) -> &str {
        &self.book
    }

    fn call(&self, call: Call) -> BoxFuture<'static, Answer> {
        let (calls, action) = (self.calls.clone(), call.command.name());
        Box::pin(async move {
            let (reply, answered) = oneshot::channel();
            if calls.send(Asked { call, reply }).await.is_err() {
                return Err("voice_reader_not_here");
            }
            match tokio::time::timeout(CONFIRMS, answered).await {
                Ok(Ok(answer)) => answer,
                Ok(Err(_)) => Err("voice_reader_not_here"),
                Err(_) => Ok(frames::sent(action)),
            }
        })
    }
}

#[derive(Debug)]
pub(super) struct Act {
    pub(super) request: String,
    pub(super) name: &'static str,
    pub(super) id: String,
    pub(super) moves: bool,
    pub(super) frame: Value,
    pub(super) waiting: Vec<oneshot::Sender<Answer>>,
}

struct Evidence {
    request: String,
    words: String,
    at: Option<Place>,
}

impl Acting<'_> {
    pub(super) fn called<C: crate::Config>(&mut self, asked: Asked) -> Vec<Value> {
        let Asked { call, reply } = asked;
        let mut frames = Vec::new();
        if let Err(code) = self.carry::<C>(call, reply, &mut frames) {
            drop(code.1.send(Err(code.0)));
        }
        self.settled::<C>(&frames);
        frames.retain(|frame| frames::text(frame, "type") != "unclear");
        frames
    }

    fn carry<C: crate::Config>(
        &mut self,
        call: Call,
        reply: oneshot::Sender<Answer>,
        frames: &mut Vec<Value>,
    ) -> Result<(), (&'static str, oneshot::Sender<Answer>)> {
        let name = call.command.name();
        let Some(evidence) = self.evidence(call.typed) else {
            return Err(("voice_action_not_asked", reply));
        };
        if let Some(done) = self.act(&evidence.request, name) {
            done.waiting.push(reply);
            return Ok(());
        }
        if !self.performs(name) {
            return Err(("voice_app_cannot", reply));
        }
        let (command, plays, sure) = match commands::judge(&evidence.words, &call.command, call.plays) {
            Judged::Asked { command, plays, sure } if self.performs(command.name()) => (command, plays, sure),
            Judged::Asked { .. } => return Err(("voice_app_cannot", reply)),
            Judged::Unclear(why) => return Err((frames::doubt(why), reply)),
            Judged::NotAsked => return Err(("voice_action_not_asked", reply)),
        };
        self.gate.take();
        let moved = self.acts.iter().any(|act| act.moves && act.request == evidence.request);
        let wish = Wish {
            command,
            plays,
            sure,
            at: evidence.at.filter(|_| !moved),
        };
        if !self.asking_for(&evidence.request) {
            frames.extend(self.withdraw());
        }
        frames.extend(self.start::<C>(wish, name, evidence.request.clone(), None));
        match self.act(&evidence.request, name) {
            Some(act) => {
                act.waiting.push(reply);
                Ok(())
            }
            None => Err((frames::FAILED, reply)),
        }
    }

    fn evidence(&self, typed: Option<Typed>) -> Option<Evidence> {
        if let Some(typed) = typed {
            return Some(Evidence {
                request: format!("message-{}", typed.message),
                at: (self.moved_at < typed.at).then(|| self.at.clone()),
                words: typed.text,
            });
        }
        self.gate.current()?;
        Some(Evidence {
            request: self.spoken_request(),
            words: self.said.clone(),
            at: self.said_at.clone(),
        })
    }

    fn performs(&self, name: &str) -> bool {
        self.reading.tracked && self.able.iter().any(|able| able == name)
    }

    fn act(&mut self, request: &str, name: &str) -> Option<&mut Act> {
        self.acts
            .iter_mut()
            .find(|act| act.request == request && act.name == name)
    }

    fn asking_for(&self, request: &str) -> bool {
        self.question.as_ref().is_some_and(|question| {
            self.acts
                .iter()
                .any(|act| act.id == question.id && act.request == request)
        })
    }

    pub(super) fn settled<C: crate::Config>(&mut self, frames: &[Value]) {
        for frame in frames {
            let id = frames::text(frame, "id");
            if let Some(act) = self.acts.iter_mut().find(|act| !id.is_empty() && act.id == id) {
                act.frame = frame.clone();
            }
        }
        let (store, edition) = (self.store, self.edition.as_deref());
        for act in &mut self.acts {
            if act.waiting.is_empty() {
                continue;
            }
            let Some(mut answer) = frames::answer(&act.frame) else {
                continue;
            };
            let href = act.frame.get("place").map(|place| frames::text(place, "href"));
            if let (Ok(told), Some(href), Some(edition), "outcome") =
                (&mut answer, href, edition, frames::text(&act.frame, "type"))
                && let Ok(Some(chapter)) = store.read(|db| Ok::<_, Error>(C::Notes::chapter(db, edition, href)?))
            {
                *told = frames::with(std::mem::take(told), "listedChapter", chapter);
            }
            for reply in act.waiting.drain(..) {
                drop(reply.send(answer.clone()));
            }
        }
    }
}
