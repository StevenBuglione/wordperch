use std::sync::Arc;

use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use serde::Serialize;
use wordperch_accounts_api::display::Display as _;
use wordperch_audiobooks_api::{Asked, Audiobooks as _, Guard, NewPlace, Place, Saved};
use wordperch_contract::types::{
    AudiobookPlaceSave, DisplayAudiobookPlaceSave, DisplayAudiobookPlaceSaved, StaleAudiobookPlace,
};
use wordperch_core::reading::checkpoint::preconditions;
use wordperch_store::now;

use super::{asking, changed, libraries, no_audiobook, shown_place};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, ok, trusted, untrusted};
use crate::api::catalog::Reader;
use crate::api::reading::{private_no_content, signed_in};
use crate::api::support::{error, header as text, private_json};

fn tagged<T: Serialize>(status: StatusCode, body: &T, revision: Option<i32>) -> Response {
    let mut reply = private_json(status, body);
    if let Some(tag) = revision.and_then(|revision| HeaderValue::from_str(&format!("\"{revision}\"")).ok()) {
        reply.headers_mut().insert(header::ETAG, tag);
    }
    reply
}

fn given(place: Place) -> Response {
    let revision = place.revision;
    tagged(StatusCode::OK, &shown_place(place), Some(revision))
}

pub(super) async fn place<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    id: String,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    let found = asking(api, &reader, move |db, asked| S::Audiobooks::audiobook(db, asked, &id)).await?;
    let place = found.ok_or_else(no_audiobook)?.listed.place;
    Ok(place.map_or_else(private_no_content, given))
}

struct Sent {
    version: String,
    part: u32,
    at_ms: i64,
    device: Option<String>,
    expected: Option<i32>,
    operation: Option<String>,
}

async fn kept<S: Services>(api: &Arc<Api<S>>, reader: Reader, id: String, sent: Sent) -> Result<Saved, Stop> {
    Ok(api
        .db(move |store| {
            store.write(|tx| {
                let libraries = libraries::<S>(tx, &reader)?;
                let asked = Asked {
                    reader: &reader.grant.id,
                    libraries: &libraries,
                };
                let named = match &reader.device {
                    Some(device) => S::AccountsDisplay::device_name(tx, device)?,
                    None => None,
                };
                let guard = match &sent.operation {
                    Some(operation) => Guard::Revision {
                        expected: sent.expected.unwrap_or(0),
                        operation,
                    },
                    None => Guard::Shown {
                        expected: sent.expected,
                    },
                };
                let place = NewPlace {
                    version: &sent.version,
                    part: sent.part,
                    at_ms: sent.at_ms,
                    device: sent.device.as_deref().or(named.as_deref()),
                    guard,
                };
                S::Audiobooks::save(tx, asked, &id, place, now())
            })
        })
        .await?)
}

pub(super) async fn save<S: Services>(api: &Arc<Api<S>>, call: &mut Call, id: String) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let sent = |name: &str| text(&call.parts.headers, name);
    let operation = sent("Idempotency-Key");
    let principal = sent("WordPerch-Reader");
    let expected = preconditions(
        sent(header::IF_MATCH.as_str()).as_deref(),
        sent(header::IF_NONE_MATCH.as_str()).as_deref(),
        operation.as_deref(),
        principal.as_deref(),
    );
    if expected.is_none() {
        let status = StatusCode::PRECONDITION_REQUIRED;
        return Err(Stop::Reply(error(status, "checkpoint_preconditions")));
    }
    let body: AudiobookPlaceSave = call.json(2048, "invalid_checkpoint").await?;
    let reader = signed_in(api, &call.parts, false, false).await?;
    if Some(&reader.grant.id) != principal.as_ref() {
        return Err(Stop::Reply(error(StatusCode::CONFLICT, "checkpoint_reader_changed")));
    }
    let sent = Sent {
        version: body.version,
        part: body.part,
        at_ms: body.at_ms,
        device: body.device,
        expected,
        operation,
    };
    match kept(api, reader, id, sent).await? {
        Saved::Saved(place) => Ok(given(place)),
        Saved::Stale(current) => {
            let revision = current.as_ref().map(|place| place.revision);
            let stale = StaleAudiobookPlace {
                code: "checkpoint_changed".to_owned(),
                current: current.map(shown_place),
            };
            Ok(tagged(StatusCode::PRECONDITION_FAILED, &stale, revision))
        }
        Saved::Reused => Err(Stop::Reply(error(StatusCode::CONFLICT, "operation_reused"))),
        Saved::OtherParts => Err(changed()),
        Saved::NotFound => Err(no_audiobook()),
    }
}

pub(super) async fn save_on_a_tv<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    id: String,
) -> Result<Response, Stop> {
    if !trusted(api, &call.parts) {
        return Err(untrusted());
    }
    let reader = signed_in(api, &call.parts, true, true).await?;
    let body: DisplayAudiobookPlaceSave = call.json(2048, "invalid_display_request").await?;
    let sent = Sent {
        version: body.version,
        part: body.part,
        at_ms: body.at_ms,
        device: None,
        expected: body.expected_revision,
        operation: None,
    };
    let (saved, place) = match kept(api, reader, id, sent).await? {
        Saved::Saved(place) => (true, Some(place)),
        Saved::Stale(place) => (false, place),
        Saved::Reused | Saved::OtherParts => return Err(changed()),
        Saved::NotFound => return Err(no_audiobook()),
    };
    Ok(ok(&DisplayAudiobookPlaceSaved {
        saved,
        place: place.map(shown_place),
    }))
}
