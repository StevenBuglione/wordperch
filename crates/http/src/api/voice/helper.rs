use std::sync::{Arc, Weak};

use wordperch_harness_api::{EarlierMessage, Speaker};
use wordperch_intelligence_api::assistant::models::Choice as _;
use wordperch_intelligence_api::providers::BoxFuture;
use wordperch_intelligence_api::providers::routes::AccountRoute as _;
use wordperch_intelligence_api::providers::task::Turn;
use wordperch_intelligence_api::rules::history::{History, recalled};
use wordperch_intelligence_api::spaces::SpacesCalls as _;
use wordperch_intelligence_api::tasks::model::ModelChoice;
use wordperch_intelligence_api::tasks::store::Tasks as _;
use wordperch_intelligence_api::threads::ThreadsCalls as _;
use wordperch_intelligence_api::voice::session::{Backing, Question};
use wordperch_store::Error;

use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::ask::{Turned, aloud, choose};
use crate::api::{catalog, running};

const MOST_SAID: usize = 12;

pub(in crate::api) struct About {
    pub(in crate::api) book: Option<String>,
    pub(in crate::api) thread: Option<String>,
    pub(in crate::api) saves: bool,
}

struct Said {
    turns: Vec<Turn>,
    thread: Option<String>,
    gone: usize,
}

struct Asking<S: Services> {
    api: Weak<Api<S>>,
    token: String,
    reader: String,
    about: About,
    choice: ModelChoice,
    said: tokio::sync::Mutex<Said>,
}

pub(in crate::api) struct Helper<S: Services>(Arc<Asking<S>>);

fn turn(by_reader: bool, text: String) -> Turn {
    Turn {
        by_reader,
        model: None,
        text,
    }
}

fn why(stop: &Stop) -> String {
    let Stop::Fail(Error::Failure(code)) = stop else {
        return String::new();
    };
    let words = match *code {
        "intelligence_book_private" | "book_private" => "This book is private, so nothing about it can be looked up.",
        "intelligence_limit_daily" | "intelligence_limit_monthly" | "intelligence_limit_spend" => {
            "The reader has reached their limit for the agent for now."
        }
        "sign_in_required" | "intelligence_account_required" => {
            "The agent's account needs the reader to sign in again."
        }
        _ => return String::new(),
    };
    format!("{words} Tell the reader so in a few words, and don't guess an answer.")
}

pub(in crate::api) async fn helper<S: Services>(
    api: &Arc<Api<S>>,
    token: &str,
    about: About,
    picks: Vec<ModelChoice>,
    earlier: &[EarlierMessage],
) -> Option<Arc<dyn Backing>> {
    let reader = catalog::reader(api, Some(token.to_owned()), false).await.ok()?;
    let routes = running::routes_for(api, &reader.grant.id).await.ok()?;
    let known = routes.iter().map(|route| ModelChoice::account(route.choice_id()));
    let mut tried: Vec<String> = Vec::new();
    for choice in picks.into_iter().chain(known) {
        if tried.contains(&choice.account) {
            continue;
        }
        tried.push(choice.account.clone());
        let account = Some(choice.account.clone());
        let chosen = choose(api, &reader, about.book.as_deref(), "ask", account, None).await;
        if chosen.is_ok_and(|chosen| chosen.is_some_and(|chosen| chosen.prose())) {
            let said = earlier
                .iter()
                .map(|message| turn(message.speaker == Speaker::Reader, message.text.clone()));
            let said = Said {
                turns: said.collect(),
                thread: about.thread.clone(),
                gone: 0,
            };
            return Some(Arc::new(Helper(Arc::new(Asking {
                api: Arc::downgrade(api),
                token: token.to_owned(),
                reader: reader.grant.id.clone(),
                about,
                choice,
                said: tokio::sync::Mutex::new(said),
            }))));
        }
    }
    None
}

impl<S: Services> Asking<S> {
    async fn without_forgotten(&self, api: &Arc<Api<S>>, said: &mut Said) {
        let Some(thread) = said.thread.clone().filter(|_| self.about.saves) else {
            return;
        };
        let before = said.gone;
        let read = api.db(move |store| {
            store.read(|db| {
                let gone = S::AiSpaces::kept_out(db, &thread)?;
                let mut messages = S::AiThreads::messages(db, &thread)?;
                messages.retain(|message| !gone.contains(&message.id));
                Ok::<_, Error>((gone.len(), messages))
            })
        });
        match read.await {
            Ok((gone, _)) if gone == before => {}
            Ok((gone, messages)) => {
                said.gone = gone;
                said.turns = recalled(&messages, false, None);
            }
            Err(_) => said.turns.clear(),
        }
    }

    async fn ask(&self, question: Question) -> Result<String, String> {
        let mut said = self.said.lock().await;
        let api = self.api.upgrade().ok_or_else(String::new)?;
        let reader = catalog::reader(&api, Some(self.token.clone()), false).await;
        let reader = reader.map_err(|stop| why(&stop))?;
        self.without_forgotten(&api, &mut said).await;
        let tools = Arc::clone(&question.aloud.tools);
        let (id, text, over) = (question.id.clone(), question.text.clone(), Arc::clone(&question.over));
        let left_out = said.turns.len().saturating_sub(MOST_SAID);
        let history = History {
            turns: said.turns.iter().skip(left_out).cloned().collect(),
            left_out,
        };
        let turned = Turned {
            choice: &self.choice,
            operation: &id,
            link: None,
            over: Some(&over),
        };
        let answer = aloud(&api, &reader, &self.about, (question, history), turned).await;
        let answer = answer.map_err(|stop| why(&stop))?;
        if said.thread.is_none() && self.about.saves {
            said.thread = tools.question().await.map(|asked| asked.thread);
        }
        said.turns.extend([turn(true, text), turn(false, answer.clone())]);
        Ok(answer)
    }
}

impl<S: Services> Backing for Helper<S> {
    fn ask(&self, question: Question) -> BoxFuture<'static, Result<String, String>> {
        let asking = Arc::clone(&self.0);
        Box::pin(async move { asking.ask(question).await })
    }

    fn stop(&self, id: &str) {
        if let Some(tasks) = self.0.api.upgrade().and_then(|api| running::tasks(&api).ok()) {
            drop(tasks.cancel(&self.0.reader, id));
        }
    }
}
