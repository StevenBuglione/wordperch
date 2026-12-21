#![expect(clippy::expect_used, reason = "a bench that cannot start fails the test")]

mod common;

use std::sync::Arc;

use common::Lab;
use wordperch_plugins::{SERVICE_ADDRESS, SERVICE_KEY};
use wordperch_speech_api::contract::{Bench, KEY};
use wordperch_speech_api::speech_contract;
use wordperch_testkit::speech::SpeechService;

async fn bench() -> (Bench, Lab) {
    let service = SpeechService::start().await.expect("a speech service");
    let lab = Lab::new(|_| {});
    let sample = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/samples/hello-voice/hello-voice.wasm"
    );
    let package = std::fs::read(sample).expect("the sample");
    let info = lab.host.install(package.into()).await.expect("installed");
    let settings = [
        (SERVICE_ADDRESS.to_owned(), service.address().to_owned()),
        (SERVICE_KEY.to_owned(), KEY.to_owned()),
    ];
    lab.host.configure(&info.id, &settings).await.expect("configured");
    let asked = ["text:read".to_owned(), "network:service".to_owned()];
    let info = lab.host.approve(&info.id, &asked).await.expect("approved");
    let speaker = lab
        .host
        .plugin(&info.id)
        .and_then(|running| running.aloud())
        .expect("a running plugin that reads aloud");
    let bench = Bench {
        speaker: Arc::new(speaker),
        service: Arc::new(service),
    };
    (bench, lab)
}

speech_contract!(bench);
