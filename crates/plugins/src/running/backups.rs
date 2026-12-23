use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use wasmtime::component::Resource;
use wasmtime::{Engine, Store};
use wordperch_backup_storage_api::{Failure, MOST_LISTED, MOST_PARTS, Page, Pending, Storage, Stored, Upload};
use wordperch_net::service::storage::{Asked, MAX_CONTENT, Storage as Service, Told, Verb, valid_name};

use super::{Limits, arm, classify, describe};
use crate::bindings::WordperchPluginPre;
use crate::bindings::backup_storage::BackupStorageHost;
use crate::bindings::backup_storage::exports::wordperch::plugin::backup_storage::StorageFailure;
use crate::bindings::backup_storage::wordperch::plugin::storage_service as wit;
use crate::imports::{Caller, Env, State};
use crate::manifest::{BACKUP_FOLDER, SERVICE, Turn};
use crate::service::told as refusal;

const MOST_SENT: usize = 1024 * 1024;
const LONGEST: Duration = Duration::from_mins(12);
const LONGEST_MARK: usize = 4096;
const LONGEST_REASON: usize = 200;

#[derive(Debug)]
pub struct Content(Bytes);

#[derive(Debug)]
pub struct Receiver {
    most: u64,
    taken: Vec<u8>,
}

#[derive(Debug, Clone)]
pub(crate) struct Turned {
    storage: Arc<Service>,
    turn: Turn,
    about: String,
}

pub(crate) struct Keeps {
    pub(crate) env: Arc<Env>,
    pub(crate) engine: Engine,
    pub(crate) pre: WordperchPluginPre<State>,
    pub(crate) limits: Limits,
    pub(crate) storage: Arc<Service>,
}

#[derive(Clone)]
pub struct PluginStorage(Arc<Keeps>);

impl fmt::Debug for PluginStorage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PluginStorage")
            .field("plugin", &self.0.env.id)
            .field("storage", &self.0.storage)
            .finish_non_exhaustive()
    }
}

struct Held {
    store: Store<State>,
    guest: BackupStorageHost,
}

fn short(reason: &str) -> String {
    reason.trim().chars().take(LONGEST_REASON).collect()
}

fn told(failure: StorageFailure) -> Failure {
    match failure {
        StorageFailure::KeyRefused => Failure::KeyRefused,
        StorageFailure::NoSpace => Failure::NoSpace,
        StorageFailure::NotFound => Failure::NotFound,
        StorageFailure::Busy(wait) => Failure::Busy(wait),
        StorageFailure::Unreachable => Failure::Unreachable,
        StorageFailure::Failed(reason) => Failure::Failed(short(&reason)),
    }
}

fn broken(error: &wasmtime::Error) -> Failure {
    Failure::Failed(short(&describe(&classify(error))))
}

fn mark(text: String) -> Result<String, Failure> {
    let plain = !text.is_empty() && text.len() <= LONGEST_MARK && !text.contains(char::is_control);
    plain
        .then_some(text)
        .ok_or_else(|| Failure::Failed("The storage's answer couldn't be read.".to_owned()))
}

macro_rules! ask {
    ($held:expr, $call:ident $(, $argument:expr)*) => {{
        let answer = $held
            .guest
            .wordperch_plugin_backup_storage()
            .$call(&mut $held.store $(, $argument)*);
        match tokio::time::timeout(LONGEST, answer).await {
            Ok(Ok(answer)) => answer.map_err(told),
            Ok(Err(error)) => Err(broken(&error)),
            Err(_) => Err(Failure::Unreachable),
        }
    }};
}

impl PluginStorage {
    pub(crate) fn new(keeps: Keeps) -> Self {
        Self(Arc::new(keeps))
    }

    async fn hold(&self, turn: Turn, about: &str) -> Result<Held, Failure> {
        let named = match turn {
            Turn::List | Turn::Unfinished => valid_name(about.trim_end_matches('/')),
            Turn::Store | Turn::Begin | Turn::Add | Turn::Finish | Turn::GiveUp | Turn::Read | Turn::Delete => {
                valid_name(about)
            }
        };
        if !named || !about.starts_with(BACKUP_FOLDER) {
            return Err(Failure::Failed("That isn't a name a backup file can have.".to_owned()));
        }
        let keeps = &self.0;
        let mut store = super::new_store(&keeps.engine, &keeps.env, &Caller::Plugin, keeps.limits);
        store.data_mut().backups = Some(Turned {
            storage: Arc::clone(&keeps.storage),
            turn,
            about: about.to_owned(),
        });
        let guest = tokio::time::timeout(super::CALL_TIMEOUT, async {
            let instance = keeps.pre.instance_pre().instantiate_async(&mut store).await?;
            BackupStorageHost::new(&mut store, &instance)
        })
        .await
        .map_err(|_| Failure::Unreachable)?
        .map_err(|error| broken(&error))?;
        arm(&mut store, LONGEST, keeps.limits.fuel);
        Ok(Held { store, guest })
    }

