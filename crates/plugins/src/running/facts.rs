mod records;

use std::fmt;
use std::sync::Arc;

use wasmtime::{Engine, Store};
use wordperch_net::outside::{Asked, Budget, Courier, Failure, Reply};
use wordperch_sources_api::records::{BookRecord, PersonRecord, Question};
use wordperch_sources_api::source::{Answer, Answered, Introduction, LARGEST_PICTURE, Pending, Source};

use super::{CALL_TIMEOUT, Limits, Running, arm, classify, describe};
use crate::bindings::WordperchPluginPre;
use crate::bindings::facts::FactsHost;
use crate::bindings::facts::wordperch::plugin::fact_types as wire;
use crate::http::{MAX_BODY, MAX_SENT};
use crate::imports::{Caller, Env, State};

const MOST_STEPS: usize = 8;
const LONGEST_NOTE: usize = 64 * 1024;
const LONGEST_REASON: usize = 200;
const WAIT_SECONDS: u32 = 60;
const SHORTEST_WAIT: u32 = 5;
const TOO_MANY: u16 = 429;

pub(crate) struct Looks {
    pub(crate) env: Arc<Env>,
    pub(crate) engine: Engine,
    pub(crate) pre: WordperchPluginPre<State>,
    pub(crate) limits: Limits,
    pub(crate) courier: Courier,
    pub(crate) introduction: Introduction,
}

pub(crate) struct PluginSource(Looks);

impl fmt::Debug for PluginSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PluginSource")
            .field("introduction", &self.0.introduction)
            .field("courier", &self.0.courier)
            .finish_non_exhaustive()
    }
}

enum Records {
    People(Vec<wire::Person>),
    Books(Vec<wire::Book>),
}

struct Held {
    store: Store<State>,
    guest: FactsHost,
}

fn short(reason: &str) -> String {
    let plain = reason.trim().chars().filter(|c| !c.is_control());
    plain.take(LONGEST_REASON).collect()
}

fn busy<R>(wait: Option<u32>) -> Answer<R> {
    Answer::Busy {
        wait_seconds: wait.unwrap_or(WAIT_SECONDS).max(SHORTEST_WAIT),
    }
}

fn lost<R>(failure: Failure) -> Answer<R> {
    match failure {
        Failure::Refused(reason) => Answer::Failed(short(&reason)),
        Failure::Unreachable => Answer::Failed("The source couldn't be reached.".to_owned()),
        Failure::TooLarge => Answer::Failed("The source's answer is too large.".to_owned()),
        Failure::Spent => busy(None),
    }
}

fn broken<R>(error: &wasmtime::Error) -> Answer<R> {
    Answer::Failed(short(&describe(&classify(error))))
}

fn handed(reply: Reply) -> Result<wire::Reply, Answer<Records>> {
    let mut headers: Vec<(String, Vec<String>)> = Vec::new();
    for (name, value) in &reply.headers {
        let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
        match headers.iter_mut().find(|(known, _)| known == name.as_str()) {
            Some((_, values)) => values.push(value),
            None => headers.push((name.as_str().to_owned(), vec![value])),
        }
    }
    let body = String::from_utf8(reply.body);
    Ok(wire::Reply {
        status: reply.status,
        headers,
        body: body.map_err(|_| Answer::Failed("The source's answer is not text.".to_owned()))?,
    })
}

fn asked(request: wire::Request) -> Result<Asked, Answer<Records>> {
    if request.body.as_ref().is_some_and(|(text, _)| text.len() > MAX_SENT) {
        return Err(Answer::Failed("Requests are limited to 1 MiB.".to_owned()));
    }
    Ok(Asked {
        address: request.address,
        headers: request.headers,
        body: request.body,
    })
}

impl PluginSource {
    pub(crate) const fn new(looks: Looks) -> Self {
        Self(looks)
    }

    async fn hold(&self) -> wasmtime::Result<Held> {
        let looks = &self.0;
        let mut store = super::new_store(&looks.engine, &looks.env, &Caller::Plugin, looks.limits);
        let instance = looks.pre.instance_pre().instantiate_async(&mut store).await?;
        let guest = FactsHost::new(&mut store, &instance)?;
        Ok(Held { store, guest })
    }

