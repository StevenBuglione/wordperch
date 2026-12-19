use wordperch_core::utf16;

use super::super::declaration::TRANSCRIPTION;
use super::super::{BoxFuture, Failure, Modality};
use super::{
    A, Kind, Kit, ModalityProvider, ReaderChoice, Subject, Supported, TranscriptionProvider, TranscriptionRequest,
    Unsupported, refused,
};
use crate::expected::Expected;

pub trait TranscriptionSubject: Subject {
    fn provider(&self) -> &dyn TranscriptionProvider;
    fn audio(&self) -> Vec<u8>;
    fn media_type(&self) -> &str;
    fn words(&self) -> &str;
}

#[derive(Debug)]
pub struct Transcription;

fn transcription_request(
    subject: &dyn TranscriptionSubject,
    media_type: &str,
    max_cost: Option<i64>,
) -> Result<TranscriptionRequest, Failure> {
    let choice = ReaderChoice::new(Modality::Voice, "dictation").map_err(refused)?;
    TranscriptionRequest::new(A, subject.audio(), media_type, choice, max_cost).map_err(refused)
}

impl Kind for Transcription {
    type Subject = dyn TranscriptionSubject;
    const TASK: &'static str = TRANSCRIPTION;

    fn provider(subject: &Self::Subject) -> &dyn ModalityProvider {
        subject.provider()
    }

    fn supported<'a>(
        subject: &'a Self::Subject,
        _: &'a str,
        max_cost: Option<i64>,
    ) -> BoxFuture<'a, Result<Supported, Failure>> {
        let request = transcription_request(subject, subject.media_type(), max_cost);
        Box::pin(async move {
            let result = subject.provider().transcribe(request?).await?;
            Ok(Supported {
                said: vec![result.text],
                receipt: result.receipt,
            })
        })
    }

    fn unsupported<'a>(subject: &'a Self::Subject, _: &'a str) -> Vec<Unsupported<'a>> {
        let request = transcription_request(subject, "audio/x-unknown", None);
        let refused: BoxFuture<'a, _> =
            Box::pin(async move { subject.provider().transcribe(request?).await.map(drop) });
        vec![("an audio type it doesn't take", refused)]
    }

    fn private_text(subject: &Self::Subject) -> Vec<String> {
        vec![subject.words().to_owned()]
    }
}

pub async fn the_readers_recording_comes_back_as_text(kit: &mut Kit<Transcription>) -> anyhow::Result<()> {
    let subject = kit.open().await;
    subject.connect(A);
    let provider = subject.provider();
    assert!(
        provider.media_types().iter().any(|t| t == subject.media_type()),
        "the subject's recording is a type the provider takes"
    );
    let result = provider
        .transcribe(transcription_request(&*subject, subject.media_type(), None).expected("valid")?)
        .await;
    let result = result.expected("transcribed")?;
    kit.watch.saw_text(&result.text);
    assert_eq!(subject.words(), utf16::trim(&result.text));
    Ok(())
}

pub async fn only_the_readers_own_choice_of_voice_sends_audio(kit: &mut Kit<Transcription>) -> anyhow::Result<()> {
    let subject = kit.open().await;
    let image = ReaderChoice::new(Modality::Image, "dictation").expected("valid")?;
    assert!(TranscriptionRequest::new(A, subject.audio(), subject.media_type(), image, None).is_err());
    assert!(ReaderChoice::new(Modality::Text, "dictation").is_err());
    Ok(())
}
