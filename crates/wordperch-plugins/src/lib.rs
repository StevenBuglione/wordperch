//! The WebAssembly plugin host: wasmtime components, WIT contracts, registries, signatures, views and hooks.
//!
//! Slice 0 of M9 (#269) holds the generated bindings of the plugin API, `plugins/wit` (`wordperch:plugin@2.0.0`), and
//! the engine settings every later part shares. Slice 3 adds package [`signing`] and the owner's [`registry`]s, built
//! dark: no route reaches them yet. Nothing here loads a plugin from the plugins folder yet.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod bindings;
pub mod engine;
pub mod registry;
pub mod signing;
