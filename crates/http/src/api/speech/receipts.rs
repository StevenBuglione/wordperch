use std::sync::Arc;

use wordperch_contract::types::{ModelReceipt, ModelReceiptCharge, PluginPayer, ReadAloudReceipt};
use wordperch_library_api::catalog::Catalog as _;
use wordperch_speech_api::{Payer, Receipt, Receipts as _, Sent};
use wordperch_store::Connection;

use super::Found;
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;

const TASK: &str = "read_aloud";

const fn payer(paid_by: PluginPayer) -> Payer {
    match paid_by {
        PluginPayer::Nobody => Payer::Nobody,
        PluginPayer::Owner => Payer::Owner,
        PluginPayer::Reader => Payer::Reader,
    }
}

const fn paid_by(payer: Payer) -> PluginPayer {
    match payer {
        Payer::Nobody => PluginPayer::Nobody,
        Payer::Owner => PluginPayer::Owner,
        Payer::Reader => PluginPayer::Reader,
    }
}

pub(super) const fn leaves(destination: &str) -> bool {
    !destination.is_empty()
}

pub(super) async fn sending<S: Services>(
    api: &Arc<Api<S>>,
    reader: &str,
    book: String,
    found: &Found,
    text: &str,
) -> Result<(), Stop> {
    if !leaves(&found.destination) {
        return Ok(());
    }
    let (reader, found) = (reader.to_owned(), found.clone());
    let characters = i64::try_from(text.chars().count()).unwrap_or(i64::MAX);
    api.db(move |store| {
        store.write(|tx| {
            let sent = Sent {
                reader: &reader,
                book: &book,
                speaker: &found.id,
                name: &found.name,
                destination: &found.destination,
                payer: payer(found.paid_by),
                characters,
            };
            S::SpeechReceipts::record(tx, &sent, wordperch_store::now())
        })
    })
    .await?;
    Ok(())
}

fn shown<S: Services>(db: &Connection, receipt: Receipt) -> wordperch_store::Result<ModelReceipt> {
    let charge = match receipt.payer {
        Payer::Nobody => ModelReceiptCharge::None,
        Payer::Owner | Payer::Reader => ModelReceiptCharge::Unknown,
    };
    Ok(ModelReceipt {
        id: receipt.id,
        task: TASK.to_owned(),
        model: receipt.name,
        destination: receipt.destination,
        state: "completed".to_owned(),
        time: receipt.started_at,
        provider: None,
        charge: Some(charge),
        input_tokens: None,
        output_tokens: None,
        cost: None,
        currency: None,
        requested_model: None,
        resolution: None,
        compares: None,
        aloud: Some(ReadAloudReceipt {
            book: S::LibraryCatalog::title(db, &receipt.book)?,
            characters: receipt.characters,
            until: receipt.last_at,
            paid_by: paid_by(receipt.payer),
        }),
    })
}

pub(in crate::api) fn listed<S: Services>(
    db: &Connection,
    reader: &str,
    now: i64,
) -> wordperch_store::Result<Vec<ModelReceipt>> {
    S::SpeechReceipts::recent(db, reader, now)?
        .into_iter()
        .map(|receipt| shown::<S>(db, receipt))
        .collect()
}
