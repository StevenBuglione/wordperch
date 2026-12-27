use std::collections::BTreeSet;
use std::fmt::Debug;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use wasmtime::StoreLimits;
use wasmtime::component::ResourceTable;
use wordperch_store::Store;

use crate::bindings::wordperch::plugin::{clock, http, library, log, reader_storage, settings, storage, types};
use crate::folders::Shared;
use crate::http::{Failure, Method, PluginHttp};
use crate::manifest::declared::network_host;
use crate::manifest::{LIBRARY_READ, NETWORK_PREFIX, STORAGE, length};
use crate::moved::Moved;
use crate::records::Room;
use crate::service::{Access, RESERVED};
use crate::state;

pub use wordperch_plugins_api::library::{BookFacts, Caller, Library};

#[derive(Debug, Clone, Copy, Default)]
pub struct NoLibrary;

impl Library for NoLibrary {
    fn book(&self, _caller: &Caller, _id: &str) -> Option<BookFacts> {
        None
    }
}

pub type Log = Arc<dyn Fn(&str) + Send + Sync>;
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

#[derive(Clone)]
pub struct Services {
    pub store: Arc<Store>,
    pub http: Arc<dyn PluginHttp>,
    pub library: Arc<dyn Library>,
    pub folders: Arc<Shared>,
    pub log: Log,
    pub clock: Clock,
}

impl Debug for Services {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Services")
            .field("http", &self.http)
            .field("library", &self.library)
            .finish_non_exhaustive()
    }
}

impl Services {
    pub fn new(store: Arc<Store>) -> Result<Self, reqwest::Error> {
        Ok(Self {
            store,
            http: Arc::new(crate::http::Reqwest::new()?),
            library: Arc::new(NoLibrary),
            folders: Arc::new(Shared::new(PathBuf::new())),
            log: Arc::new(|line| tracing::debug!(target: "wordperch_plugins", line, "a plugin wrote a line")),
            clock: Arc::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX))
            }),
        })
    }
}

#[derive(Debug)]
pub(crate) struct Env {
    pub(crate) id: String,
    pub(crate) granted: BTreeSet<String>,
    pub(crate) services: Services,
    pub(crate) loopback_http: bool,
    pub(crate) service: Option<Access>,
    pub(crate) room: Room,
    pub(crate) unfinished: AtomicBool,
    pub(crate) films: Option<Moved>,
    pub(crate) withheld: Option<String>,
}

pub(crate) struct State {
    pub(crate) env: Arc<Env>,
    pub(crate) caller: Caller,
    pub(crate) limits: StoreLimits,
    pub(crate) deadline: Instant,
    pub(crate) table: ResourceTable,
    pub(crate) open: usize,
    pub(crate) backups: Option<crate::running::Turned>,
}

fn trap(message: impl Into<String>) -> wasmtime::Error {
    wasmtime::Error::msg(message.into())
}

fn denied(permission: &str) -> wasmtime::Error {
    trap(format!("The owner has not granted '{permission}'."))
}

impl State {
    pub(crate) fn require(&self, permission: &str) -> wasmtime::Result<()> {
        if self.env.granted.contains(permission) {
            Ok(())
        } else {
            Err(denied(permission))
        }
    }

    fn store(&self) -> &Store {
        &self.env.services.store
    }

    fn reader_key(&self, key: &str) -> Result<String, String> {
        let prefix = self
            .caller
            .storage_prefix()
            .ok_or("This call has no reader, so it has no reader storage.")?;
        Ok(prefix + key)
    }
}

fn valid_key(key: &str) -> bool {
    (1..=200).contains(&length(key))
}

fn check_put(key: &str, value: &str) -> Result<(), String> {
    if !valid_key(key) {
        return Err("Keys are 1 to 200 characters.".into());
    }
    if length(value) > 1_000_000 {
        return Err("Values are limited to one million characters.".into());
    }
    Ok(())
}

fn failed(error: wordperch_store::StoreError) -> wasmtime::Error {
    wasmtime::Error::new(error).context("The server's storage failed")
}

impl types::Host for State {}

impl log::Host for State {
    fn info(&mut self, message: String) -> wasmtime::Result<()> {
        let cut: String = message.chars().take(2000).collect();
        (self.env.services.log)(&format!("plugin {}: {cut}", self.env.id));
        Ok(())
    }

    fn warn(&mut self, message: String) -> wasmtime::Result<()> {
        let cut: String = message.chars().take(2000).collect();
        (self.env.services.log)(&format!("plugin {} warning: {cut}", self.env.id));
        Ok(())
    }
}

impl clock::Host for State {
    fn now_seconds(&mut self) -> wasmtime::Result<i64> {
        Ok((self.env.services.clock)())
    }
}

impl settings::Host for State {
    fn get(&mut self, key: String) -> wasmtime::Result<Option<String>> {
        if key.starts_with(RESERVED) || self.env.withheld.as_ref() == Some(&key) {
            return Ok(None);
        }
        let record = state::record(self.store(), &self.env.id).map_err(failed)?;
        Ok(record.and_then(|record| record.setting(&key).map(str::to_owned)))
    }
}

impl storage::Host for State {
    fn get(&mut self, key: String) -> wasmtime::Result<Option<String>> {
        self.require(STORAGE)?;
        if !valid_key(&key) {
            return Ok(None);
        }
        state::get(self.store(), &self.env.id, &key).map_err(failed)
    }

