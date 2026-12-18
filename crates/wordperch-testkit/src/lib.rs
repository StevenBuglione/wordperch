//! Test support: sealed test homes, temporary installations and stand-ins for Kavita, AI providers and Apple's
//! push service.

// The testkit stays out of workspace-hack (`.config/hakari.toml`), so rmcp's client never reaches the server's crates.

pub mod apns;
pub mod engine;
pub mod library;
pub mod mcp;
#[cfg(feature = "provider-contract")]
pub mod provider;
pub mod registry;
pub mod seal;
