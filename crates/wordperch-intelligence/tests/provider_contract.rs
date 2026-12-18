//! The provider contract (#96, #269; Kotlin `ProviderContractsTest`, `CodexProviderContractTest`,
//! `OpenCodeProviderContractTest`) on the server's providers, each on its stand-ins: the fake engine for the
//! programs, and a stand-in OpenRouter on the loopback. No program runs and no real host or account is reached; every
//! code, key and token is synthetic and built from pieces.
//!
//! OpenRouter's own in-process run isn't a subject: Rust never sends a reader's task from the server itself (#157,
//! `providers::router`), so it runs the contract through OpenCode, which holds OpenRouter's key, checks and record.

#![allow(clippy::unwrap_used, reason = "tests stop at the first failure")]

mod support {
    pub(crate) mod keys;
    pub(crate) mod router;
}

mod contract {
    pub(crate) mod claude;
    pub(crate) mod codex;
    pub(crate) mod common;
    pub(crate) mod opencode;
}

mod claude {
    wordperch_testkit::provider_contract!(crate::contract::claude::open);
}

mod codex {
    wordperch_testkit::provider_contract!(crate::contract::codex::open);
}

mod opencode {
    wordperch_testkit::provider_contract!(crate::contract::opencode::open);
}
