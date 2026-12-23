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
    whole_only: bool,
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
            whole_only: false,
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
    pub fn only_from_the_start(mut self) -> Self {
        self.whole_only = true;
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceFault {
    Status {
        status: u16,
        retry_after: Option<u32>,
        body: String,
    },
    Cut,
    Unreachable,
}

#[derive(Debug, Default)]
pub(super) struct Recordings {
    pub(super) answers: Vec<ServiceAnswer>,
    pub(super) sessions: Vec<ServiceSession>,
    pub(super) sent: Vec<ServiceSent>,
    pub(super) fault: Option<ServiceFault>,
}

fn unreachable_service() -> ServiceError {
    ServiceError::Failed("The service can't be reached.".to_owned())
}

fn ended_early() -> ServiceError {
    ServiceError::Failed("The connection ended early.".to_owned())
}

fn faulty(fault: &ServiceFault) -> Option<Result<Incoming, ServiceError>> {
    match fault {
        ServiceFault::Cut => None,
        ServiceFault::Unreachable => Some(Err(unreachable_service())),
        ServiceFault::Status { status: 401 | 403, .. } => Some(Err(ServiceError::KeyRejected)),
        ServiceFault::Status {
            status,
            retry_after,
            body,
        } => Some(Ok(Incoming {
            answer: Answer {
                status: *status,
                content_type: Some("text/html".to_owned()),
                retry_after: *retry_after,
            },
            parts: RefCell::new(VecDeque::from([body.clone().into_bytes()])),
            ending: None,
        })),
    }
}

#[derive(Debug)]
pub(crate) struct Incoming {
    answer: Answer,
    parts: RefCell<VecDeque<Vec<u8>>>,
    ending: Option<ServiceError>,
}

#[derive(Debug)]
pub(crate) struct Session {
    messages: RefCell<VecDeque<Message>>,
    ending: Option<ServiceError>,
}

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
        if let Some(answer) = state.service.fault.as_ref().and_then(faulty) {
            return answer;
        }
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
            ending: match state.service.fault {
                Some(ServiceFault::Cut) => Some(ended_early()),
                _ => recorded.ending.clone(),
            },
        })
    })
}

pub(super) fn part(path: &str, from: u64) -> Result<(u64, Option<u64>, Incoming), ServiceError> {
    let request = Request {
        method: "GET".to_owned(),
        path: path.to_owned(),
        content_type: None,
        body: Vec::new(),
    };
    let incoming = send(&request)?;
    let whole_only = current(|state| {
        let mut answers = state.service.answers.iter();
        answers.any(|one| one.method == "GET" && one.path == path && one.whole_only)
    });
    if incoming.answer.status != 200 {
        return Ok((0, None, incoming));
    }
    let whole = incoming.parts.take().into_iter().flatten().collect::<Vec<u8>>();
    let length = u64::try_from(whole.len()).unwrap_or(u64::MAX);
    let start = if whole_only { 0 } else { from.min(length) };
    let rest = whole
        .get(usize::try_from(start).unwrap_or(usize::MAX)..)
        .unwrap_or_default();
    let parts = rest.chunks(LARGEST_PART).map(<[u8]>::to_vec).collect();
    let status = match (start, start == length) {
        (0, _) => 200,
        (_, true) => 416,
        (_, false) => 206,
    };
    let incoming = Incoming {
        answer: Answer {
            status,
            ..incoming.answer
        },
        parts: RefCell::new(parts),
        ending: incoming.ending,
    };
    Ok((start, Some(length), incoming))
}

pub(crate) fn connect(path: &str) -> Result<Session, ServiceError> {
    current(|state| {
        allowed(state, path)?;
        state.service.sent.push(ServiceSent::Connected(path.to_owned()));
        match &state.service.fault {
            None | Some(ServiceFault::Cut) => {}
            Some(ServiceFault::Status { status: 401 | 403, .. }) => return Err(ServiceError::KeyRejected),
            Some(ServiceFault::Status { .. } | ServiceFault::Unreachable) => return Err(unreachable_service()),
        }
        let recorded = state
            .service
            .sessions
            .iter()
            .find(|one| one.path == path)
            .unwrap_or_else(|| fail(format!("no recorded service session for {path}")));
        let cut = state.service.fault == Some(ServiceFault::Cut);
        Ok(Session {
            messages: RefCell::new(recorded.messages.iter().cloned().collect()),
            ending: cut.then(ended_early),
        })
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

    pub(crate) fn receive(&self, _timeout_ms: u32) -> Result<Option<Message>, ServiceError> {
        match (self.messages.borrow_mut().pop_front(), &self.ending) {
            (Some(message), _) => Ok(Some(message)),
            (None, Some(error)) => Err(error.clone()),
            (None, None) => Ok(None),
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        super::if_current(|state| state.service.sent.push(ServiceSent::Closed));
    }
}
