use std::os::fd::AsRawFd as _;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::http::request::Parts;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse as _, Response};
use sha2::{Digest as _, Sha256};
use wordperch_audiobooks_api::{Asked, Audiobooks as _, Stored};
use wordperch_content::audio::{CoverIn, cover as draw};
use wordperch_content::blocks::hex;
use wordperch_folders_api::Folders as _;
use wordperch_folders_api::audio::is_audio;
use wordperch_kavita_api::Failure;
use wordperch_kavita_api::cover::Cover;
use wordperch_store::Error;

use super::{asking, no_audiobook, number, opened};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::prepare::files::{read, temp, write_atomically};
use crate::api::reading::signed_in;
use crate::api::support::private;

const LARGEST: u32 = 1024;
const SIZES: [u32; 3] = [320, 640, LARGEST];

pub(super) async fn cover<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    display: bool,
    id: String,
) -> Result<Response, Stop> {
    let reader = signed_in(api, parts, display, true).await?;
    let wanted = number(parts, "size", 320, 64..=1024)?;
    let size = SIZES.into_iter().find(|size| *size >= wanted).unwrap_or(LARGEST);
    let book = id.clone();
    let found = asking(api, &reader, move |db, asked| S::Audiobooks::cover(db, asked, &book)).await?;
    let stored = found.ok_or_else(no_audiobook)?;
    let bytes = drawn(api, stored, &id, size).await?.ok_or_else(no_audiobook)?;
    let mut reply = Body::from(bytes).into_response();
    private(reply.headers_mut());
    let kind = HeaderValue::from_static("image/jpeg");
    reply.headers_mut().insert(header::CONTENT_TYPE, kind);
    Ok(reply)
}

async fn drawn<S: Services>(api: &Arc<Api<S>>, stored: Stored, id: &str, size: u32) -> Result<Option<Vec<u8>>, Stop> {
    let named = is_audio(&stored.path);
    let Some((file, stamp)) = opened(api, stored).await? else {
        return Ok(None);
    };
    let name = Sha256::new()
        .chain_update(id)
        .chain_update([0])
        .chain_update(stamp)
        .chain_update(size.to_be_bytes())
        .finalize();
    let name = format!("{}.jpg", hex(name.get(..16).unwrap_or_default()));
    let kept = api.prepare.dirs.audiobook_covers().join(name);
    let state = Arc::clone(api);
    Ok(api
        .db(move |_| {
            if let Some(bytes) = read(&kept) {
                return Ok(Some(bytes));
            }
            let Some(helper) = &state.prepare.helper else {
                return Ok(None);
            };
            let path = PathBuf::from(format!("/proc/{}/fd/{}", std::process::id(), file.as_raw_fd()));
            let from = if named {
                CoverIn::Song(path)
            } else {
                CoverIn::Picture(path)
            };
            let folder = state.prepare.dirs.audiobook_covers();
            let part = temp(&folder, "cover-", ".part").map_err(|error| Error::Unhandled(error.to_string()))?;
            let drawn = draw(helper, from, size, &part).unwrap_or(false);
            let bytes = read(&part).filter(|bytes| drawn && !bytes.is_empty());
            drop(std::fs::remove_file(&part));
            if let Some(bytes) = &bytes
                && let Err(error) = write_atomically(&kept, bytes)
            {
                tracing::debug!(%error, "the cover of an audiobook could not be kept");
            }
            Ok(bytes)
        })
        .await?)
}

pub(in crate::api) async fn of_copy<S: Services>(api: &Arc<Api<S>>, id: &str) -> Option<Result<Cover, Failure>> {
    let asked = id.to_owned();
    let found = api
        .db(move |store| {
            store.read(|db| {
                if !S::Audiobooks::is_one(db, &asked)? {
                    return Ok(None);
                }
                let libraries: Vec<String> = S::Folders::sections(db)?
                    .into_iter()
                    .map(|section| section.id)
                    .collect();
                let asking = Asked {
                    reader: "",
                    libraries: &libraries,
                };
                Ok(Some(S::Audiobooks::cover(db, asking, &asked)?))
            })
        })
        .await
        .ok()??;
    let bytes = match found {
        Some(stored) => drawn(api, stored, id, LARGEST).await.ok().flatten(),
        None => None,
    };
    let cover = bytes.map(|bytes| Cover {
        bytes,
        content_type: "image/jpeg",
    });
    Some(cover.ok_or(Failure("upstream_not_found")))
}