    async fn holding(&self, turn: Turn, about: &str, bytes: Bytes) -> Result<(Held, Resource<Content>), Failure> {
        let mut held = self.hold(turn, about).await?;
        let content = held.store.data_mut().table.push(Content(bytes));
        let content = content.map_err(|error| broken(&error.into()))?;
        Ok((held, content))
    }
}

fn listed(files: Vec<Stored>, prefix: &str, limit: u32) -> Result<Vec<Stored>, Failure> {
    let most = usize::try_from(limit).unwrap_or(usize::MAX);
    let right = files.len() <= most
        && files
            .iter()
            .all(|file| file.name.starts_with(prefix) && file.name.len() <= LONGEST_MARK);
    right
        .then_some(files)
        .ok_or_else(|| Failure::Failed("The storage listed files WordPerch didn't ask about.".to_owned()))
}

impl Storage for PluginStorage {
    fn store<'a>(&'a self, name: &'a str, bytes: Bytes) -> Pending<'a, ()> {
        Box::pin(async move {
            let (mut held, content) = self.holding(Turn::Store, name, bytes).await?;
            ask!(held, call_put, name, content)
        })
    }

    fn begin<'a>(&'a self, name: &'a str) -> Pending<'a, String> {
        Box::pin(async move {
            let mut held = self.hold(Turn::Begin, name).await?;
            ask!(held, call_begin, name).and_then(mark)
        })
    }

    fn add<'a>(&'a self, upload: &'a Upload, part: u32, bytes: Bytes) -> Pending<'a, String> {
        Box::pin(async move {
            if !(1..=MOST_PARTS).contains(&part) {
                return Err(Failure::Failed("The backup has too many parts.".to_owned()));
            }
            let (mut held, content) = self.holding(Turn::Add, &upload.name, bytes).await?;
            ask!(held, call_add, &upload.name, &upload.id, part, content).and_then(mark)
        })
    }

    fn finish<'a>(&'a self, upload: &'a Upload, receipts: &'a [String]) -> Pending<'a, ()> {
        Box::pin(async move {
            let mut held = self.hold(Turn::Finish, &upload.name).await?;
            ask!(held, call_finish, &upload.name, &upload.id, receipts)
        })
    }

    fn give_up<'a>(&'a self, upload: &'a Upload) -> Pending<'a, ()> {
        Box::pin(async move {
            let mut held = self.hold(Turn::GiveUp, &upload.name).await?;
            ask!(held, call_give_up, &upload.name, &upload.id)
        })
    }

    fn unfinished<'a>(&'a self, prefix: &'a str) -> Pending<'a, Vec<Upload>> {
        Box::pin(async move {
            let mut held = self.hold(Turn::Unfinished, prefix).await?;
            let found = ask!(held, call_unfinished, prefix)?;
            let own = found.into_iter().filter(|open| open.name.starts_with(prefix));
            Ok(own
                .map(|open| Upload {
                    name: open.name,
                    id: open.id,
                })
                .collect())
        })
    }

    fn read<'a>(&'a self, name: &'a str, offset: u64, length: u64) -> Pending<'a, Bytes> {
        Box::pin(async move {
            if usize::try_from(length).is_ok_and(|length| length > MAX_CONTENT) {
                return Err(Failure::Failed("A part of a backup is limited to 16 MiB.".to_owned()));
            }
            let mut held = self.hold(Turn::Read, name).await?;
            let taken = Vec::new();
            let pushed = held.store.data_mut().table.push(Receiver { most: length, taken });
            let into = pushed.map_err(|error| broken(&error.into()))?;
            let mine = Resource::<Receiver>::new_own(into.rep());
            ask!(held, call_read, name, offset, length, into)?;
            let filled = held.store.data_mut().table.delete(mine);
            let filled = filled.map_err(|error| broken(&error.into()))?;
            Ok(filled.taken.into())
        })
    }

    fn list<'a>(&'a self, prefix: &'a str, after: Option<&'a str>, limit: u32) -> Pending<'a, Page> {
        Box::pin(async move {
            let limit = limit.clamp(1, MOST_LISTED);
            let mut held = self.hold(Turn::List, prefix).await?;
            let page = ask!(held, call_files, prefix, after, limit)?;
            let files = page.files.into_iter().map(|file| Stored {
                name: file.name,
                size: file.size,
                changed: file.changed,
            });
            Ok(Page {
                files: listed(files.collect(), prefix, limit)?,
                next: page.next.map(mark).transpose()?,
            })
        })
    }

    fn delete<'a>(&'a self, name: &'a str) -> Pending<'a, ()> {
        Box::pin(async move {
            let mut held = self.hold(Turn::Delete, name).await?;
            ask!(held, call_delete, name)
        })
    }
}

