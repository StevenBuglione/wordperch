use std::cell::RefCell;

use crate::bindings::exports::wordperch::plugin::speech as exports;
use crate::plugin::{Exports, Plugin};
use crate::service::ServiceError;

pub use exports::{Audio, Request as SpeechRequest, SpeechFailure, Voice};

pub const MOST_TEXT: usize = 4000;

pub trait Reading {
    fn audio(&self) -> Audio;
    fn next(&mut self) -> Result<Option<Vec<u8>>, SpeechFailure>;
}

#[doc(hidden)]
pub struct Spoken(RefCell<Box<dyn Reading>>);

impl std::fmt::Debug for Spoken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Spoken").finish_non_exhaustive()
    }
}

impl exports::GuestReading for Spoken {
    fn audio(&self) -> Audio {
        self.0.borrow().audio()
    }

    fn next(&self) -> Result<Option<Vec<u8>>, SpeechFailure> {
        self.0.borrow_mut().next()
    }
}

impl<T: Exports> exports::Guest for T {
    type Reading = Spoken;

    fn voices() -> Result<Vec<Voice>, SpeechFailure> {
        T::with(Plugin::voices)
    }

    fn speak(request: SpeechRequest) -> Result<exports::Reading, SpeechFailure> {
        T::with(|plugin| plugin.speak(request)).map(|reading| exports::Reading::new(Spoken(RefCell::new(reading))))
    }
}

impl SpeechFailure {
    pub const fn from_status(status: u16, retry_after: Option<u32>) -> Option<Self> {
        match status {
            200..=299 => None,
            401 | 403 => Some(Self::KeyRejected),
            402 => Some(Self::OutOfCredit),
            429 => Some(Self::Busy(retry_after)),
            500..=599 => Some(Self::Unavailable),
            _ => Some(Self::Failed(String::new())),
        }
    }
}

impl From<ServiceError> for SpeechFailure {
    fn from(error: ServiceError) -> Self {
        match error {
            ServiceError::KeyRejected => Self::KeyRejected,
            ServiceError::Timeout => Self::Unavailable,
            ServiceError::Refused(reason) | ServiceError::Failed(reason) => Self::Failed(reason),
        }
    }
}
