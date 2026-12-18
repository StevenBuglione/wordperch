//! The one wasmtime configuration every plugin runs under (#269).
//!
//! Components are compiled from their bytes with [`Component::new`] when a plugin is installed and when the server
//! starts. There is no precompiled cache: loading one needs `Component::deserialize`, which is `unsafe` because it
//! trusts the bytes to be wasmtime's own output, and the workspace denies unsafe code.

use wasmtime::component::Component;
use wasmtime::{Config, Engine};

/// The engine settings: the component model, epoch interruption (a deadline per call, ticked by the host) and fuel (a
/// CPU cap that host sleeps don't spend). Calls are async, so a guest yields to tokio at each epoch tick.
#[must_use]
pub fn config() -> Config {
    let mut config = Config::new();
    config
        .wasm_component_model(true)
        .epoch_interruption(true)
        .consume_fuel(true);
    config
}

/// An engine with [`config`].
pub fn engine() -> wasmtime::Result<Engine> {
    Engine::new(&config())
}

/// Compiles and validates a component from its bytes.
pub fn compile(engine: &Engine, bytes: &[u8]) -> wasmtime::Result<Component> {
    Component::new(engine, bytes)
}
