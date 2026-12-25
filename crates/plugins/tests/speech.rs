#![expect(clippy::expect_used, reason = "a bench that cannot start fails the test")]

mod common;

use std::sync::Arc;

use common::Lab;
use wordperch_plugins::{SERVICE_ADDRESS, SERVICE_KEY};
use wordperch_speech_api::contract::{Bench, KEY};
use wordperch_speech_api::{speech_contract, speech_times_contract};
use wordperch_testkit::speech::SpeechService;

async fn bench_of(package: &str, more: &[(&str, &str)]) -> (Bench, Lab) {
    let service = SpeechService::start().await.expect("a speech service");
    let lab = Lab::new(|_| {});
    let sample = format!("{}/../../plugins/{package}", env!("CARGO_MANIFEST_DIR"));
    let package = std::fs::read(sample).expect("the sample");
    let info = lab.host.install(package.into()).await.expect("installed");
    let mut settings = vec![
        (SERVICE_ADDRESS.to_owned(), service.address().to_owned()),
        (SERVICE_KEY.to_owned(), KEY.to_owned()),
    ];
    settings.extend(more.iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())));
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

async fn bench() -> (Bench, Lab) {
    bench_of("samples/hello-voice/hello-voice.wasm", &[]).await
}

speech_contract!(bench);

mod with_word_times {
    use super::{Bench, Lab, bench_of, speech_contract, speech_times_contract};

    async fn bench() -> (Bench, Lab) {
        bench_of("samples/hello-voice/hello-voice.wasm", &[("timed", "true")]).await
    }

    speech_contract!(bench);
    speech_times_contract!(bench);
}

mod built_with_api_2_2 {
    use super::{Bench, Lab, bench_of, speech_contract};

    async fn bench() -> (Bench, Lab) {
        bench_of("../crates/plugins/tests/earlier/hello-voice-2.2.wasm", &[]).await
    }

    speech_contract!(bench);

    #[tokio::test]
    async fn it_has_no_word_times() {
        let (bench, _held) = bench().await;
        assert!(!bench.speaker.word_times());
    }
}
