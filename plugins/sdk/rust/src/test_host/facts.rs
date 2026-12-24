use super::{TestHost, http};
use crate::facts::{Facts, MOST_STEPS, Question, Reply, Request, Step};
use crate::{HttpError, Plugin};

impl<P: Plugin + Facts + Default> TestHost<P> {
    pub fn ask(&self, question: &Question) -> Step {
        let mut step = self.stepped(|plugin| plugin.begin(question));
        for _ in 0..MOST_STEPS {
            let Step::Ask(ask) = step else {
                return step;
            };
            let reply = match self.fetched(&ask.request) {
                Ok(reply) => reply,
                Err(reason) => return Step::Failed(reason),
            };
            step = self.stepped(|plugin| plugin.next(question, &ask.note, &reply));
        }
        match step {
            Step::Ask(_) => super::fail(format!(
                "the server stops after {MOST_STEPS} requests for one question, and the plugin wants more"
            )),
            done @ (Step::People(_) | Step::Books(_) | Step::Nothing | Step::Busy(_) | Step::Failed(_)) => done,
        }
    }

    pub fn answered(&self, question: &Question, reply: &Reply) -> Step {
        match self.stepped(|plugin| plugin.begin(question)) {
            Step::Ask(ask) => self.stepped(|plugin| plugin.next(question, &ask.note, reply)),
            done @ (Step::People(_) | Step::Books(_) | Step::Nothing | Step::Busy(_) | Step::Failed(_)) => done,
        }
    }

    fn stepped(&self, step: impl FnOnce(&P) -> Step) -> Step {
        self.on(None, |plugin, _| step(plugin))
    }

    fn fetched(&self, request: &Request) -> Result<Reply, String> {
        let body = request.body.as_ref().map(|(text, kind)| (text.as_str(), kind.as_str()));
        let method = if body.is_some() { "POST" } else { "GET" };
        let mut state = self.state.borrow_mut();
        match http::send(&mut state, method, &request.address, body, &request.headers) {
            Ok(result) => Ok(Reply {
                status: result.status,
                headers: result.headers,
                body: result.body,
            }),
            Err(HttpError::Refused(reason)) => {
                drop(state);
                super::fail(format!("the server refuses {}: {reason}", request.address))
            }
            Err(HttpError::Timeout) => Err("The source took too long.".to_owned()),
            Err(HttpError::Failed(reason)) => Err(reason),
        }
    }
}
