use std::cell::RefCell;
use std::collections::VecDeque;

use super::{State, current, fail};
use crate::bindings::wordperch::plugin::service::{Answer, Message, Request, ServiceError};
use crate::manifest::SERVICE;

const MOST_SENT: usize = 1024 * 1024;
const LARGEST_PART: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceAnswer {
    method: &'static str,
    path: String,
    answer: Result<(Answer, Vec<Vec<u8>>), ServiceError>,
    ending: Option<ServiceError>,
}

impl ServiceAnswer {
    fn new(method: &'static str, path: &str, status: u16, content_type: &str, parts: &[&[u8]]) -> Self {
        let answer = Answer {
            status,
            content_type: Some(content_type.to_owned()),
            retry_after: None,
        };
        Self {
            method,
            path: path.to_owned(),
            answer: Ok((answer, parts.iter().map(|part| part.to_vec()).collect())),
            ending: None,
        }
    }

    pub fn get(path: &str, status: u16, content_type: &str, parts: &[&[u8]]) -> Self {
        Self::new("GET", path, status, content_type, parts)
    }

    pub fn post(path: &str, status: u16, content_type: &str, parts: &[&[u8]]) -> Self {
        Self::new("POST", path, status, content_type, parts)
    }

    #[must_use]
    pub fn retry_after(mut self, seconds: u32) -> Self {
        if let Ok((answer, _)) = &mut self.answer {
            answer.retry_after = Some(seconds);
        }
        self
    }

    #[must_use]
    pub fn then_fails(mut self, error: ServiceError) -> Self {
        self.ending = Some(error);
        self
    }

    #[must_use]
    pub fn fails(mut self, error: ServiceError) -> Self {
        self.answer = Err(error);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceSession {
    path: String,
    messages: Vec<Message>,
}

impl ServiceSession {
    pub fn new(path: &str, messages: Vec<Message>) -> Self {
        Self {
            path: path.to_owned(),
            messages,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceSent {
    Request {
        method: String,
        path: String,
        content_type: Option<String>,
        body: Vec<u8>,
    },
    Connected(String),
    Message(Message),
    Closed,
}

#[derive(Debug, Default)]
pub(super) struct Recordings {
    pub(super) answers: Vec<ServiceAnswer>,
    pub(super) sessions: Vec<ServiceSession>,
    pub(super) sent: Vec<ServiceSent>,
}

#[derive(Debug)]
pub(crate) struct Incoming {
    answer: Answer,
    parts: RefCell<VecDeque<Vec<u8>>>,
    ending: Option<ServiceError>,
}

#[derive(Debug)]
pub(crate) struct Session(RefCell<VecDeque<Message>>);

fn allowed(state: &State, path: &str) -> Result<(), ServiceError> {
    let manifest = state.manifest();
    let service = manifest
        .service
        .as_ref()
        .filter(|_| manifest.asks(SERVICE))
        .unwrap_or_else(|| {
            fail(format!(
                "service: The owner has not granted '{SERVICE}'. The server traps here, which stops the call."
            ))
        });
    if service.allows(path) {
        Ok(())
    } else {
        Err(ServiceError::Refused(format!(
            "The plugin's manifest does not list the path '{}'.",
            path.split('?').next().unwrap_or_default()
        )))
    }
}

pub(crate) fn send(request: &Request) -> Result<Incoming, ServiceError> {
    current(|state| {
        allowed(state, &request.path)?;
        if request.body.len() > MOST_SENT {
            return Err(ServiceError::Refused("Requests are limited to 1 MiB.".into()));
        }
        state.service.sent.push(ServiceSent::Request {
            method: request.method.clone(),
            path: request.path.clone(),
            content_type: request.content_type.clone(),
            body: request.body.clone(),
        });
        let recorded = state
            .service
            .answers
            .iter()
            .find(|one| one.method == request.method && one.path == request.path)
            .unwrap_or_else(|| {
                fail(format!(
                    "no recorded service answer for {} {}",
                    request.method, request.path
                ))
            });
        let (answer, parts) = recorded.answer.clone()?;
        if matches!(answer.status, 401 | 403) {
            return Err(ServiceError::KeyRejected);
        }
        let parts = parts
            .iter()
            .flat_map(|part| part.chunks(LARGEST_PART).map(<[u8]>::to_vec))
            .collect();
        Ok(Incoming {
            answer,
            parts: RefCell::new(parts),
            ending: recorded.ending.clone(),
        })
    })
}

pub(crate) fn connect(path: &str) -> Result<Session, ServiceError> {
    current(|state| {
        allowed(state, path)?;
        state.service.sent.push(ServiceSent::Connected(path.to_owned()));
        let recorded = state
            .service
            .sessions
            .iter()
            .find(|one| one.path == path)
            .unwrap_or_else(|| fail(format!("no recorded service session for {path}")));
        Ok(Session(RefCell::new(recorded.messages.iter().cloned().collect())))
    })
}

impl Incoming {
    pub(crate) fn answer(&self) -> Answer {
        self.answer.clone()
    }

    pub(crate) fn read(&self) -> Result<Option<Vec<u8>>, ServiceError> {
        match (self.parts.borrow_mut().pop_front(), &self.ending) {
            (Some(part), _) => Ok(Some(part)),
            (None, Some(error)) => Err(error.clone()),
            (None, None) => Ok(None),
        }
    }
}

impl Session {
    #[expect(
        clippy::unused_self,
        clippy::unnecessary_wraps,
        reason = "the same shape as the component's session"
    )]
    pub(crate) fn send(&self, message: &Message) -> Result<(), ServiceError> {
        current(|state| state.service.sent.push(ServiceSent::Message(message.clone())));
        Ok(())
    }

    #[expect(clippy::unnecessary_wraps, reason = "the same shape as the component's session")]
    pub(crate) fn receive(&self, _timeout_ms: u32) -> Result<Option<Message>, ServiceError> {
        Ok(self.0.borrow_mut().pop_front())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        super::if_current(|state| state.service.sent.push(ServiceSent::Closed));
    }
}
