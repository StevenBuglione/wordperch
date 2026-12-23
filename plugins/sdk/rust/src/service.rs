use std::time::Duration;

#[cfg(target_arch = "wasm32")]
use crate::bindings::wordperch::plugin::service as host;
use crate::bindings::wordperch::plugin::service::Request;
pub use crate::bindings::wordperch::plugin::service::{Answer, Message, ServiceError};
#[cfg(not(target_arch = "wasm32"))]
use crate::test_host::service as host;

#[derive(Debug)]
pub struct Incoming(pub(crate) host::Incoming);

#[derive(Debug)]
pub struct Session(host::Session);

pub fn get(path: &str) -> Result<Incoming, ServiceError> {
    send("GET", path, None, Vec::new())
}

pub fn post(path: &str, content_type: &str, body: Vec<u8>) -> Result<Incoming, ServiceError> {
    send("POST", path, Some(content_type.to_owned()), body)
}

pub fn post_json(path: &str, body: &impl serde::Serialize) -> Result<Incoming, ServiceError> {
    let body = serde_json::to_vec(body).map_err(|error| ServiceError::Refused(error.to_string()))?;
    post(path, "application/json", body)
}

fn send(method: &str, path: &str, content_type: Option<String>, body: Vec<u8>) -> Result<Incoming, ServiceError> {
    host::send(&Request {
        method: method.to_owned(),
        path: path.to_owned(),
        content_type,
        body,
    })
    .map(Incoming)
}

pub fn connect(path: &str) -> Result<Session, ServiceError> {
    host::connect(path).map(Session)
}

impl Incoming {
    pub fn answer(&self) -> Answer {
        self.0.answer()
    }

    pub fn read(&mut self) -> Result<Option<Vec<u8>>, ServiceError> {
        self.0.read()
    }

    pub fn all(&mut self, limit: usize) -> Result<Vec<u8>, ServiceError> {
        let mut whole = Vec::new();
        while let Some(part) = self.read()? {
            if whole.len() + part.len() > limit {
                return Err(ServiceError::Failed(format!(
                    "The answer is larger than {limit} bytes."
                )));
            }
            whole.extend_from_slice(&part);
        }
        Ok(whole)
    }

    pub fn json<T: serde::de::DeserializeOwned>(&mut self, limit: usize) -> Result<T, ServiceError> {
        let whole = self.all(limit)?;
        serde_json::from_slice(&whole)
            .map_err(|error| ServiceError::Failed(format!("The answer isn't the JSON expected: {error}")))
    }
}

impl Session {
    pub fn send(&mut self, message: &Message) -> Result<(), ServiceError> {
        self.0.send(message)
    }

    pub fn receive(&mut self, within: Duration) -> Result<Option<Message>, ServiceError> {
        self.0.receive(u32::try_from(within.as_millis()).unwrap_or(u32::MAX))
    }
}
