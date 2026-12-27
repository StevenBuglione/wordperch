use std::collections::HashSet;
use std::sync::{Arc, Weak};

use rusqlite::Connection;
use wordperch_harness_api::{EarlierMessage, Speaker};
use wordperch_intelligence_api::assistant::models::Choice;
use wordperch_intelligence_api::rules::history::{History, recalled};
use wordperch_intelligence_api::spaces::SpacesCalls as _;
use wordperch_intelligence_api::tasks::model::ModelChoice;
use wordperch_intelligence_api::tasks::store::Tasks as _;
use wordperch_intelligence_api::threads::ThreadsCalls as _;
use wordperch_intelligence_api::voice::session::{Backing, Question};
use wordperch_providers_api::BoxFuture;
use wordperch_providers_api::routes::AccountRoute as _;
use wordperch_providers_api::task::Turn;
use wordperch_store::Error;
use wordperch_voice_api::Abilities;

use crate::Services;
use crate::api::Api;
use crate::api::access::Token;
use crate::api::account::Stop;
use crate::api::ai::connected::still_connected;
use crate::api::ask::{Turned, aloud, choose};
use crate::api::catalog::Reader;
use crate::api::voice::chat::Picks;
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
    gone: HashSet<String>,
    private_since: Option<i64>,
}

struct Asking<S: Services> {
    api: Weak<Api<S>>,
    token: Token,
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
        "intelligence_account_required" => {
            "The AI account the reader chose isn't connected any more, so nothing was sent. They can choose another in Settings, under AI accounts."
        }
        "sign_in_required" => "The agent's account needs the reader to sign in again.",
        _ => return String::new(),
    };
    format!("{words} Tell the reader so in a few words, and don't guess an answer.")
}

pub(super) const fn answers_for(able: &Abilities) -> bool {
    able.functions && !able.hands_off
}

pub(in crate::api) async fn answering<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: Option<&str>,
    picks: Picks,
) -> Option<(ModelChoice, String)> {
    let routes = running::routes_for(api, &reader.grant.id).await.ok()?;
    if let Some(chosen) = picks.chosen {
        let route = routes.iter().find(|route| route.choice_id() == chosen.account);
        let label = route.map_or_else(String::new, |route| route.declaration().label.to_string());
        return Some((chosen, label));
    }
    let known = routes.iter().map(|route| ModelChoice::account(route.choice_id()));
    let mut tried: Vec<String> = Vec::new();
    for choice in picks.recent.into_iter().chain(known) {
        if tried.contains(&choice.account) {
            continue;
        }
        tried.push(choice.account.clone());
        let account = Some(choice.account.clone());
        let chosen = choose(api, reader, book, "ask", account, None).await.ok().flatten();
        if let Some(chosen) = chosen.filter(Choice::prose) {
            return Some((choice, chosen.route().declaration().label.to_string()));
        }
    }
    None
}

pub(in crate::api) async fn helper<S: Services>(
    api: &Arc<Api<S>>,
    token: &Token,
    about: About,
    picks: Picks,
    earlier: &[EarlierMessage],
) -> Option<Arc<dyn Backing>> {
    let reader = catalog::reader(api, Some(token.clone()), false).await.ok()?;
    let who = reader.grant.id.clone();
    let private_since = api.db(move |store| store.read(|db| S::AiSpaces::private_since(db, &who)));
    let private_since = private_since.await.ok()?;
    let (choice, _) = answering(api, &reader, about.book.as_deref(), picks).await?;
    let said = earlier
        .iter()
        .map(|message| turn(message.speaker == Speaker::Reader, message.text.clone()));
    let said = Said {
        turns: said.collect(),
        thread: about.thread.clone(),
        gone: HashSet::new(),
        private_since,
    };
    Some(Arc::new(Helper(Arc::new(Asking {
        api: Arc::downgrade(api),
        token: token.clone(),
        reader: reader.grant.id.clone(),
        about,
        choice,
        said: tokio::sync::Mutex::new(said),
    }))))
}

impl<S: Services> Asking<S> {
    async fn without_what_is_gone(&self, api: &Arc<Api<S>>, said: &mut Said) {
        let thread = said.thread.clone().filter(|_| self.about.saves);
        let reader = self.reader.clone();
        let saved = move |db: &Connection, thread: String| {
            let gone = S::AiSpaces::kept_out(db, &thread)?;
            let mut messages = S::AiThreads::messages(db, &thread)?;
            messages.retain(|message| !gone.contains(&message.id));
            Ok::<_, Error>((gone, messages))
        };
        let read = api.db(move |store| {
            store.read(|db| {
                let private_since = S::AiSpaces::private_since(db, &reader)?;
                let saved = thread.map(|thread| saved(db, thread)).transpose()?;
                Ok::<_, Error>((private_since, saved))
            })
        });
        let Ok((private_since, saved)) = read.await else {
            said.turns.clear();
            return;
        };
        let newly_private = private_since > said.private_since;
        said.private_since = private_since;
        match saved {
            Some((gone, messages)) if newly_private || gone != said.gone => {
                said.gone = gone;
                said.turns = recalled(&messages, None::<&HashSet<String>>);
            }
            None if newly_private => said.turns.retain(|turn| turn.by_reader),
            Some(_) | None => {}
        }
    }

    async fn ask(&self, question: Question) -> Result<String, String> {
        let mut said = self.said.lock().await;
        let api = self.api.upgrade().ok_or_else(String::new)?;
        let reader = catalog::reader(&api, Some(self.token.clone()), false).await;
        let reader = reader.map_err(|stop| why(&stop))?;
        let routes = running::routes_for(&api, &self.reader)
            .await
            .map_err(|stop| why(&stop))?;
        let connected = still_connected::<S>(&routes, &self.reader, &self.choice.account).await;
        connected.map_err(|stop| why(&stop))?;
        self.without_what_is_gone(&api, &mut said).await;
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
