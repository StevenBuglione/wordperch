pub mod bridge;
pub mod cache;
mod debian;
pub mod discovery;
pub mod egress;
pub mod engine;
mod files;
pub mod getting;
pub mod helpers;
pub mod host;
pub mod image_rules;
pub mod images;
pub mod libraries;
pub mod process;
pub mod progress;
pub mod recipes;
pub mod runs;
pub mod runtime;
pub mod sandbox;
pub mod service;
pub mod status;
pub mod supervisor;
pub mod tar;
pub mod updates;
pub mod words;

use std::sync::LazyLock;

use regex::Regex;
use workspace_hack as _;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

impl Refused {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Refused(String),
    Engine(String),
}

impl Error {
    pub fn message(&self) -> &str {
        match self {
            Self::Refused(m) | Self::Engine(m) => m,
        }
    }

    pub fn refused(message: impl Into<String>) -> Self {
        Self::Refused(message.into())
    }

    pub fn engine(message: impl Into<String>) -> Self {
        Self::Engine(message.into())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Error {}

impl From<Refused> for Error {
    fn from(refused: Refused) -> Self {
        Self::Refused(refused.0)
    }
}

pub(crate) fn pattern(source: &str) -> Option<Regex> {
    Regex::new(source).ok()
}

pub(crate) fn matches(pattern: &LazyLock<Option<Regex>>, text: &str) -> bool {
    pattern.as_ref().is_some_and(|p| p.is_match(text))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

pub fn sha256(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    hex(&sha2::Sha256::digest(bytes))
}

pub(crate) fn take(text: &str, n: usize) -> String {
    let mut units = 0;
    let mut out = String::new();
    for c in text.chars() {
        units += c.len_utf16();
        if units > n {
            break;
        }
        out.push(c);
    }
    out
}
