use std::sync::Arc;

use axum::http::{Method, StatusCode};
use axum::response::Response;
use wordperch_audiobooks_api::{self as domain, Audiobooks as _, Corrected, Correction, Edit};
use wordperch_contract::types::{ChapterCorrection, ChapterCorrectionKind, CorrectedChapters};
use wordperch_store::now;

use super::{changed, no_audiobook, shown_chapter};
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, ok, sent_from_here};
use crate::api::support::error;

const INVALID: &str = "invalid_chapter_correction";
const LARGEST: usize = 4096;

#[derive(Debug, Clone)]
pub(in crate::api) struct Action {
    audiobook: String,
    corrects: bool,
}

pub(in crate::api) fn route(method: &Method, local: &str) -> Option<Action> {
    let audiobook = local.strip_prefix("admin/audiobooks/")?.strip_suffix("/chapters")?;
    let corrects = match *method {
        Method::GET => false,
        Method::POST => true,
        _ => return None,
    };
    Some(Action {
        audiobook: crate::api::segment(audiobook)?,
        corrects,
    })
}

fn invalid() -> Stop {
    Stop::Reply(error(StatusCode::BAD_REQUEST, INVALID))
}

fn answer(chapters: domain::Chapters) -> Response {
    ok(&CorrectedChapters {
        version: chapters.version,
        revision: chapters.revision,
        chapters: chapters.chapters.into_iter().map(shown_chapter).collect(),
    })
}

fn asked(sent: &ChapterCorrection) -> Option<Correction<'_>> {
    Some(match (sent.kind, sent.chapter, sent.title.as_deref(), sent.start_ms) {
        (ChapterCorrectionKind::Title, Some(chapter), Some(title), None) => Correction::Title { chapter, title },
        (ChapterCorrectionKind::Start, Some(chapter), None, Some(start_ms)) => Correction::Start { chapter, start_ms },
        (ChapterCorrectionKind::Remove, Some(chapter), None, None) => Correction::Remove { chapter },
        (ChapterCorrectionKind::Undo, None, None, None) => Correction::Undo,
        _ => return None,
    })
}

pub(in crate::api) async fn serve<S: Services>(
    api: &Arc<Api<S>>,
    call: &mut Call,
    action: Action,
) -> Result<Response, Stop> {
    let id = action.audiobook;
    if !action.corrects {
        let found = api
            .db(move |store| store.read(|db| S::Audiobooks::chapters(db, &id)))
            .await?;
        return found.map(answer).ok_or_else(no_audiobook);
    }
    sent_from_here(api, &call.parts)?;
    let sent: ChapterCorrection = call.json(LARGEST, INVALID).await?;
    if asked(&sent).is_none() {
        return Err(invalid());
    }
    let corrected = api
        .db(move |store| {
            store.write(|tx| {
                let Some(correction) = asked(&sent) else {
                    return Ok(Corrected::Refused);
                };
                let edit = Edit {
                    version: &sent.version,
                    revision: sent.revision,
                    correction,
                };
                S::Audiobooks::correct(tx, &id, edit, now())
            })
        })
        .await?;
    match corrected {
        Corrected::Done(chapters) => {
            api.home.catalog_changed();
            Ok(answer(chapters))
        }
        Corrected::Changed => Err(changed()),
        Corrected::Refused => Err(invalid()),
        Corrected::NotFound => Err(no_audiobook()),
    }
}
