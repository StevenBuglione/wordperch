//! Wire types for the WordPerch HTTP API and the OpenAPI document generated from them.
//!
//! The types in [`types`] and the operations in [`operations`] are the source of the contract:
//! `cargo xtask contract` writes `contracts/v2/setup.openapi.json` from [`openapi`], and the Dart client
//! is generated from that file. Nothing here does IO.

// The Wire derive names `::wordperch_api`, which this crate is too.
extern crate self as wordperch_api;

pub mod contract;
pub mod operations;
pub mod types;
pub mod wire;

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

/// The OpenAPI document of the whole API.
#[must_use]
pub fn openapi() -> wire::Value {
    contract::document(&operations::paths(), &operations::websockets(), types::register_all)
}
