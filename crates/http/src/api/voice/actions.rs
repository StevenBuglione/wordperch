use std::sync::Arc;

use axum::http::request::Parts;
use axum::response::Response;
use wordperch_contract::types::VoiceReceipt;
use wordperch_intelligence_api::voice::{Receipt, VoiceCalls as _};
use wordperch_store::now;

use super::super::Api;
use super::super::account::{Stop, ok, trusted, untrusted};
use super::agents::reader;
use crate::{Ports, Services};

fn shown(receipt: Receipt) -> VoiceReceipt {
    VoiceReceipt {
        id: receipt.id,
        action: receipt.kind,
        target: receipt.target,
        undone: receipt.undone,
        undoable: receipt.undoable,
    }
}

pub(super) async fn receipt<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    let reader = reader(api, parts).await?;
    let found = api
        .db(move |store| store.read(|db| S::AiVoice::receipt(db, &reader, &id, now())))
        .await?;
    Ok(ok(&shown(found)))
}

pub(super) async fn undo<S: Services>(api: &Arc<Api<S>>, parts: &Parts, id: String) -> Result<Response, Stop> {
    if !trusted(api, parts) {
        return Err(untrusted());
    }
    let reader = reader(api, parts).await?;
    let who = reader.clone();
    let undone = api
        .db(move |store| store.write(|tx| S::AiVoice::undo::<Ports<S>>(tx, &who, &id, now())))
        .await?;
    api.space_changed(&reader, &undone.book);
    Ok(ok(&shown(undone)))
}
