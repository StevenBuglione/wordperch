use wordperch_core::utf16;

use super::super::declaration::SPEECH;
use super::super::{BoxFuture, Failure};
use super::{
    A, Invalid, Kind, Kit, ModalityProvider, SpeechProvider, SpeechRequest, Subject, Supported, Unsupported, refused,
};
use crate::expected::Expected;

pub const MAX_SEGMENT: usize = 5000;
pub const AUDIO: [&str; 7] = [
    "audio/mpeg",
    "audio/ogg",
    "audio/opus",
    "audio/wav",
    "audio/aac",
    "audio/flac",
    "audio/webm",
];

pub trait SpeechSubject: Subject {
    fn provider(&self) -> &dyn SpeechProvider;
    fn text(&self) -> &str;
}

#[derive(Debug)]
pub struct Speech;

fn speech_request(
    subject: &dyn SpeechSubject,
    voice: Option<&str>,
    text: Option<String>,
    max_cost: Option<i64>,
) -> Result<SpeechRequest, Failure> {
    let first = subject
        .provider()
        .voices()
        .first()
        .ok_or_else(|| refused(Invalid("a speech provider has a voice")))?;
    let language = first
        .languages
        .first()
        .ok_or_else(|| refused(Invalid("a voice speaks a language")))?;
    let text = text.unwrap_or_else(|| subject.text().to_owned());
    let mut request =
        SpeechRequest::new(A, "segment-1", &text, voice.unwrap_or(&first.id), max_cost).map_err(refused)?;
    request.language.clone_from(language);
    Ok(request)
}

impl Kind for Speech {
    type Subject = dyn SpeechSubject;
    const TASK: &'static str = SPEECH;

    fn provider(subject: &Self::Subject) -> &dyn ModalityProvider {
        subject.provider()
    }

    fn supported<'a>(
        subject: &'a Self::Subject,
        _: &'a str,
        max_cost: Option<i64>,
    ) -> BoxFuture<'a, Result<Supported, Failure>> {
        let request = speech_request(subject, None, None, max_cost);
        Box::pin(async move {
            let result = subject.provider().speak(request?).await?;
            Ok(Supported {
                said: vec![format!("{result:?}")],
                receipt: result.receipt,
            })
        })
    }

    fn unsupported<'a>(subject: &'a Self::Subject, _: &'a str) -> Vec<Unsupported<'a>> {
        let provider = subject.provider();
        let other_language = speech_request(subject, None, None, None).map(|mut request| {
            "zz".clone_into(&mut request.language);
            request
        });
        let length = utf16::utf16_len(subject.text());
        let long = subject.text().repeat(1 + MAX_SEGMENT / length);
        let speak = |request: Result<SpeechRequest, Failure>| -> BoxFuture<'a, Result<(), Failure>> {
            Box::pin(async move { provider.speak(request?).await.map(drop) })
        };
        vec![
            (
                "an unknown voice",
                speak(speech_request(subject, Some("no-such-voice"), None, None)),
            ),
            ("a language the voice doesn't speak", speak(other_language)),
            (
                "a segment too long to read at once",
                speak(speech_request(subject, None, Some(long), None)),
            ),
        ]
    }

    fn private_text(subject: &Self::Subject) -> Vec<String> {
        vec![subject.text().to_owned()]
    }
}

pub async fn every_voice_is_named_with_its_languages(kit: &mut Kit<Speech>) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let voices = subject.provider().voices();
    assert!(!voices.is_empty(), "at least one voice");
    let ids: std::collections::BTreeSet<_> = voices.iter().map(|v| &v.id).collect();
    assert_eq!(voices.len(), ids.len(), "voice ids are unique");
    for voice in voices {
        assert!(
            !utf16::is_blank(&voice.label) && !voice.languages.is_empty(),
            "{}",
            voice.id
        );
    }
    Ok(())
}

pub async fn a_segment_comes_back_as_audio_with_its_words_placed(kit: &mut Kit<Speech>) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    let text = subject.text();
    let result = subject
        .provider()
        .speak(speech_request(&*subject, None, None, None).expected("valid")?)
        .await;
    kit.watch.saw(&result);
    let result = result.expected("spoken")?;
    assert!(!result.audio.is_empty(), "audio");
    assert!(
        AUDIO.contains(&result.media_type.as_str()),
        "{} is a standard audio type",
        result.media_type
    );
    let Some(timings) = result.timings else {
        return Ok(());
    };
    assert_ne!(timings.len(), 0, "timings");
    for (before, after) in timings.iter().zip(timings.iter().skip(1)) {
        assert!(
            before.end <= after.start && before.at_millis <= after.at_millis,
            "words in order"
        );
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    for word in timings {
        assert!(
            word.start < word.end && word.end <= units.len(),
            "a word within the text"
        );
        let said = String::from_utf16_lossy(units.get(word.start..word.end).unwrap_or_default());
        assert!(!utf16::is_blank(&said) && word.duration_millis >= 0);
    }
    Ok(())
}