type Answered = wasmtime::Result<Result<wit::Answer, wit::ServiceError>>;

const fn verb(method: wit::Method) -> (Verb, &'static str) {
    match method {
        wit::Method::Get => (Verb::Get, "GET"),
        wit::Method::Head => (Verb::Head, "HEAD"),
        wit::Method::Put => (Verb::Put, "PUT"),
        wit::Method::Post => (Verb::Post, "POST"),
        wit::Method::Delete => (Verb::Delete, "DELETE"),
    }
}

fn answer(told: Told) -> wit::Answer {
    wit::Answer {
        status: told.status,
        tag: told.tag,
        code: told.code,
        retry_after: told.retry_after,
        body: told.body,
    }
}

impl State {
    fn turned(&self, request: &wit::Request) -> wasmtime::Result<Result<Arc<Service>, wit::ServiceError>> {
        self.require(SERVICE)?;
        let refused = |reason: &str| Ok(Err(wit::ServiceError::Refused(reason.to_owned())));
        let Some(turned) = &self.backups else {
            return refused("WordPerch isn't asking about a backup file.");
        };
        match turned.turn.allows(&turned.about, verb(request.method).1, &request.name) {
            Ok(()) => Ok(Ok(Arc::clone(&turned.storage))),
            Err(reason) => refused(reason),
        }
    }
}

async fn pass(storage: Arc<Service>, request: wit::Request, body: Bytes, most: Option<usize>) -> Answered {
    let asked = Asked {
        verb: verb(request.method).0,
        name: &request.name,
        query: &request.query,
        content_type: request.content_type.as_deref(),
        range: request.range,
        body,
    };
    let told = match most {
        Some(most) => storage.fetch(asked, most).await,
        None => storage.send(asked).await,
    };
    Ok(told.map(answer).map_err(refusal))
}

impl wit::HostContent for State {
    fn size(&mut self, content: Resource<Content>) -> wasmtime::Result<u64> {
        Ok(u64::try_from(self.table.get(&content)?.0.len())?)
    }

    fn drop(&mut self, content: Resource<Content>) -> wasmtime::Result<()> {
        self.table.delete(content)?;
        Ok(())
    }
}

impl wit::HostReceiver for State {
    fn size(&mut self, into: Resource<Receiver>) -> wasmtime::Result<u64> {
        Ok(self.table.get(&into)?.most)
    }

    fn drop(&mut self, into: Resource<Receiver>) -> wasmtime::Result<()> {
        self.table.delete(into)?;
        Ok(())
    }
}

impl wit::Host for State {
    async fn send(&mut self, request: wit::Request, body: Vec<u8>) -> Answered {
        if body.len() > MOST_SENT {
            return Ok(Err(wit::ServiceError::Refused("Requests are limited to 1 MiB.".into())));
        }
        match self.turned(&request)? {
            Ok(storage) => pass(storage, request, body.into(), None).await,
            Err(refused) => Ok(Err(refused)),
        }
    }

    async fn send_content(&mut self, request: wit::Request, content: Resource<Content>) -> Answered {
        let bytes = self.table.get(&content)?.0.clone();
        match self.turned(&request)? {
            Ok(storage) => pass(storage, request, bytes, None).await,
            Err(refused) => Ok(Err(refused)),
        }
    }

    async fn receive(&mut self, request: wit::Request, into: Resource<Receiver>) -> Answered {
        let most = usize::try_from(self.table.get(&into)?.most)?;
        let mut answer = match self.turned(&request)? {
            Ok(storage) => pass(storage, request, Bytes::new(), Some(most)).await?,
            Err(refused) => Err(refused),
        };
        if let Ok(answer) = &mut answer {
            self.table.get_mut(&into)?.taken = std::mem::take(&mut answer.body);
        }
        Ok(answer)
    }
}