    async fn ask(&self, question: &Question, budget: &mut Budget) -> Answer<Records> {
        let mut held = match tokio::time::timeout(CALL_TIMEOUT, self.hold()).await {
            Ok(Ok(held)) => held,
            Ok(Err(error)) => return broken(&error),
            Err(_) => return Answer::Failed("The plugin took too long.".to_owned()),
        };
        let question = records::question(question);
        let mut answered: Option<(String, wire::Reply)> = None;
        for _ in 0..=MOST_STEPS {
            let step = match self.step(&mut held, &question, answered.take()).await {
                Ok(step) => step,
                Err(answer) => return answer,
            };
            let ask = match step {
                wire::Step::Ask(ask) => ask,
                wire::Step::People(people) => return Answer::Found(Records::People(people)),
                wire::Step::Books(books) => return Answer::Found(Records::Books(books)),
                wire::Step::Nothing => return Answer::Nothing,
                wire::Step::Busy(wait) => return busy(wait),
                wire::Step::Failed(reason) => return Answer::Failed(short(&reason)),
            };
            if ask.note.len() > LONGEST_NOTE {
                return Answer::Failed("The plugin's note is longer than 64 KiB.".to_owned());
            }
            answered = match self.fetch(ask.request, budget).await {
                Ok(reply) => Some((ask.note, reply)),
                Err(answer) => return answer,
            };
        }
        Answer::Failed(format!("The plugin wanted more than {MOST_STEPS} requests."))
    }

    async fn step(
        &self,
        held: &mut Held,
        question: &wire::Question,
        answered: Option<(String, wire::Reply)>,
    ) -> Result<wire::Step, Answer<Records>> {
        arm(&mut held.store, CALL_TIMEOUT, self.0.limits.fuel);
        let facts = held.guest.wordperch_plugin_facts();
        let stepping = async {
            match &answered {
                None => facts.call_begin(&mut held.store, question).await,
                Some((note, reply)) => facts.call_next(&mut held.store, question, note, reply).await,
            }
        };
        match tokio::time::timeout(CALL_TIMEOUT, stepping).await {
            Ok(step) => step.map_err(|error| broken(&error)),
            Err(_) => Err(Answer::Failed("The plugin took too long.".to_owned())),
        }
    }

    async fn fetch(&self, request: wire::Request, budget: &mut Budget) -> Result<wire::Reply, Answer<Records>> {
        let sent = self.0.courier.send(&asked(request)?, MAX_BODY, budget).await;
        let reply = sent.map_err(lost)?;
        if reply.status == TOO_MANY {
            return Err(busy(reply.wait_seconds()));
        }
        handed(reply)
    }
}

impl Source for PluginSource {
    fn introduction(&self) -> &Introduction {
        &self.0.introduction
    }

    fn people<'a>(&'a self, question: &'a Question, allowance: u32) -> Pending<'a, Answered<Vec<PersonRecord>>> {
        Box::pin(async move {
            let mut budget = Budget::of(allowance);
            let answer = match (&self.0.introduction.people, self.ask(question, &mut budget).await) {
                (Some(about), Answer::Found(Records::People(people))) => {
                    records::some(people.into_iter().filter_map(|one| records::person(one, about)))
                }
                (_, answer) => records::other(answer),
            };
            Answered {
                answer,
                requests: budget.used(),
            }
        })
    }

    fn books<'a>(&'a self, question: &'a Question, allowance: u32) -> Pending<'a, Answered<Vec<BookRecord>>> {
        Box::pin(async move {
            let mut budget = Budget::of(allowance);
            let answer = match (&self.0.introduction.books, self.ask(question, &mut budget).await) {
                (Some(about), Answer::Found(Records::Books(books))) => {
                    records::some(books.into_iter().filter_map(|one| records::book(one, about)))
                }
                (_, answer) => records::other(answer),
            };
            Answered {
                answer,
                requests: budget.used(),
            }
        })
    }

    fn picture<'a>(&'a self, address: &'a str, allowance: u32) -> Pending<'a, Answered<Vec<u8>>> {
        Box::pin(async move {
            let mut budget = Budget::of(allowance);
            let asked = Asked {
                address: address.to_owned(),
                ..Asked::default()
            };
            let answer = match self.0.courier.send(&asked, LARGEST_PICTURE, &mut budget).await {
                Ok(reply) => match reply.status {
                    200..=299 => Answer::Found(reply.body),
                    404 | 410 => Answer::Nothing,
                    TOO_MANY | 503 => busy(reply.wait_seconds()),
                    status => Answer::Failed(format!("The picture was answered with status {status}.")),
                },
                Err(Failure::TooLarge) => Answer::Nothing,
                Err(failure) => lost(failure),
            };
            Answered {
                answer,
                requests: budget.used(),
            }
        })
    }
}

impl Running {
    pub(crate) fn source(&self) -> Option<Arc<dyn Source>> {
        let source: Arc<dyn Source> = Arc::<PluginSource>::clone(self.facts.as_ref()?);
        Some(source)
    }
}
