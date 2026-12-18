//! The WebAssembly plugin host: wasmtime components, WIT contracts, registries, signatures, views and hooks.
//!
//! Plugins are WebAssembly components of the `wordperch:plugin@2.0.0` world (`plugins/wit`, the source of truth). The
//! [`Host`] keeps the plugins folder and the running set in line with the owner's decisions; each running plugin has an
//! instance per caller under fuel, deadline and memory limits ([`running`]); the imports each plugin reaches check its
//! grants ([`imports`], [`http`]). Plugin state lives in the tables Kotlin's host writes ([`state`]), so either server
//! reads the other's rows. Package [`signing`] and the owner's [`registry`]s (slice 3) install through the host. The
//! host is also the [`hooks`] seam readers' automations deliver through (slice 7c), and [`view`] checks the trees its
//! views answer with. The front door builds it and serves the plugin routes over it (slice 6) unless
//! `WORDPERCH_RUST_PLUGINS=off`, the rollback (M9 slice 10, #269).

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod bindings;
pub mod contributions;
pub mod engine;
pub mod hooks;
pub mod host;
pub mod http;
pub mod imports;
pub mod library_provider;
pub mod manifest;
pub mod package;
pub mod registry;
pub mod running;
pub mod signing;
pub mod state;
pub mod view;

pub use host::{Host, HostError, Options};
pub use imports::{BookFacts, Caller, Library, NoLibrary, Services};
pub use package::{InvalidPlugin, Package};
pub use running::{CALL_TIMEOUT, CallError, LOOKUP_TIMEOUT, Limits, RENDER_TIMEOUT, Running};
