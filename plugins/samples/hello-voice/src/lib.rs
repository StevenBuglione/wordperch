mod speech;
mod timed;

use wordperch_plugin::{Contributions, Plugin, Reading, SpeechFailure, SpeechRequest, Voice, settings};

#[derive(Default)]
struct HelloVoice;

fn setting(key: &str) -> Option<String> {
    settings::get(key).filter(|value| !value.trim().is_empty())
}

impl Plugin for HelloVoice {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }

    fn voices(&self) -> Result<Vec<Voice>, SpeechFailure> {
        speech::voices(setting("voices").as_deref())
    }

    fn speak(&self, request: SpeechRequest) -> Result<Box<dyn Reading>, SpeechFailure> {
        let model = setting("model").unwrap_or_else(|| speech::MODEL.to_owned());
        if setting("timed").as_deref() == Some("true") {
            return timed::speak(&model, &request);
        }
        Ok(Box::new(speech::speak(&model, &request)?))
    }
}

wordperch_plugin::export!(HelloVoice, word_times);

#[cfg(test)]
mod tests {
    use wordperch_plugin::service::ServiceError;
    use wordperch_plugin::test_host::{ServiceAnswer, ServiceSent, TestHost};
    use wordperch_plugin::{Audio, SpeechFailure, SpeechRequest, Word};

    use super::HelloVoice;
    use super::speech::{SPEECH, VOICES};
    use super::timed::TIMED;

    fn host() -> TestHost<HelloVoice> {
        TestHost::new(include_str!("../plugin.json"))
    }

    fn passage() -> SpeechRequest {
        SpeechRequest {
            text: "Mara left the key beside the river.".into(),
            voice: "alto".into(),
            language: None,
            speed_percent: 125,
        }
    }

    #[test]
    fn a_passage_is_read_in_parts_as_the_service_sends_them() {
        let host = host().with_service_answer(ServiceAnswer::post(SPEECH, 200, "audio/mpeg", &[b"one", b"two"]));
        let read = host.speak(passage()).expect("audio");
        assert_eq!(read, (Audio::Mp3, vec![b"one".to_vec(), b"two".to_vec()]));
        let sent = host.service_sent();
        let [ServiceSent::Request { body, .. }] = sent.as_slice() else {
            unreachable!("one request, not {sent:?}")
        };
        let body: serde_json::Value = serde_json::from_slice(body).expect("JSON");
        assert_eq!(body["model"], "tts-1");
        assert_eq!(body["input"], "Mara left the key beside the river.");
        assert_eq!(body["speed"], 1.25);
    }

