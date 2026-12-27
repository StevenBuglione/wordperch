use workspace_hack as _;

pub mod accounts;
pub mod agreements;
pub mod check;
pub mod claude;
pub mod codex;
pub mod desk;
pub mod formats;
pub mod harness;
pub mod hosting;
pub mod keys;
pub mod lines;
pub mod opencode;
mod pattern;
pub mod plans;
pub mod plugged;
mod ports;
pub mod questions;
pub mod readers;
pub mod remote;
pub mod router;
pub mod routes;
pub mod settings;
mod turn_taking;
pub mod unresolved;
pub mod wiring;

pub use wordperch_providers_api::task;

pub use task::{Draft, TaskRequest, TaskResult};
pub use wordperch_providers_api::Capability;
pub use wordperch_providers_api::Failure;
pub use wordperch_providers_api::Problem;
pub use wordperch_providers_api::code;
pub use wordperch_providers_api::{AccountProvider, BoxFuture, Disconnection, SignIn};
pub use wordperch_providers_api::{AccountStatus, Surface};
pub use wordperch_providers_api::{Declaration, Text};

#[derive(Debug, Clone, Copy, Default)]
pub struct Providers;

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

pub fn valid_reader(reader: &str) -> bool {
    (1..=128).contains(&reader.len())
        && reader
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
