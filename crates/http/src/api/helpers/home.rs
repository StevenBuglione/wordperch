use std::sync::Arc;

use axum::http::request::Parts;
use wordperch_contract::types as t;
use wordperch_helpers_api::{Door, Helpers as _};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::api) enum Shows {
    Nothing,
    Offer,
    Cards,
}

fn looked<S: Services>(db: &Connection, principal: &str, on_a_tv: bool) -> Result<Shows> {
    Ok(match S::Helpers::door(db, principal)? {
        Door::Helpers => Shows::Cards,
        Door::MayOffer if !on_a_tv && S::ReadingMarks::marked(db, principal, "finished")?.len() >= FINISHED_BOOKS => {
            Shows::Offer
        }
        Door::MayOffer | Door::Closed => Shows::Nothing,
    })
}

pub(in crate::api) fn shows<S: Services>(db: &Connection, reader: &Reader) -> Shows {
    looked::<S>(db, &reader.grant.id, reader.device.is_some()).unwrap_or_else(|_| {
        tracing::warn!("helpers were left off Home");
        Shows::Nothing
    })
}

fn cards<S: Services>(db: &Connection, opened: &mut Opened) -> Result<Vec<t::HomeHelper>> {
    let principal = opened.reader.grant.id.as_str();
    let told = S::Helpers::reader(db, principal)?;
    let zone = zone::<S>(db, principal)?;
    opened.pace = opened.asked_pace.or(told.pace).unwrap_or(DEFAULT_WPM);
    opened.cards::<S>(db, &zone, zone.day_of(now()))
}

pub(in crate::api) async fn on_home<S: Services>(
    api: &Arc<Api<S>>,
    parts: &Parts,
    reader: Reader,
    view: View,
    shows: Shows,
) -> Option<t::HomeHelpers> {
    if shows != Shows::Cards {
        return (shows == Shows::Offer).then(|| t::HomeHelpers {
            offer: Some(true),
            cards: Vec::new(),
        });
    }
    let (language, asked_pace) = asking(parts);
    let mut opened = Opened {
        reader,
        view,
        language,
        pace: asked_pace.unwrap_or(DEFAULT_WPM),
        asked_pace,
    };
    let found = api.db(move |store| store.read(|db| cards::<S>(db, &mut opened))).await;
    let cards = found.unwrap_or_else(|_| {
        tracing::warn!("helpers were left off Home");
        Vec::new()
    });
    (!cards.is_empty()).then_some(t::HomeHelpers { offer: None, cards })
}
