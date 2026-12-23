use std::sync::{Arc, Weak};

use wordperch_harness_api::{EarlierMessage, Speaker};
use wordperch_intelligence_api::assistant::models::Choice as _;
use wordperch_intelligence_api::providers::BoxFuture;
use wordperch_intelligence_api::providers::routes::AccountRoute as _;
use wordperch_intelligence_api::providers::task::Turn;
use wordperch_intelligence_api::rules::history::History;
use wordperch_intelligence_api::tasks::model::ModelChoice;
use wordperch_intelligence_api::tasks::store::Tasks as _;
use wordperch_intelligence_api::voice::session::{Backing, Question};
use wordperch_store::Error;

use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::ask::{Turned, aloud, choose};
use crate::api::{catalog, running};

const MOST_SAID: usize = 12;

struct Asking<S: Services> {
    api: Weak<Api<S>>,
    token: String,
    reader: String,
    book: Option<String>,
    choice: ModelChoice,
    said: tokio::sync::Mutex<Vec<Turn>>,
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
    book: Option<&str>,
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
        let chosen = choose(api, &reader, book, "ask", account, None).await;
        if chosen.is_ok_and(|chosen| chosen.is_some_and(|chosen| chosen.prose())) {
            let said = earlier
                .iter()
                .map(|message| turn(message.speaker == Speaker::Reader, message.text.clone()));
            return Some(Arc::new(Helper(Arc::new(Asking {
                api: Arc::downgrade(api),
                token: token.to_owned(),
                reader: reader.grant.id.clone(),
                book: book.map(str::to_owned),
                choice,
                said: tokio::sync::Mutex::new(said.collect()),
            }))));
        }
    }
    None
}

impl<S: Services> Asking<S> {
    async fn ask(&self, question: Question) -> Result<String, String> {
        let mut said = self.said.lock().await;
        let api = self.api.upgrade().ok_or_else(String::new)?;
        let reader = catalog::reader(&api, Some(self.token.clone()), false).await;
        let reader = reader.map_err(|stop| why(&stop))?;
        let (id, text, over) = (question.id.clone(), question.text.clone(), Arc::clone(&question.over));
        let left_out = said.len().saturating_sub(MOST_SAID);
        let history = History {
            turns: said.iter().skip(left_out).cloned().collect(),
            left_out,
        };
        let turned = Turned {
            choice: &self.choice,
            operation: &id,
            link: None,
            over: Some(&over),
        };
        let answer = aloud(&api, &reader, self.book.as_deref(), (question, history), turned).await;
        let answer = answer.map_err(|stop| why(&stop))?;
        said.extend([turn(true, text), turn(false, answer.clone())]);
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
