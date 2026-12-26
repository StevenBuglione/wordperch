use std::sync::Arc;

use axum::http::request::Parts;
use wordperch_contract::types as t;
use wordperch_helpers_api::Helpers as _;
use wordperch_library_api::catalog::query::View;
use wordperch_reading_api::marks::MarksCalls as _;
use wordperch_store::{Connection, Result, now};

use super::pages::zone;
use super::{Opened, asking};
use crate::Services;
use crate::api::Api;
use crate::api::browse::DEFAULT_WPM;
use crate::api::catalog::Reader;

const FINISHED_BOOKS: usize = 3;

fn offered<S: Services>(db: &Connection, principal: &str) -> Result<bool> {
    let told = S::Helpers::reader(db, principal)?;
    if told.offer_closed || told.off || S::Helpers::server_off(db)? {
        return Ok(false);
    }
    Ok(S::ReadingMarks::marked(db, principal, "finished")?.len() >= FINISHED_BOOKS)
}

fn shown<S: Services>(db: &Connection, opened: &mut Opened) -> Result<Option<t::HomeHelpers>> {
    let principal = opened.reader.grant.id.as_str();
    if !S::Helpers::any(db, principal)? {
        let offer = opened.reader.device.is_none() && offered::<S>(db, principal)?;
        return Ok(offer.then(|| t::HomeHelpers {
            offer: Some(true),
            cards: Vec::new(),
        }));
    }
    let told = S::Helpers::reader(db, principal)?;
    if told.off || S::Helpers::server_off(db)? {
        return Ok(None);
    }
    let zone = zone::<S>(db, principal)?;
    opened.pace = opened.asked_pace.or(told.pace).unwrap_or(DEFAULT_WPM);
    let cards = opened.cards::<S>(db, &zone, zone.day_of(now()))?;
    Ok((!cards.is_empty()).then_some(t::HomeHelpers { offer: None, cards }))
}

pub(in crate::api) async fn on_home<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    reader: Reader,
    view: View,
) -> Option<t::HomeHelpers> {
    let (language, asked_pace) = asking(parts);
    let mut opened = Opened {
        reader,
        view,
        language,
        pace: asked_pace.unwrap_or(DEFAULT_WPM),
        asked_pace,
    };
    let found = api.db(move |store| store.read(|db| shown::<S>(db, &mut opened))).await;
    found.unwrap_or_else(|_| {
        tracing::warn!("helpers were left off Home");
        None
    })
}
