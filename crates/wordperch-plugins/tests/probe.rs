//! The probe fixture end to end (#269, R3 and R4): a component built with wit-bindgen 0.57 from `plugins/wit` loads in
//! this crate's wasmtime 51 through the generated bindings, with no precompiled cache and no unsafe code, and records,
//! options, lists, tuples, enums and results cross the boundary both ways.
#![allow(clippy::expect_used)]

use std::path::PathBuf;

use sha2::{Digest, Sha256};
use wasmtime::component::{HasSelf, Linker};
use wasmtime::{Engine, Store};
use wordperch_plugins::bindings::WordperchPlugin;
use wordperch_plugins::bindings::exports::wordperch::plugin::endpoints::{Request, Response};
use wordperch_plugins::bindings::wordperch::plugin::types::{Access, Caller, Method};
use wordperch_plugins::bindings::wordperch::plugin::{clock, log, types};
use wordperch_plugins::engine;

/// The host state of one test instance: what the plugin logged, and the clock it reads.
#[derive(Default)]
struct Probe {
    logged: Vec<String>,
}

impl types::Host for Probe {}

impl log::Host for Probe {
    // The bindings make every host import `async`; these stand-ins answer at once.
    fn info(&mut self, message: String) -> impl Future<Output = wasmtime::Result<()>> {
        self.logged.push(format!("info {message}"));
        std::future::ready(Ok(()))
    }

    fn warn(&mut self, message: String) -> impl Future<Output = wasmtime::Result<()>> {
        self.logged.push(format!("warn {message}"));
        std::future::ready(Ok(()))
    }
}

impl clock::Host for Probe {
    fn now_seconds(&mut self) -> impl Future<Output = wasmtime::Result<i64>> {
        std::future::ready(Ok(1_766_000_000))
    }
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/fixtures")
}

/// The committed component, after checking it against the digest `plugins/fixtures/build` recorded.
fn probe_bytes() -> Vec<u8> {
    let bytes = std::fs::read(fixtures().join("probe/probe.wasm")).expect("the probe fixture");
    let sums = std::fs::read_to_string(fixtures().join("SHA256SUMS")).expect("SHA256SUMS");
    let recorded = sums
        .lines()
        .find(|line| line.ends_with("  probe/probe.wasm"))
        .expect("the probe's digest");
    let digest: String = Sha256::digest(&bytes)
        .iter()
        .fold(String::new(), |hex, b| hex + &format!("{b:02x}"));
    assert_eq!(
        &recorded[..64],
        digest,
        "probe.wasm differs from SHA256SUMS; rebuild with plugins/fixtures/build"
    );
    bytes
}

async fn start(engine: &Engine) -> (Store<Probe>, WordperchPlugin) {
    let component = engine::compile(engine, &probe_bytes()).expect("the probe compiles");
    let mut linker = Linker::<Probe>::new(engine);
    types::add_to_linker::<_, HasSelf<Probe>>(&mut linker, |state| state).expect("types");
    log::add_to_linker::<_, HasSelf<Probe>>(&mut linker, |state| state).expect("log");
    clock::add_to_linker::<_, HasSelf<Probe>>(&mut linker, |state| state).expect("clock");
    let mut store = Store::new(engine, Probe::default());
    store.set_fuel(1_000_000_000).expect("fuel");
    store.set_epoch_deadline(1_000);
    let plugin = WordperchPlugin::instantiate_async(&mut store, &component, &linker)
        .await
        .expect("the probe instantiates");
    (store, plugin)
}

fn ping(caller: Caller, name: Option<&str>, loud: bool) -> Request {
    Request {
        method: Method::Get,
        path: "ping/{name}".into(),
        caller,
        path_parameters: name.map_or_else(Vec::new, |name| vec![("name".into(), name.into())]),
        query: vec![("loud".into(), vec!["false".into(), loud.to_string()])],
        body: None,
    }
}

#[tokio::test]
async fn a_wit_bindgen_component_starts_and_answers_in_wasmtime() {
    let engine = engine::engine().expect("engine");
    let (mut store, plugin) = start(&engine).await;
    let contributions = plugin
        .wordperch_plugin_plugin()
        .call_start(&mut store)
        .await
        .expect("no trap")
        .expect("started");
    assert_eq!(contributions.endpoints.len(), 1);
    let endpoint = &contributions.endpoints[0];
    assert_eq!(
        (endpoint.method, endpoint.path.as_str(), endpoint.access),
        (Method::Get, "ping/{name}", Access::Reader)
    );
    assert!(contributions.views.is_empty() && contributions.hooks.is_empty() && contributions.schedules.is_empty());
    assert_eq!(store.data().logged, ["info probe started"]);

    let endpoints = plugin.wordperch_plugin_endpoints();
    let reader = Caller {
        role: Access::Reader,
        reader_id: Some("5eef0000-0000-4000-8000-00000000000a".into()),
    };
    let Response { status, body } = endpoints
        .call_handle(&mut store, &ping(reader, Some("wren \"quoted\""), true))
        .await
        .expect("no trap")
        .expect("ok");
    assert_eq!(status, 200);
    assert_eq!(
        body.as_deref(),
        Some(r#"{"pong":"WREN \"QUOTED\"","caller":"5eef0000-0000-4000-8000-00000000000a","at":1766000000}"#)
    );
    let owner = Caller {
        role: Access::Owner,
        reader_id: None,
    };
    let answer = endpoints
        .call_handle(&mut store, &ping(owner.clone(), Some("wren"), false))
        .await
        .expect("no trap");
    assert_eq!(
        answer.expect("ok").body.as_deref(),
        Some(r#"{"pong":"wren","caller":"owner","at":1766000000}"#)
    );
    let refused = endpoints
        .call_handle(&mut store, &ping(owner, None, false))
        .await
        .expect("no trap");
    assert_eq!(refused.expect_err("a plugin error"), "no name");
    assert!(store.get_fuel().expect("fuel") < 1_000_000_000, "calls spend fuel");
}

#[test]
fn the_probe_imports_only_the_plugin_api_it_uses() {
    let engine = engine::engine().expect("engine");
    let component = engine::compile(&engine, &probe_bytes()).expect("the probe compiles");
    let ty = component.component_type();
    let imports: Vec<String> = ty.imports(&engine).map(|(name, _)| name.to_owned()).collect();
    assert_eq!(
        imports,
        [
            "wordperch:plugin/log@2.0.0",
            "wordperch:plugin/clock@2.0.0",
            "wordperch:plugin/types@2.0.0"
        ]
    );
    let exports: Vec<String> = ty.exports(&engine).map(|(name, _)| name.to_owned()).collect();
    assert_eq!(
        exports,
        [
            "wordperch:plugin/plugin@2.0.0",
            "wordperch:plugin/endpoints@2.0.0",
            "wordperch:plugin/views@2.0.0",
            "wordperch:plugin/hooks@2.0.0",
            "wordperch:plugin/metadata@2.0.0",
            "wordperch:plugin/assistants@2.0.0",
            "wordperch:plugin/schedules@2.0.0",
        ]
    );
}
