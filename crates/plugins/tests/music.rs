#![expect(clippy::expect_used, reason = "a bench that cannot start fails the test")]

mod common;

use std::sync::Arc;

use common::Lab;
use serde_json::{Value, json};
use wordperch_music_api::contract::Bench;
use wordperch_music_api::{Failure, Source, music_contract};
use wordperch_plugins::package::with_manifest;
use wordperch_plugins::{SERVICE_ADDRESS, SERVICE_KEY};
use wordperch_testkit::music::{KEY, MusicService};

fn package(path: &str) -> Vec<u8> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins");
    std::fs::read(format!("{root}/{path}")).expect("a package")
}

async fn installed(lab: &Lab, package: Vec<u8>, address: &str) -> String {
    let info = lab.host.install(package.into()).await.expect("installed");
    let settings = [
        (SERVICE_ADDRESS.to_owned(), address.to_owned()),
        (SERVICE_KEY.to_owned(), KEY.to_owned()),
    ];
    lab.host.configure(&info.id, &settings).await.expect("configured");
    let asked = ["network:service".to_owned()];
    lab.host.approve(&info.id, &asked).await.expect("approved").id
}

fn listening(lab: &Lab, id: &str) -> Option<Arc<dyn Source>> {
    let source = lab.host.plugin(id)?.music("mara")?;
    Some(Arc::new(source))
}

async fn bench_of(package: Vec<u8>) -> (Bench, Lab) {
    let service = MusicService::start().await.expect("a music service");
    let lab = Lab::new(|_| {});
    let id = installed(&lab, package, service.address()).await;
    let bench = Bench {
        source: listening(&lab, &id).expect("a running plugin that plays music"),
        provider: Arc::new(service),
    };
    (bench, lab)
}

fn sample(name: &str) -> Vec<u8> {
    package(&format!("samples/{name}/{name}.wasm"))
}

fn declaring(name: &str, lines: &Value) -> Vec<u8> {
    let mut manifest: Value =
        serde_json::from_slice(&package(&format!("samples/{name}/plugin.json"))).expect("a manifest");
    let music = manifest.get_mut("music").and_then(Value::as_object_mut);
    let lines = lines.as_object().expect("an object").clone();
    music.expect("a music section").extend(lines);
    with_manifest(&sample(name), &manifest.to_string())
}

macro_rules! contract_for {
    ($($name:ident: $package:expr,)*) => {
        $(
            async fn $name() -> (Bench, Lab) {
                bench_of($package).await
            }

            mod $name {
                use super::{Bench, Lab, music_contract};

                async fn bench() -> (Bench, Lab) {
                    super::$name().await
                }

                music_contract!(bench);
            }
        )*
    };
}

fn remote(capabilities: &[&str], controls: &[&str]) -> Vec<u8> {
    let controls: Vec<&str> = ["PLAY", "PAUSE"].iter().chain(controls).copied().collect();
    declaring(
        "hello-remote",
        &json!({"capabilities": capabilities, "controls": controls}),
    )
}

contract_for! {
    streaming_alone: sample("hello-music"),
    all_four: sample("hello-remote"),
    play_and_pause_alone: remote(&[], &[]),
    every_control_alone: remote(&[], &["NEXT", "PREVIOUS", "SEEK", "VOLUME", "REPEAT", "SHUFFLE"]),
    artwork_alone: remote(&["ARTWORK"], &[]),
    metadata_alone: remote(&["METADATA"], &[]),
    destinations_alone: remote(&["DESTINATIONS"], &[]),
    one_from_a_later_kit: remote(&["METADATA", "LYRICS"], &["CROSSFADE"]),
}

#[tokio::test]
async fn a_capability_the_component_does_not_have_is_refused_at_install() {
    let lab = Lab::new(|_| {});
    for (name, lines, missing) in [
        ("hello-music", json!({"capabilities": ["ARTWORK"]}), "music-artwork"),
        (
            "hello-music",
            json!({"plays": ["STREAMS", "CONTROLS"], "controls": ["PLAY", "PAUSE"]}),
            "music-control",
        ),
        (
            "hello-remote",
            json!({"plays": ["STREAMS", "CONTROLS"]}),
            "music-stream",
        ),
    ] {
        let changed = declaring(name, &lines);
        let refused = lab.host.install(changed.into()).await.expect_err("refused");
        let refused = refused.to_string();
        assert!(
            refused.contains(&format!("does not export wordperch:plugin/{missing}@2.0.0")),
            "{refused}"
        );
    }
}

#[tokio::test]
async fn a_plugin_that_could_learn_what_is_read_is_refused_at_install() {
    let lab = Lab::new(|_| {});
    for permission in ["library:read", "text:read", "events:chapter.completed"] {
        let mut manifest: Value =
            serde_json::from_slice(&package("samples/hello-music/plugin.json")).expect("a manifest");
        let asked = manifest.get_mut("permissions").and_then(Value::as_array_mut);
        asked.expect("permissions").push(json!(permission));
        let changed = with_manifest(&sample("hello-music"), &manifest.to_string());
        let refused = lab.host.install(changed.into()).await.expect_err("refused").to_string();
        assert!(
            refused.contains("it never learns what is read"),
            "{permission}: {refused}"
        );
    }
}

#[test]
fn the_host_tells_a_music_plugin_only_what_to_list_and_play() {
    let wit = String::from_utf8(package("wit/plugin.wit")).expect("text");
    let mut told = Vec::new();
    for part in wit.split("\ninterface ").filter(|part| part.starts_with("music")) {
        let part = part.split("\n}").next().unwrap_or_default();
        assert!(!part.contains("use types."), "a caller or a book: {part}");
        for call in part.lines().filter(|line| line.contains(": func(")) {
            let inputs = call.split("func(").nth(1).and_then(|rest| rest.split(')').next());
            let inputs = inputs.unwrap_or_default().split(", ").filter(|one| !one.is_empty());
            told.extend(inputs.map(str::to_owned));
        }
    }
    told.sort_unstable();
    told.dedup();
    let expected = [
        "command: command",
        "cursor: option<string>",
        "destination: option<string>",
        "id: string",
        "ids: list<string>",
        "limit: u32",
        "offset: u64",
        "size: u32",
        "track: string",
        "view: view",
    ];
    assert_eq!(
        told, expected,
        "say in background-music.md why a plugin needs to be told more"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn turning_the_plugin_off_ends_what_is_playing() {
    let (bench, lab) = bench_of(sample("hello-music")).await;
    let mut audio = bench.source.open("tracks/tide", 0).await.expect("a track");
    audio.next().await.expect("a part").expect("audio");
    lab.host.set_enabled("hello-music", false).await.expect("turned off");
    assert_eq!(audio.next().await, Err(Failure::Unreachable));
    assert_eq!(bench.source.find("tracks/tide").await, Err(Failure::Unreachable));
    assert!(listening(&lab, "hello-music").is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plugin_streams_a_limited_number_of_songs_at_once() {
    let (bench, _lab) = bench_of(sample("hello-music")).await;
    let mut open = Vec::new();
    while open.len() <= 100 {
        match bench.source.open("tracks/tide", 0).await {
            Ok(audio) => open.push(audio),
            Err(failure) => {
                assert_eq!((failure, open.len()), (Failure::Busy(None), 16));
                return;
            }
        }
    }
    panic!("no limit");
}
