use wasmtime::component::Component;
use wasmtime::{Config, Engine};

#[must_use]
pub fn config() -> Config {
    let mut config = Config::new();
    config
        .wasm_component_model(true)
        .epoch_interruption(true)
        .consume_fuel(true);
    config
}

pub fn engine() -> wasmtime::Result<Engine> {
    Engine::new(&config())
}

pub fn compile(engine: &Engine, bytes: &[u8]) -> wasmtime::Result<Component> {
    Component::new(engine, bytes)
}
