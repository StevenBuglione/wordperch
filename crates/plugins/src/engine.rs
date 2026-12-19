use std::time::Duration;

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

const EPOCH: Duration = Duration::from_millis(10);

pub(crate) fn tick(engine: &Engine, name: &str) {
    let weak = engine.weak();
    drop(std::thread::Builder::new().name(name.to_owned()).spawn(move || {
        while let Some(engine) = weak.upgrade() {
            engine.increment_epoch();
            drop(engine);
            #[expect(
                clippy::disallowed_methods,
                reason = "the epoch clock runs on a thread of its own, never on a runtime worker"
            )]
            std::thread::sleep(EPOCH);
        }
    }));
}