    fn timed(parts: &[&[u8]]) -> TestHost<HelloVoice> {
        let voices = ServiceAnswer::get(VOICES, 200, "application/json", &[br#"{"voices":["alto"]}"#]);
        host()
            .with_setting("timed", "true")
            .with_service_answer(voices)
            .with_service_answer(ServiceAnswer::post(TIMED, 200, "application/x-ndjson", parts))
    }

    fn told() -> TestHost<HelloVoice> {
        timed(&[
            br#"{"audio":"b25l","words":[{"word":"Mara","fromMs":0,"toMs":240},{"word":"left","fromMs":240,"toMs":4"#,
            b"80}]}\n{\"audio\":\"dHdv\",\"words\":[{\"word\":\"tea\",\"fromMs\":480,\"toMs\":500},",
            b"{\"word\":\"KEY\",\"fromMs\":600,\"toMs\":900}]}\n",
        ])
    }

    wordperch_plugin::reading_aloud_contract!(told, word_times);

    #[test]
    fn a_service_with_word_times_tells_them_with_its_audio() {
        assert_eq!(
            told().speak(passage()),
            Ok((Audio::Mp3, vec![b"one".to_vec(), b"two".to_vec()]))
        );
        let word = |start, end, from_ms, to_ms| Word {
            start,
            end,
            from_ms,
            to_ms,
        };
        let expected = vec![word(0, 4, 0, 240), word(5, 9, 240, 480), word(14, 17, 600, 900)];
        assert_eq!(told().word_times(passage()), Ok(Some(expected)));
    }

    #[test]
    fn a_reading_without_times_says_so() {
        let plain = ServiceAnswer::post(TIMED, 200, "audio/mpeg", &[b"one"]);
        let host = host().with_setting("timed", "true").with_service_answer(plain);
        assert_eq!(host.word_times(passage()), Ok(None));
        let host = super::tests::host().with_service_answer(ServiceAnswer::post(SPEECH, 200, "audio/mpeg", &[b"one"]));
        assert_eq!(host.word_times(passage()), Ok(None));
    }

    #[test]
    fn a_line_that_is_cut_off_or_unreadable_is_a_failure() {
        for parts in [
            [br#"{"audio":"b25l","words":["#.as_slice()].as_slice(),
            &[b"not a line\n"],
            &[b"{\"audio\":\"%\"}\n"],
        ] {
            let read = timed(parts).speak(passage());
            assert!(matches!(read, Err(SpeechFailure::Failed(_))), "{read:?}");
        }
    }

    #[test]
    fn each_refusal_says_what_the_reader_can_do_about_it() {
        for (status, body, failure) in [
            (401, "{}", SpeechFailure::KeyRejected),
            (402, "{}", SpeechFailure::OutOfCredit),
            (429, "{}", SpeechFailure::Busy(Some(7))),
            (
                429,
                r#"{"error":{"code":"insufficient_quota"}}"#,
                SpeechFailure::OutOfCredit,
            ),
            (
                400,
                r#"{"error":{"code":"voice_not_found"}}"#,
                SpeechFailure::UnknownVoice,
            ),
            (
                400,
                r#"{"error":{"code":"content_policy_violation"}}"#,
                SpeechFailure::TextRefused,
            ),
            (503, "", SpeechFailure::Unavailable),
        ] {
            let answer = ServiceAnswer::post(SPEECH, status, "application/json", &[body.as_bytes()]).retry_after(7);
            assert_eq!(
                host().with_service_answer(answer).speak(passage()),
                Err(failure),
                "{status}"
            );
        }
    }

    #[test]
    fn an_answer_that_is_not_audio_is_never_played() {
        let page = ServiceAnswer::post(SPEECH, 200, "text/html", &[b"<html>"]);
        let refused = host().with_service_answer(page).speak(passage());
        assert!(matches!(refused, Err(SpeechFailure::Failed(_))), "{refused:?}");
    }

    #[test]
    fn a_connection_that_ends_early_is_a_failure() {
        let cut = ServiceAnswer::post(SPEECH, 200, "audio/mpeg", &[b"one"]).then_fails(ServiceError::Timeout);
        assert_eq!(
            host().with_service_answer(cut).speak(passage()),
            Err(SpeechFailure::Unavailable)
        );
    }

    #[test]
    fn voices_come_from_the_service_or_from_the_owner() {
        let listed = br#"{"voices":["alto",{"id":"v2","name":"Tenor","language":"en"}]}"#;
        let named = |host: TestHost<HelloVoice>| {
            let voices = host.voices().expect("voices");
            voices
                .into_iter()
                .map(|voice| (voice.id, voice.name))
                .collect::<Vec<_>>()
        };
        let pair = |id: &str, name: &str| (id.to_owned(), name.to_owned());
        assert_eq!(
            named(host().with_service_answer(ServiceAnswer::get(VOICES, 200, "application/json", &[listed]))),
            [pair("alto", "alto"), pair("v2", "Tenor")]
        );
        let missing = ServiceAnswer::get(VOICES, 404, "application/json", &[b"{}"]);
        assert_eq!(
            named(host().with_service_answer(missing).with_setting("voices", "nova, echo")),
            [pair("nova", "nova"), pair("echo", "echo")]
        );
    }
}
