use std::cell::RefCell;

use super::service::ServiceFault;
use super::{TestHost, current, fail};
use crate::Plugin;
use crate::backup_storage::{
    Answer, BackupStorage, Content as Given, Method, Page, Receiver as Wanted, Request, StorageFailure, Upload,
};
use crate::manifest::Turn;
use crate::service::ServiceError;

const MOST_SENT: usize = 1024 * 1024;

#[derive(Debug)]
pub(crate) struct Content(Vec<u8>);

#[derive(Debug)]
pub(crate) struct Receiver {
    most: u64,
    taken: RefCell<Vec<u8>>,
}

impl Content {
    pub(crate) fn size(&self) -> u64 {
        u64::try_from(self.0.len()).unwrap_or(u64::MAX)
    }
}

impl Receiver {
    pub(crate) const fn size(&self) -> u64 {
        self.most
    }
}

pub trait StandIn {
    fn answer(&mut self, request: &Request, body: &[u8]) -> Answer;
}

#[derive(Default)]
pub(super) struct Backups {
    service: Option<Box<dyn StandIn>>,
    turn: Option<(Turn, String)>,
}

const fn method(method: Method) -> &'static str {
    match method {
        Method::Get => "GET",
        Method::Head => "HEAD",
        Method::Put => "PUT",
        Method::Post => "POST",
        Method::Delete => "DELETE",
    }
}

fn exchange(request: &Request, body: &[u8]) -> Result<Answer, ServiceError> {
    current(|state| {
        let Some((turn, about)) = &state.backups.turn else {
            fail("storage-service works only while WordPerch asks about a file".into())
        };
        turn.allows(about, method(request.method), &request.name)
            .map_err(|reason| ServiceError::Refused(reason.to_owned()))?;
        if request
            .query
            .iter()
            .any(|(name, _)| name.to_ascii_lowercase().starts_with("x-amz-"))
        {
            return Err(ServiceError::Refused("WordPerch signs requests itself.".into()));
        }
        match &state.service.fault {
            Some(ServiceFault::Cut | ServiceFault::Unreachable) => {
                return Err(ServiceError::Failed("The service can't be reached.".into()));
            }
            Some(ServiceFault::Status {
                status,
                retry_after,
                body,
            }) => {
                return Ok(Answer {
                    status: *status,
                    tag: None,
                    code: (!body.is_empty()).then(|| body.clone()),
                    retry_after: *retry_after,
                    body: Vec::new(),
                });
            }
            None => {}
        }
        let service = state
            .backups
            .service
            .as_mut()
            .unwrap_or_else(|| fail("give the test host a stand-in with with_storage_service".into()));
        let mut answer = service.answer(request, body);
        if !answer.accepted() {
            answer.body.clear();
        }
        Ok(answer)
    })
}

pub(crate) fn send(request: &Request, body: &[u8]) -> Result<Answer, ServiceError> {
    if body.len() > MOST_SENT {
        return Err(ServiceError::Refused("Requests are limited to 1 MiB.".into()));
    }
    exchange(request, body)
}

pub(crate) fn send_content(request: &Request, content: &Content) -> Result<Answer, ServiceError> {
    exchange(request, &content.0)
}

pub(crate) fn receive(request: &Request, into: &Receiver) -> Result<Answer, ServiceError> {
    let mut answer = exchange(request, &[])?;
    let body = std::mem::take(&mut answer.body);
    if u64::try_from(body.len()).unwrap_or(u64::MAX) > into.most {
        return Err(ServiceError::Failed("The storage service sent too much.".into()));
    }
    if answer.accepted() {
        *into.taken.borrow_mut() = body;
    }
    Ok(answer)
}

pub struct Keeper<'a, P>(&'a TestHost<P>);

impl<P> std::fmt::Debug for Keeper<'_, P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Keeper").finish_non_exhaustive()
    }
}

impl<P: Plugin + BackupStorage + Default> TestHost<P> {
    #[must_use]
    pub fn with_storage_service(self, service: impl StandIn + 'static) -> Self {
        self.state.borrow_mut().backups.service = Some(Box::new(service));
        self
    }

    pub const fn backups(&self) -> Keeper<'_, P> {
        Keeper(self)
    }
}

impl<P: Plugin + BackupStorage + Default> Keeper<'_, P> {
    fn on<R>(&self, turn: Turn, about: &str, call: impl FnOnce(&P) -> R) -> R {
        self.0.restart();
        self.0.state.borrow_mut().backups.turn = Some((turn, about.to_owned()));
        let answer = self.0.on(None, |plugin, _| call(plugin));
        self.0.state.borrow_mut().backups.turn = None;
        answer
    }

    pub fn store(&self, name: &str, bytes: &[u8]) -> Result<(), StorageFailure> {
        let held = Content(bytes.to_vec());
        self.on(Turn::Store, name, |plugin| plugin.store(name, &Given(&held)))
    }

    pub fn begin(&self, name: &str) -> Result<String, StorageFailure> {
        self.on(Turn::Begin, name, |plugin| plugin.begin(name))
    }

    pub fn add(&self, name: &str, upload: &str, part: u32, bytes: &[u8]) -> Result<String, StorageFailure> {
        let held = Content(bytes.to_vec());
        self.on(Turn::Add, name, |plugin| plugin.add(name, upload, part, &Given(&held)))
    }

    pub fn finish(&self, name: &str, upload: &str, receipts: &[String]) -> Result<(), StorageFailure> {
        self.on(Turn::Finish, name, |plugin| plugin.finish(name, upload, receipts))
    }

    pub fn give_up(&self, name: &str, upload: &str) -> Result<(), StorageFailure> {
        self.on(Turn::GiveUp, name, |plugin| plugin.give_up(name, upload))
    }

    pub fn unfinished(&self, prefix: &str) -> Result<Vec<Upload>, StorageFailure> {
        self.on(Turn::Unfinished, prefix, |plugin| plugin.unfinished(prefix))
    }

    pub fn read(&self, name: &str, offset: u64, length: u64) -> Result<Vec<u8>, StorageFailure> {
        let into = Receiver {
            most: length,
            taken: RefCell::default(),
        };
        self.on(Turn::Read, name, |plugin| {
            plugin.read(name, offset, length, &Wanted(&into))
        })?;
        Ok(into.taken.into_inner())
    }

    pub fn list(&self, prefix: &str, after: Option<&str>, limit: u32) -> Result<Page, StorageFailure> {
        self.on(Turn::List, prefix, |plugin| plugin.list(prefix, after, limit))
    }

    pub fn delete(&self, name: &str) -> Result<(), StorageFailure> {
        self.on(Turn::Delete, name, |plugin| plugin.delete(name))
    }
}
