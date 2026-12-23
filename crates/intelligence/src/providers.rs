pub mod accounts;
pub mod agreements;
pub mod check;
pub mod claude;
pub mod codex;
pub mod desk;
pub mod formats;
pub mod hosting;
pub mod keys;
pub mod lines;
pub mod opencode;
mod pattern;
pub mod plans;
pub mod plugged;
pub mod questions;
pub mod readers;
pub mod router;
pub mod routes;
mod turn_taking;

pub use wordperch_intelligence_api::providers::task;

pub use task::{Draft, TaskRequest, TaskResult};
pub use wordperch_intelligence_api::providers::Capability;
pub use wordperch_intelligence_api::providers::Failure;
pub use wordperch_intelligence_api::providers::Problem;
pub use wordperch_intelligence_api::providers::code;
pub use wordperch_intelligence_api::providers::{AccountProvider, BoxFuture, Disconnection, SignIn};
pub use wordperch_intelligence_api::providers::{AccountStatus, Surface};
pub use wordperch_intelligence_api::providers::{Declaration, Text};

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
