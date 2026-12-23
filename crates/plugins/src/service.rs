use std::time::Duration;

use wasmtime::component::Resource;
use wordperch_harness_api::{Failure, Problem};
use wordperch_net::service::{Entered, Incoming, KeyHeader, Message, Request, Service, ServiceError, Session};

use crate::bindings::aloud::wordperch::plugin::service as wit;
use crate::bindings::music::wordperch::plugin::media;
use crate::imports::State;
use crate::manifest::{KeyHeader as Header, KeyUse, SERVICE, ServiceSpec, length};
use crate::state::Record;

pub(crate) const RESERVED: &str = "service.";
pub const ADDRESS: &str = "service.address";
pub const KEY: &str = "service.key";
pub const CERTIFICATE: &str = "service.certificate";
const MOST_OPEN: usize = 8;
const LONGEST_WAIT: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub(crate) struct Access {
    service: Service,
    spec: ServiceSpec,
}

fn service(spec: &ServiceSpec, value: impl Fn(&str) -> Option<String>) -> Result<Service, String> {
    let address = value(ADDRESS).unwrap_or_default();
    let (key, certificate) = (value(KEY), value(CERTIFICATE));
    Service::new(&Entered {
        address: &address,
        key: key.as_deref().filter(|_| spec.key != KeyUse::None),
        header: match spec.key_header {
            Header::Bearer => KeyHeader::Bearer,
            Header::ApiKey => KeyHeader::ApiKey,
        },
        ca: certificate.as_deref(),
    })
    .map_err(|error| error.to_string())
}

impl Access {
    pub(crate) fn new(spec: &ServiceSpec, record: &Record) -> Result<Self, String> {
        Ok(Self {
            service: service(spec, |key| record.setting(key).map(str::to_owned))?,
            spec: spec.clone(),
        })
    }

    pub(crate) fn host(&self) -> String {
        self.service.host()
    }

    pub(crate) async fn connect(&self, path: &str) -> Result<Session, Failure> {
        if !self.spec.allows(path) {
            return Err(Failure::new(
                Problem::NotAllowed,
                "asked for a path its manifest doesn't list",
            ));
        }
        self.service.connect(path).await.map_err(|error| lost(&error))
    }
}

fn lost(error: &ServiceError) -> Failure {
    let problem = match error {
        ServiceError::KeyRejected => Problem::Account,
        ServiceError::Failed(_) | ServiceError::Timeout => Problem::Unavailable,
        ServiceError::Refused(_) => Problem::Failed,
    };
    Failure::new(problem, error.to_string())
}

pub(crate) async fn say(session: &mut Session, message: String) -> Result<(), Failure> {
    session.send(Message::Text(message)).await.map_err(|error| lost(&error))
}

pub(crate) async fn hear(session: &mut Session) -> Result<Option<String>, Failure> {
    match session.next().await.map_err(|error| lost(&error))? {
        Some(Message::Text(text)) => Ok(Some(text)),
        Some(Message::Binary(_)) => Err(Failure::new(Problem::Failed, "sent a message that isn't text")),
        None => Ok(None),
    }
}

pub(crate) fn check(
    spec: &ServiceSpec,
    record: Option<&Record>,
    changes: &[(String, String)],
) -> Result<Vec<(String, String)>, String> {
    let reserved: Vec<(String, String)> = changes
        .iter()
        .filter(|(key, _)| key.starts_with(RESERVED))
        .cloned()
        .collect();
    for (key, value) in &reserved {
        let most = match key.as_str() {
            ADDRESS => 500,
            KEY if spec.key != KeyUse::None => 4000,
            CERTIFICATE => 32_000,
            _ => return Err(format!("Unknown setting '{key}'.")),
        };
        if length(value) > most {
            return Err(format!("'{key}' is limited to {most} characters."));
        }
    }
    let value = |key: &str| {
        let entered = reserved.iter().find(|(k, _)| k == key).map(|(_, value)| value.clone());
        entered.or_else(|| record.and_then(|record| record.setting(key)).map(str::to_owned))
    };
    let moved = reserved
        .iter()
        .any(|(key, new)| key == ADDRESS && record.and_then(|r| r.setting(ADDRESS)).is_some_and(|old| old != new));
    if moved && value(KEY).is_some_and(|key| !key.is_empty()) && !reserved.iter().any(|(key, _)| key == KEY) {
        return Err("Enter the key again for the new address.".into());
    }
    if !reserved.is_empty() && value(ADDRESS).is_some_and(|address| !address.is_empty()) {
        service(spec, value)?;
    }
    Ok(reserved)
}

