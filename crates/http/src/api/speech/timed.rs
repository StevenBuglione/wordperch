use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse as _, Response};
use futures_util::stream;
use wordperch_contract::types::{SpeechTimedStart, SpeechTimedWords, SpeechWord};
use wordperch_crypto::tokens::secret_token;
use wordperch_speech_api::{Reading, Word};
use wordperch_store::Error;

use super::reading::{Begun, begin};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop};
use crate::api::support::private;

const JSON: &str = "application/json";

struct Parts {
    boundary: String,
    speaker: String,
    reading: Box<dyn Reading>,
    start: u32,
}

impl Parts {
    fn part(&self, out: &mut Vec<u8>, kind: &str, body: &[u8]) {
        let head = format!(
            "--{}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n",
            self.boundary,
            body.len()
        );
        out.extend_from_slice(head.as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\r\n");
    }

    fn word(&self, word: Word) -> SpeechWord {
        SpeechWord {
            start: self.start.saturating_add(word.start),
            end: self.start.saturating_add(word.end),
            from_ms: word.from_ms,
            to_ms: word.to_ms,
        }
    }

    fn first(&self) -> Vec<u8> {
        let start = SpeechTimedStart {
            audio: self.reading.audio().mime().to_owned(),
            word_times: self.reading.word_times(),
        };
        let mut out = Vec::new();
        self.part(&mut out, JSON, &serde_json::to_vec(&start).unwrap_or_default());
        out
    }

    fn after(&mut self, audio: Option<&[u8]>) -> Vec<u8> {
        let words = self.reading.words();
        let mut out = Vec::new();
        if !words.is_empty() {
            let words = SpeechTimedWords {
                words: words.into_iter().map(|word| self.word(word)).collect(),
            };
            self.part(&mut out, JSON, &serde_json::to_vec(&words).unwrap_or_default());
        }
        match audio {
            Some(audio) => self.part(&mut out, self.reading.audio().mime(), audio),
            None => out.extend_from_slice(format!("--{}--\r\n", self.boundary).as_bytes()),
        }
        out
    }
}

enum Step {
    Opens(Parts),
    Goes(Parts),
    Over,
}

async fn step(step: Step) -> Option<(std::io::Result<Vec<u8>>, Step)> {
    let mut parts = match step {
        Step::Opens(parts) => return Some((Ok(parts.first()), Step::Goes(parts))),
        Step::Goes(parts) => parts,
        Step::Over => return None,
    };
    match parts.reading.next().await {
        Ok(Some(audio)) => Some((Ok(parts.after(Some(&audio))), Step::Goes(parts))),
        Ok(None) => Some((Ok(parts.after(None)), Step::Over)),
        Err(failure) => {
            tracing::warn!(
                speaker = parts.speaker,
                code = failure.code(),
                "a reading stopped before its end"
            );
            Some((Err(std::io::Error::other(failure.code())), Step::Over))
        }
    }
}

pub(super) async fn read<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    speaker: String,
) -> Result<Response, Stop> {
    let Begun {
        speaker,
        reading,
        start,
    } = begin(api, call, display, speaker).await?;
    let boundary = secret_token().map_err(|error| Stop::Fail(Error::Random(error.to_string())))?;
    let parts = Parts {
        boundary,
        speaker,
        reading,
        start,
    };
    let kind = format!("multipart/mixed; boundary={}", parts.boundary);
    let mut reply = Body::from_stream(stream::unfold(Step::Opens(parts), step)).into_response();
    private(reply.headers_mut());
    if let Ok(kind) = HeaderValue::from_str(&kind) {
        reply.headers_mut().insert(header::CONTENT_TYPE, kind);
    }
    Ok(reply)
}
