#[cfg(target_arch = "wasm32")]
use bindings::wordperch::plugin::storage_service as host;

use crate::plugin::Exports;
use crate::service::ServiceError;
#[cfg(not(target_arch = "wasm32"))]
use crate::test_host::backups as host;

#[doc(hidden)]
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
pub mod bindings {
    wit_bindgen::generate!({
        world: "backup-storage-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::backup_storage::bindings",
        additional_derives: [PartialEq, Eq],
        with: { "wordperch:plugin/service@2.0.0": crate::bindings::wordperch::plugin::service },
    });
}

use bindings::exports::wordperch::plugin::backup_storage as exports;
use bindings::wordperch::plugin::storage_service as wire;

pub use exports::{Page, StorageFailure, Stored, Upload};
pub use wire::{Answer, Method, Request};

pub const PART: u64 = 8 * 1024 * 1024;
pub const LONGEST_NAME: usize = 512;

#[derive(Debug)]
pub struct Content<'a>(pub(crate) &'a host::Content);

#[derive(Debug)]
pub struct Receiver<'a>(pub(crate) &'a host::Receiver);

impl Content<'_> {
    pub fn size(&self) -> u64 {
        self.0.size()
    }
}

impl Receiver<'_> {
    pub fn size(&self) -> u64 {
        self.0.size()
    }
}

pub trait BackupStorage {
    fn store(&self, name: &str, content: &Content<'_>) -> Result<(), StorageFailure>;
    fn begin(&self, name: &str) -> Result<String, StorageFailure>;
    fn add(&self, name: &str, upload: &str, part: u32, content: &Content<'_>) -> Result<String, StorageFailure>;
    fn finish(&self, name: &str, upload: &str, receipts: &[String]) -> Result<(), StorageFailure>;
    fn give_up(&self, name: &str, upload: &str) -> Result<(), StorageFailure>;
    fn unfinished(&self, prefix: &str) -> Result<Vec<Upload>, StorageFailure>;
    fn read(&self, name: &str, offset: u64, length: u64, into: &Receiver<'_>) -> Result<(), StorageFailure>;
    fn list(&self, prefix: &str, after: Option<&str>, limit: u32) -> Result<Page, StorageFailure>;
    fn delete(&self, name: &str) -> Result<(), StorageFailure>;
}

impl Request {
    pub fn new(method: Method, name: &str) -> Self {
        Self {
            method,
            name: name.to_owned(),
            query: Vec::new(),
            content_type: None,
            range: None,
        }
    }

    #[must_use]
    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.query.push((name.to_owned(), value.to_owned()));
        self
    }

    #[must_use]
    pub fn from(mut self, offset: u64, length: u64) -> Self {
        self.range = Some((offset, length));
        self
    }

    #[must_use]
    pub fn typed(mut self, content_type: &str) -> Self {
        self.content_type = Some(content_type.to_owned());
        self
    }

    pub fn send(&self, body: &[u8]) -> Result<Answer, ServiceError> {
        host::send(self, body)
    }

    pub fn send_content(&self, content: &Content<'_>) -> Result<Answer, ServiceError> {
        host::send_content(self, content.0)
    }

    pub fn receive(&self, into: &Receiver<'_>) -> Result<Answer, ServiceError> {
        host::receive(self, into.0)
    }
}

impl Answer {
    pub const fn accepted(&self) -> bool {
        matches!(self.status, 200..=299)
    }
}

impl StorageFailure {
    pub const fn from_status(status: u16, retry_after: Option<u32>) -> Option<Self> {
        match status {
            200..=299 => None,
            401 | 403 => Some(Self::KeyRefused),
            404 | 410 => Some(Self::NotFound),
            507 => Some(Self::NoSpace),
            429 | 503 => Some(Self::Busy(retry_after)),
            500..=599 => Some(Self::Unreachable),
            _ => Some(Self::Failed(String::new())),
        }
    }
}

impl From<ServiceError> for StorageFailure {
    fn from(error: ServiceError) -> Self {
        match error {
            ServiceError::KeyRejected => Self::KeyRefused,
            ServiceError::Timeout | ServiceError::Failed(_) => Self::Unreachable,
            ServiceError::Refused(reason) => Self::Failed(reason),
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn content(held: &wire::Content) -> Content<'_> {
    Content(held)
}

#[cfg(target_arch = "wasm32")]
fn receiver(held: &wire::Receiver) -> Receiver<'_> {
    Receiver(held)
}

#[cfg(not(target_arch = "wasm32"))]
fn content(_: &wire::Content) -> Content<'static> {
    crate::test_host::fail("a component's content exists only in a component".into())
}

#[cfg(not(target_arch = "wasm32"))]
fn receiver(_: &wire::Receiver) -> Receiver<'static> {
    crate::test_host::fail("a component's receiver exists only in a component".into())
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: BackupStorage,
{
    fn put(name: String, held: &wire::Content) -> Result<(), StorageFailure> {
        T::with(|plugin| plugin.store(&name, &content(held)))
    }

    fn begin(name: String) -> Result<String, StorageFailure> {
        T::with(|plugin| plugin.begin(&name))
    }

    fn add(name: String, upload: String, part: u32, held: &wire::Content) -> Result<String, StorageFailure> {
        T::with(|plugin| plugin.add(&name, &upload, part, &content(held)))
    }

    fn finish(name: String, upload: String, receipts: Vec<String>) -> Result<(), StorageFailure> {
        T::with(|plugin| plugin.finish(&name, &upload, &receipts))
    }

    fn give_up(name: String, upload: String) -> Result<(), StorageFailure> {
        T::with(|plugin| plugin.give_up(&name, &upload))
    }

    fn unfinished(prefix: String) -> Result<Vec<Upload>, StorageFailure> {
        T::with(|plugin| plugin.unfinished(&prefix))
    }

    fn read(name: String, offset: u64, length: u64, into: &wire::Receiver) -> Result<(), StorageFailure> {
        T::with(|plugin| plugin.read(&name, offset, length, &receiver(into)))
    }

    fn files(prefix: String, after: Option<String>, limit: u32) -> Result<Page, StorageFailure> {
        T::with(|plugin| plugin.list(&prefix, after.as_deref(), limit))
    }

    fn delete(name: String) -> Result<(), StorageFailure> {
        T::with(|plugin| plugin.delete(&name))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