pub(crate) fn told(error: ServiceError) -> wit::ServiceError {
    match error {
        ServiceError::Refused(reason) => wit::ServiceError::Refused(reason),
        ServiceError::KeyRejected => wit::ServiceError::KeyRejected,
        ServiceError::Failed(reason) => wit::ServiceError::Failed(reason),
        ServiceError::Timeout => wit::ServiceError::Timeout,
    }
}

type Answered<T> = wasmtime::Result<Result<T, wit::ServiceError>>;

impl State {
    fn reach(&self, path: &str) -> wasmtime::Result<Result<Service, wit::ServiceError>> {
        self.require(SERVICE)?;
        let Some(access) = &self.env.service else {
            return Ok(Err(wit::ServiceError::Refused(
                "The owner has not entered the service's address.".into(),
            )));
        };
        if !access.spec.allows(path) {
            return Ok(Err(wit::ServiceError::Refused(format!(
                "The plugin's manifest does not list the path '{}'.",
                path.split('?').next().unwrap_or_default()
            ))));
        }
        if self.open >= MOST_OPEN {
            return Ok(Err(wit::ServiceError::Refused(format!(
                "A plugin has at most {MOST_OPEN} connections open at once."
            ))));
        }
        Ok(Ok(access.service.clone()))
    }
}

impl wit::Host for State {
    async fn send(&mut self, request: wit::Request) -> Answered<Resource<Incoming>> {
        let service = match self.reach(&request.path)? {
            Ok(service) => service,
            Err(refused) => return Ok(Err(refused)),
        };
        let sent = service
            .send(Request {
                method: &request.method,
                path: &request.path,
                content_type: request.content_type.as_deref(),
                body: request.body,
            })
            .await;
        Ok(match sent {
            Ok(incoming) => {
                let held = self.table.push(incoming)?;
                self.open += 1;
                Ok(held)
            }
            Err(error) => Err(told(error)),
        })
    }

    async fn connect(&mut self, path: String) -> Answered<Resource<Session>> {
        let service = match self.reach(&path)? {
            Ok(service) => service,
            Err(refused) => return Ok(Err(refused)),
        };
        Ok(match service.connect(&path).await {
            Ok(session) => {
                let held = self.table.push(session)?;
                self.open += 1;
                Ok(held)
            }
            Err(error) => Err(told(error)),
        })
    }
}

impl media::Host for State {
    async fn open(&mut self, path: String, offset: u64) -> Answered<media::Opened> {
        let service = match self.reach(&path)? {
            Ok(service) => service,
            Err(refused) => return Ok(Err(refused)),
        };
        Ok(match service.media(&path, offset).await {
            Ok(opened) => {
                let incoming = self.table.push(opened.incoming)?;
                self.open += 1;
                Ok(media::Opened {
                    start: opened.start,
                    length: opened.length,
                    incoming,
                })
            }
            Err(error) => Err(told(error)),
        })
    }
}

impl wit::HostIncoming for State {
    fn answer(&mut self, held: Resource<Incoming>) -> wasmtime::Result<wit::Answer> {
        let incoming = self.table.get(&held)?;
        Ok(wit::Answer {
            status: incoming.status(),
            content_type: incoming.content_type().map(str::to_owned),
            retry_after: incoming.retry_after(),
        })
    }

    async fn read(&mut self, held: Resource<Incoming>) -> Answered<Option<Vec<u8>>> {
        Ok(self.table.get_mut(&held)?.read().await.map_err(told))
    }

    fn drop(&mut self, held: Resource<Incoming>) -> wasmtime::Result<()> {
        self.table.delete(held)?;
        self.open = self.open.saturating_sub(1);
        Ok(())
    }
}

impl wit::HostSession for State {
    async fn send(&mut self, held: Resource<Session>, message: wit::Message) -> Answered<()> {
        let message = match message {
            wit::Message::Text(text) => Message::Text(text),
            wit::Message::Binary(bytes) => Message::Binary(bytes),
        };
        Ok(self.table.get_mut(&held)?.send(message).await.map_err(told))
    }

    async fn receive(&mut self, held: Resource<Session>, timeout_ms: u32) -> Answered<Option<wit::Message>> {
        let within = Duration::from_millis(u64::from(timeout_ms)).min(LONGEST_WAIT);
        let received = self.table.get_mut(&held)?.receive(within).await;
        Ok(received
            .map(|message| {
                message.map(|message| match message {
                    Message::Text(text) => wit::Message::Text(text),
                    Message::Binary(bytes) => wit::Message::Binary(bytes),
                })
            })
            .map_err(told))
    }

    fn drop(&mut self, held: Resource<Session>) -> wasmtime::Result<()> {
        self.table.delete(held)?;
        self.open = self.open.saturating_sub(1);
        Ok(())
    }
}
