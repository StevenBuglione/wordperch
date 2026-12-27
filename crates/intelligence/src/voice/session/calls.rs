use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use wordperch_intelligence_api::voice::Place;
use wordperch_intelligence_api::voice::acts::{Answer, Call, Hands, Source};
use wordperch_providers_api::BoxFuture;

use super::acting::{Acting, Request, Wish};
use super::frames;
use super::order::{Mark, Order};
use crate::voice::commands::{self, Judged};
use crate::voice::places::{self, Called};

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
    order: Arc<Order>,
}

pub(super) fn hands(book: &str, order: Arc<Order>) -> (Arc<dyn Hands>, mpsc::Receiver<Asked>) {
    let (calls, asked) = mpsc::channel(WAITING);
    let book = book.to_owned();
    (Arc::new(Open { book, calls, order }), asked)
}

impl Hands for Open {
    fn book(&self) -> &str {
        &self.book
    }

    fn turn(&self) -> u64 {
        self.order.turn()
    }

    fn wrote(&self, message: &str) {
        self.order.wrote(message);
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
    pub(super) request: Request,
    pub(super) name: &'static str,
    pub(super) id: String,
    pub(super) moves: bool,
    pub(super) frame: Value,
    pub(super) waiting: Vec<oneshot::Sender<Answer>>,
}

struct Evidence {
    request: String,
    words: String,
    mark: Mark,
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
        let Some(evidence) = self.evidence(call.source) else {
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
        if command.steers() && self.steered > evidence.mark.nth {
            return Err(("voice_action_not_asked", reply));
        }
        self.gate.take();
        let moved = self
            .acts
            .iter()
            .any(|act| act.moves && act.request.id == evidence.request);
        let mut wish = Wish {
            command,
            plays,
            sure,
            at: evidence.mark.at.filter(|_| !moved),
            withdrew: false,
        };
        let request = Request {
            id: evidence.request.clone(),
            nth: evidence.mark.nth,
        };
        match self.asked_by() {
            Some(asker) if asker.id == request.id => {}
            Some(asker) if asker.nth > request.nth => return Err(("voice_question_open", reply)),
            _ => frames.extend(self.withdraw(&mut wish)),
        }
        frames.extend(self.start::<C>(wish, name, request, None));
        match self.act(&evidence.request, name) {
            Some(act) => {
                act.waiting.push(reply);
                Ok(())
            }
            None => Err((frames::FAILED, reply)),
        }
    }

    fn evidence(&self, source: Source) -> Option<Evidence> {
        match source {
            Source::Typed(typed) => Some(Evidence {
                request: format!("message-{}", typed.message),
                mark: self.order.written(&typed.message),
                words: typed.text,
            }),
            Source::Said(turn) => {
                self.gate.current().filter(|_| self.order.answers_now(turn))?;
                Some(Evidence {
                    request: self.spoken_request().id,
                    words: self.said.clone(),
                    mark: self.said_mark.clone(),
                })
            }
        }
    }

    fn performs(&self, name: &str) -> bool {
        self.reading.tracked && self.able.iter().any(|able| able == name)
    }

    fn act(&mut self, request: &str, name: &str) -> Option<&mut Act> {
        self.acts
            .iter_mut()
            .find(|act| act.request.id == request && act.name == name)
    }

    fn asked_by(&self) -> Option<Request> {
        self.question
            .as_ref()
            .and_then(|question| self.request_of(&question.id))
    }

    pub(super) fn settled<C: crate::Config>(&mut self, frames: &[Value]) {
        for frame in frames {
            let id = frames::text(frame, "id");
            if let Some(act) = self.acts.iter_mut().find(|act| !id.is_empty() && act.id == id) {
                act.frame = frame.clone();
            }
        }
        let (store, reader, edition) = (self.store, self.reader, self.edition.as_deref());
        for act in &mut self.acts {
            if act.waiting.is_empty() {
                continue;
            }
            let Some(mut answer) = frames::answer(&act.frame) else {
                continue;
            };
            let place = act.frame.get("place");
            let href = place.map(|place| frames::text(place, "href"));
            let offset = place.and_then(|place| i32::try_from(place["offset"].as_i64()?).ok());
            let offset = offset.unwrap_or(0);
            if let (Ok(told), Some(href), Some(edition), "outcome") =
                (&mut answer, href, edition, frames::text(&act.frame, "type"))
                && let Ok(Some(called)) = store.read(|db| {
                    let href = href.to_owned();
                    places::called::<C>(db, reader, edition, &Place { href, offset })
                })
            {
                let frame = std::mem::take(told);
                *told = match called {
                    Called::Number(number) => frames::with(frame, "listedChapter", number),
                    Called::Name(name) => frames::with(frame, "chapterName", name),
                    Called::Later => frames::with(frame, "chapterName", "a later chapter"),
                };
            }
            for reply in act.waiting.drain(..) {
                drop(reply.send(answer.clone()));
            }
        }
    }
}
