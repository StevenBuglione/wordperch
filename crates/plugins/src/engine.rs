use std::time::Duration;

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

pub fn ticking() -> wasmtime::Result<Engine> {
    let engine = engine()?;
    tick(&engine);
    Ok(engine)
}

const EPOCH: Duration = Duration::from_millis(10);

fn tick(engine: &Engine) {
    let weak = engine.weak();
    drop(
        std::thread::Builder::new()
            .name("plugin-epoch".to_owned())
            .spawn(move || {
                while let Some(engine) = weak.upgrade() {
                    engine.increment_epoch();
                    drop(engine);
                    #[expect(
                        clippy::disallowed_methods,
                        reason = "the epoch clock runs on a thread of its own, never on a runtime worker"
                    )]
                    std::thread::sleep(EPOCH);
                }
            }),
    );
}
