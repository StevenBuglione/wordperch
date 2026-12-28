use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use futures_util::stream;
use wordperch_contract::types::SpeechPassage;
use wordperch_library_api::events::Events as _;
use wordperch_reading_api::edition::Edition as _;
use wordperch_reading_api::position::Position as _;
use wordperch_speech_api::{MOST_TEXT, Reading, Request};
use wordperch_store::Error;

use super::{allowed, one, receipts, refused};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, trusted, untrusted};
use crate::api::book::{checked_edition, in_edition};
use crate::api::reading::signed_in;
use crate::api::support::{error, private};
use crate::api::tv::lent;

const SLOWEST: u32 = 50;
const FASTEST: u32 = 200;
const LONGEST_NAME: usize = 200;

fn invalid() -> Error {
    Error::Failure("invalid_speech_request")
}

fn passage(text: &str, start: u32, end: u32) -> Option<String> {
    let (start, end) = (usize::try_from(start).ok()?, usize::try_from(end).ok()?);
    let units: Vec<u16> = text
        .encode_utf16()
        .skip(start)
        .take(end.checked_sub(start)?.min(2 * MOST_TEXT + 1))
        .collect();
    let taken = String::from_utf16(&units).ok()?;
    let whole = units.len() == end - start;
    (whole && taken.chars().count() <= MOST_TEXT && !taken.trim().is_empty()).then_some(taken)
}

pub(super) struct Begun {
    pub(super) speaker: String,
    pub(super) reading: Box<dyn Reading>,
    pub(super) start: u32,
}

pub(super) async fn read<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    speaker: String,
) -> Result<Response, Stop> {
    Ok(streamed(begin(api, call, display, speaker).await?))
}

pub(super) async fn begin<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    display: bool,
    speaker: String,
) -> Result<Begun, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let reader = signed_in(api, &call.parts, display, true).await?;
    let asked: SpeechPassage = call.json(8192, "invalid_speech_request").await?;
    if !(SLOWEST..=FASTEST).contains(&asked.speed_percent) || asked.voice.chars().count() > LONGEST_NAME {
        return Err(Stop::Fail(invalid()));
    }
    let found = one(api, &reader.grant.id, &speaker).await?;
    let agreed = allowed(api, &reader.grant.id, std::slice::from_ref(&found)).await?;
    if agreed != [true] {
        return Err(Stop::Reply(error(StatusCode::FORBIDDEN, "speech_consent_required")));
    }
    let lent = lent::may_ask(api, reader.device.as_deref(), true).await;
    if super::withheld(found.paid_by, lent.is_ok()) {
        lent?;
    }
    checked_edition(api, &reader, &asked.edition, false).await?;
    let voice = asked.voice.clone();
    let speed_percent = asked.speed_percent;
    let start = asked.start;
    let (book, text) = in_edition(api, &reader, move |db, user, _| {
        let book = S::ReadingPosition::book_of(db, &asked.edition)?.ok_or(Error::Failure("book_not_found"))?;
        if S::LibraryEvents::private_book(db, user, &book)? {
            return Err(Error::Failure("book_private"));
        }
        let section = S::ReadingEdition::section(db, &asked.edition, &asked.href)?;
        let text = passage(&section.text, asked.start, asked.end).ok_or_else(invalid)?;
        Ok((book, text))
    })
    .await?;
    receipts::sending(api, &reader.grant.id, book, &found, &text).await?;
    let request = Request {
        text,
        voice,
        language: None,
        speed_percent,
    };
    let reading = found
        .speaker
        .speak(request)
        .await
        .map_err(|failure| refused(&failure))?;
    Ok(Begun {
        speaker: found.id,
        reading,
        start,
    })
}

fn streamed(begun: Begun) -> Response {
    let Begun { speaker, reading, .. } = begun;
    let audio = reading.audio().mime();
    let parts = stream::unfold(Some((reading, speaker)), |held| async move {
        let (mut reading, speaker) = held?;
        match reading.next().await {
            Ok(Some(part)) => Some((Ok(part), Some((reading, speaker)))),
            Ok(None) => None,
            Err(failure) => {
                tracing::warn!(speaker, code = failure.code(), "a reading stopped before its end");
                Some((Err(std::io::Error::other(failure.code())), None))
            }
        }
    });
    let mut reply = Body::from_stream(parts).into_response();
    private(reply.headers_mut());
    reply
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(audio));
    reply
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passage_is_cut_from_the_books_own_text() {
        let text = "Mara 🐦 sang. Then she slept.";
        assert_eq!(passage(text, 0, 13).as_deref(), Some("Mara 🐦 sang."));
        assert_eq!(passage(text, 6, 13), None);
        assert_eq!(passage(text, 14, 14), None);
        assert_eq!(passage(text, 14, 9), None);
        assert_eq!(passage(text, 14, 500), None);
        let long = "a".repeat(MOST_TEXT + 1);
        assert_eq!(passage(&long, 0, 4001), None);
        assert_eq!(passage(&long, 0, 4000).map(|t| t.len()), Some(MOST_TEXT));
    }
}
