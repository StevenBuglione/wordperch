use std::sync::Arc;

use axum::response::Response;
use wordperch_accounts_api::owner_readers::OwnerReaders as _;
use wordperch_contract::types as t;
use wordperch_helpers_api::Helpers as _;
use wordperch_store::{Connection, Error, now};

use super::pages::INVALID;
use crate::Services;
use crate::api::Api;
use crate::api::account::{Call, Stop, ok, sent_from_here};

const WEEK: i64 = 7 * 86_400;
const LARGEST: usize = 512;

fn shown<S: Services>(db: &Connection) -> wordperch_store::Result<t::AdminHelpers> {
    let now = now();
    let usage = S::Helpers::usage(db, now - WEEK)?;
    let mut readers = Vec::new();
    for reader in S::AccountsOwnerReaders::list(db, now)?.readers {
        if reader.active {
            readers.push(t::AdminHelpersReader {
                on: !S::Helpers::reader(db, &reader.id)?.off,
                id: reader.id,
                name: reader.name,
            });
        }
    }
    Ok(t::AdminHelpers {
        on: !S::Helpers::server_off(db)?,
        helpers: usage.helpers,
        readers_with_helpers: usage.readers,
        runs: usage.runs,
        took_ms: usage.took_ms,
        readers,
    })
}

fn turned<S: Services>(db: &Connection, change: &t::AdminHelpersChange) -> wordperch_store::Result<()> {
    let Some(reader) = &change.reader else {
        return S::Helpers::turn_server(db, !change.on);
    };
    if S::AccountsOwnerReaders::name(db, reader)?.is_none() {
        return Err(Error::Failure("reader_not_found"));
    }
    S::Helpers::turn_reader(db, reader, !change.on)
}

pub(super) async fn show<S: Services>(api: &Arc<Api<S>>) -> Result<Response, Stop> {
    Ok(ok(&api.db(|store| store.read(shown::<S>)).await?))
}

pub(super) async fn turn<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let change: t::AdminHelpersChange = call.json(LARGEST, INVALID).await?;
    let now = api
        .db(move |store| {
            store.write(|tx| {
                turned::<S>(tx, &change)?;
                shown::<S>(tx)
            })
        })
        .await?;
    Ok(ok(&now))
}
