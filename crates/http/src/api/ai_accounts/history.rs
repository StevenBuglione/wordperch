use std::sync::Arc;

use wordperch_accounts_api::vault::{Event, Noted, Vault as _};
use wordperch_contract::types::{AiSignInEvent, AiSignInEventKind};

use super::{Api, Stop};
use crate::Services;

pub(super) async fn of<S: Services>(api: &Arc<Api<S>>, reader: &str) -> Result<Vec<Event>, Stop> {
    let reader = reader.to_owned();
    Ok(api
        .db(move |store| store.read(|db| S::AccountsVault::history(db, &reader)))
        .await?)
}

pub(super) fn for_account(events: &[Event], provider: &str) -> Vec<AiSignInEvent> {
    events
        .iter()
        .filter(|event| event.provider == provider)
        .map(|event| AiSignInEvent {
            what: match event.what {
                Noted::SignedIn => AiSignInEventKind::SignedIn,
                Noted::SignedOut => AiSignInEventKind::SignedOut,
                Noted::Refused => AiSignInEventKind::Refused,
            },
            at: event.at,
        })
        .collect()
}
