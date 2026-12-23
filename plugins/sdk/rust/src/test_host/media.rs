use super::service::{Incoming, part};
use crate::service::ServiceError;

pub(crate) struct Opened {
    pub(crate) start: u64,
    pub(crate) length: Option<u64>,
    pub(crate) incoming: Incoming,
}

pub(crate) fn open(path: &str, from: u64) -> Result<Opened, ServiceError> {
    part(path, from).map(|(start, length, incoming)| Opened {
        start,
        length,
        incoming,
    })
}