    fn put(&mut self, key: String, value: String) -> wasmtime::Result<Result<(), String>> {
        self.require(STORAGE)?;
        if let Err(reason) = check_put(&key, &value) {
            return Ok(Err(reason));
        }
        state::put(self.store(), &self.env.id, &key, &value).map_err(failed)?;
        Ok(Ok(()))
    }

    fn delete(&mut self, key: String) -> wasmtime::Result<()> {
        self.require(STORAGE)?;
        state::remove(self.store(), &self.env.id, &key).map_err(failed)
    }

    fn keys(&mut self, prefix: String) -> wasmtime::Result<Vec<String>> {
        self.require(STORAGE)?;
        state::keys(self.store(), &self.env.id, &prefix).map_err(failed)
    }
}

impl reader_storage::Host for State {
    fn get(&mut self, key: String) -> wasmtime::Result<Result<Option<String>, String>> {
        self.require(STORAGE)?;
        let full = match self.reader_key(&key) {
            Ok(full) if !key.is_empty() && valid_key(&full) => full,
            Ok(_) => return Ok(Ok(None)),
            Err(reason) => return Ok(Err(reason)),
        };
        Ok(Ok(state::get(self.store(), &self.env.id, &full).map_err(failed)?))
    }

    fn put(&mut self, key: String, value: String) -> wasmtime::Result<Result<(), String>> {
        self.require(STORAGE)?;
        let full = match self.reader_key(&key) {
            Ok(full) => full,
            Err(reason) => return Ok(Err(reason)),
        };
        if key.is_empty() {
            return Ok(Err("Keys are 1 to 200 characters.".into()));
        }
        if let Err(reason) = check_put(&full, &value) {
            return Ok(Err(reason));
        }
        state::put(self.store(), &self.env.id, &full, &value).map_err(failed)?;
        Ok(Ok(()))
    }

    fn delete(&mut self, key: String) -> wasmtime::Result<Result<(), String>> {
        self.require(STORAGE)?;
        match self.reader_key(&key) {
            Ok(full) => {
                state::remove(self.store(), &self.env.id, &full).map_err(failed)?;
                Ok(Ok(()))
            }
            Err(reason) => Ok(Err(reason)),
        }
    }

    fn keys(&mut self, prefix: String) -> wasmtime::Result<Result<Vec<String>, String>> {
        self.require(STORAGE)?;
        let Some(own) = self.caller.storage_prefix() else {
            return Ok(Err("This call has no reader, so it has no reader storage.".into()));
        };
        let keys = state::keys(self.store(), &self.env.id, &(own.clone() + &prefix)).map_err(failed)?;
        Ok(Ok(keys
            .into_iter()
            .filter_map(|key| key.strip_prefix(&own).map(str::to_owned))
            .collect()))
    }
}

type Fetched = wasmtime::Result<Result<http::HttpResult, http::HttpError>>;

impl State {
    async fn send(
        &mut self,
        method: Method,
        url: &str,
        headers: Vec<(String, String)>,
        body: Option<(String, String)>,
    ) -> Fetched {
        if !self
            .env
            .granted
            .iter()
            .any(|permission| network_host(permission).is_some())
        {
            return Err(denied(&format!("{NETWORK_PREFIX}*")));
        }
        let allowed = crate::http::allow(
            crate::http::Requester {
                plugin: &self.env.id,
                granted: &self.env.granted,
                loopback_http: self.env.loopback_http,
            },
            method,
            url,
            headers,
            body,
        );
        let request = match allowed {
            Ok(request) => request,
            Err(refused) => return Ok(Err(http::HttpError::Refused(refused.0))),
        };
        let answer = match self.env.services.http.send(request).await {
            Ok(answer) => answer,
            Err(Failure::Timeout) => return Ok(Err(http::HttpError::Timeout)),
            Err(Failure::Failed(reason)) => return Ok(Err(http::HttpError::Failed(reason))),
        };
        if answer.body.len() > crate::http::MAX_BODY {
            return Ok(Err(http::HttpError::Failed(
                "The response is larger than 4 MiB.".into(),
            )));
        }
        let Ok(body) = String::from_utf8(answer.body) else {
            return Ok(Err(http::HttpError::Failed("The response is not text.".into())));
        };
        Ok(Ok(http::HttpResult {
            status: answer.status,
            body,
            headers: answer.headers,
        }))
    }
}

impl http::Host for State {
    async fn get(&mut self, url: String, headers: Vec<(String, String)>) -> Fetched {
        self.send(Method::Get, &url, headers, None).await
    }

    async fn post(
        &mut self,
        url: String,
        body: String,
        content_type: String,
        headers: Vec<(String, String)>,
    ) -> Fetched {
        self.send(Method::Post, &url, headers, Some((body, content_type))).await
    }
}

impl library::Host for State {
    fn book(&mut self, id: String) -> wasmtime::Result<Option<library::BookFacts>> {
        self.require(LIBRARY_READ)?;
        let book = self.env.services.library.book(&self.caller, &id);
        Ok(book.map(|book| library::BookFacts {
            id: book.id,
            title: book.title,
            authors: book.authors,
        }))
    }
}
