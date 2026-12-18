//! Sandboxed agent programs (#154, #268): the container engine, the sandbox every container must pass, readers'
//! volumes, recipe images and their updates, the egress proxies and the owner's runtime view. A port of Kotlin's
//! `wordperch.intelligence.sandbox` and the server's agent host.
//!
//! Nothing here starts a host process: every program runs in a container that passed [`sandbox::check`] before it
//! existed and [`sandbox::verify`] after the engine created it. Without a usable rootless engine nothing starts.

pub mod discovery;
pub mod egress;
pub mod engine;
pub mod helpers;
pub mod host;
pub mod images;
pub mod process;
pub mod recipes;
pub mod runs;
pub mod runtime;
pub mod sandbox;
pub mod status;
pub mod supervisor;
pub mod tar;
pub mod updates;

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

/// A refusal whose message is safe to show (Kotlin `SandboxRefused`).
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

/// Why something could not run: a refusal (Kotlin `SandboxRefused`) or an engine that failed or refused a request
/// (Kotlin `EngineFailure`). Both messages are safe to show an operator.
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

/// Lowercase hex, as Kotlin's `"%02x".format` writes it.
pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// The SHA-256 of `bytes` in lowercase hex.
pub fn sha256(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    hex(&sha2::Sha256::digest(bytes))
}

/// Kotlin's `take(n)`: the first `n` UTF-16 units, never splitting a character.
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
