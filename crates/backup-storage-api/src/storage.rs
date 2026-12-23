use std::fmt::Debug;
use std::pin::Pin;

use bytes::Bytes;

pub const FOLDER: &str = "wordperch-backups/";
pub const PART: usize = 8 * 1024 * 1024;
pub const MOST_PARTS: u32 = 10_000;
pub const MOST_LISTED: u32 = 1000;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    #[error("The storage refused the key, or the key may not write, read and delete there.")]
    KeyRefused,
    #[error("The storage is full.")]
    NoSpace,
    #[error("The storage doesn't have that file.")]
    NotFound,
    #[error("The storage is busy.")]
    Busy(Option<u32>),
    #[error("The storage didn't answer.")]
    Unreachable,
    #[error("{0}")]
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub name: String,
    pub size: u64,
    pub changed: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    pub files: Vec<Stored>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    pub name: String,
    pub id: String,
}

pub type Pending<'a, T> = Pin<Box<dyn Future<Output = Result<T, Failure>> + Send + 'a>>;

pub trait Storage: Debug + Send + Sync {
    fn store<'a>(&'a self, name: &'a str, bytes: Bytes) -> Pending<'a, ()>;
    fn begin<'a>(&'a self, name: &'a str) -> Pending<'a, String>;
    fn add<'a>(&'a self, upload: &'a Upload, part: u32, bytes: Bytes) -> Pending<'a, String>;
    fn finish<'a>(&'a self, upload: &'a Upload, receipts: &'a [String]) -> Pending<'a, ()>;
    fn give_up<'a>(&'a self, upload: &'a Upload) -> Pending<'a, ()>;
    fn unfinished<'a>(&'a self, prefix: &'a str) -> Pending<'a, Vec<Upload>>;
    fn read<'a>(&'a self, name: &'a str, offset: u64, length: u64) -> Pending<'a, Bytes>;
    fn list<'a>(&'a self, prefix: &'a str, after: Option<&'a str>, limit: u32) -> Pending<'a, Page>;
    fn delete<'a>(&'a self, name: &'a str) -> Pending<'a, ()>;
}

#[derive(Clone, PartialEq, Eq)]
pub struct Place {
    pub address: String,
    pub bucket: String,
    pub region: String,
    pub key_id: String,
    pub secret: String,
}

impl Debug for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Place")
            .field("address", &self.address)
            .field("bucket", &self.bucket)
            .field("region", &self.region)
            .finish_non_exhaustive()
    }
}
