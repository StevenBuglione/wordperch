use std::fmt::Write as _;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use rusqlite::Connection;
use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use wordperch_intelligence_api::assistant::models::{Form, ModelsCalls as _, PLACE};
use wordperch_intelligence_api::gate::Route;
use wordperch_intelligence_api::threads::Threads as _;
use wordperch_providers_api::task::Written;
use wordperch_store::{Error, Result};

use super::super::super::super::account::Stop;
use super::super::super::super::ai::connected::standing_account;
use super::super::super::super::ai::space::ai_on;
use super::super::super::super::{Api, running};
use super::super::may_leave;
use super::agreed;
use crate::hosts::{Choice, Handle};
use crate::{Ports, Services};

const PRIVATE: &str = "intelligence_book_private";
const BUDGET: i64 = 2_000;

pub(super) struct Request {
    pub(super) name: &'static str,
    pub(super) title: String,
    pub(super) instructions: &'static str,
    pub(super) told: Value,
    pub(super) fields: Vec<(&'static str, Value)>,
}

impl Request {
    pub(super) fn operation(&self, entry: &str) -> String {
        let asked = format!("{}/{entry}/{}", self.name, self.told);
        let mut id = String::with_capacity(36);
        for (at, byte) in Sha256::digest(asked).iter().take(16).enumerate() {
            if [4, 6, 8, 10].contains(&at) {
                id.push('-');
            }
            let _ = write!(id, "{byte:02x}");
        }
        id
    }

    fn schema(&self) -> Value {
        let names: Vec<&str> = self.fields.iter().map(|(name, _)| *name).collect();
        let properties: Map<String, Value> = self
            .fields
            .iter()
            .map(|(name, kind)| ((*name).to_owned(), kind.clone()))
            .collect();
        json!({ "type": "object", "properties": properties, "required": names, "additionalProperties": false })
    }
}

#[derive(Clone, Copy)]
pub(super) struct About<'a> {
    pub(super) reader: &'a str,
    pub(super) book: &'a str,
    pub(super) called: &'a str,
    pub(super) entry: &'a str,
    pub(super) operation: &'a str,
}

struct Left<'a, S: Services> {
    _api: std::marker::PhantomData<fn() -> S>,
    about: About<'a>,
}

impl<S: Services> wordperch_intelligence_api::gate::Library<wordperch_store::Sqlite> for Left<'_, S> {
    fn book_title<'a>(
        &'a self,
        _reader: &'a str,
        _book: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String>> + Send + 'a>> {
        Box::pin(async { Ok(self.about.called.to_owned()) })
    }

    fn evidence(&self, db: &Connection, _route: &Route) -> Result<()> {
        let open = agreed::<S>(db, self.about.reader)? == Some(true)
            && ai_on::<S>(db, self.about.reader, self.about.book)?
            && may_leave::<S>(db, self.about.entry)?;
        if open { Ok(()) } else { Err(Error::Failure(PRIVATE)) }
    }
}

fn plain(stop: Stop) -> Error {
    match stop {
        Stop::Fail(error) => error,
        Stop::Library(code) => Error::Failure(code),
        Stop::Reply(_) => Error::Internal("placing a book was answered with a reply"),
    }
}

pub(super) async fn chosen<S: Services>(api: &Arc<Api<S>>, reader: &str, book: &str) -> Result<Option<Choice<S>>> {
    let routes = running::routes_for(api, reader).await.map_err(plain)?;
    let Some(account) = standing_account(api, reader, &routes).await.map_err(plain)? else {
        return Ok(None);
    };
    let (user, book) = (reader.to_owned(), book.to_owned());
    api.db(move |store| store.read(|db| S::AiModels::resolve(db, &user, Some(&book), PLACE, Some(&account), &routes)))
        .await
}

pub(super) async fn filled<S: Services>(
    api: &Arc<Api<S>>,
    handle: &Arc<Handle<S>>,
    choice: &Choice<S>,
    about: About<'_>,
    request: Request,
) -> Result<Value> {
    let left = Left::<S> {
        _api: std::marker::PhantomData,
        about,
    };
    let tasks = Arc::clone(api.threads()?.tasks());
    let runner = crate::hosts::Runner::<'_, S> {
        gated: crate::hosts::Gated::<'_, S> {
            tasks: &tasks,
            current: Some(handle),
            link: None,
            library: &left,
            runs: running::RUNS,
        },
        reader: about.reader,
        book: Some(about.book),
    };
    let schema = request.schema();
    let form = Form {
        task: PLACE,
        title: request.title,
        written: Written {
            name: request.name,
            instructions: request.instructions.to_owned(),
            prompt: request.told.to_string(),
            schema,
            extras: &[],
            budget: BUDGET,
        },
        passages: Vec::new(),
        operation: about.operation.to_owned(),
    };
    Ok(S::AiModels::run_form::<Ports<S>>(&runner, choice, form).await?.answer)
}
