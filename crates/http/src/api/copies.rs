mod fetching;
mod sending;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::Serialize;
use wordperch_backup_storage_api::{
    Choices as _, Confirmed, Copier as _, Last, Place, Problem, Shown, Status, Storage, Watch,
};
use wordperch_contract::types as t;
use wordperch_core::language::Language;
use wordperch_crypto::copies::{Mistake, RecoveryKey};
use wordperch_crypto::tink::Aead;
use wordperch_plugins_api::host::{Host as _, S3_STORAGE};
use wordperch_store::now;

use super::Api;
use super::account::{Call, Private, Stop, finish, ok, sent_from_here};
use super::backups::{Listing, listed, refuse};
use super::marketplace::need;
use super::support::{language, private_json};
use crate::Services;

pub(super) use sending::spawn;

const MOST: usize = 16 * 1024;
const RECENT_BACKUP: i64 = 86_400;

#[derive(Debug, Clone, Copy)]
pub(super) enum Route {
    Set,
    Delete,
    Renew,
    Confirm,
    Copy,
    Find,
    Restore,
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    match (method, local.strip_prefix("admin/backup-storage")?) {
        (&Method::PUT, "") => Some(Route::Set),
        (&Method::DELETE, "") => Some(Route::Delete),
        (&Method::POST, "/recovery-key") => Some(Route::Renew),
        (&Method::POST, "/confirm") => Some(Route::Confirm),
        (&Method::POST, "/copy") => Some(Route::Copy),
        (&Method::POST, "/find") => Some(Route::Find),
        (&Method::POST, "/restore") => Some(Route::Restore),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Moved {
    done: u64,
    total: u64,
}

#[derive(Debug, Clone, Copy)]
enum Fetching {
    Running(Moved),
    Failed(Moved, Problem),
}

#[derive(Debug)]
pub(super) struct State {
    asked: tokio::sync::Notify,
    settings: tokio::sync::watch::Sender<u64>,
    sending: Mutex<Option<Moved>>,
    fetching: Mutex<Option<Fetching>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            asked: tokio::sync::Notify::new(),
            settings: tokio::sync::watch::Sender::new(0),
            sending: Mutex::default(),
            fetching: Mutex::default(),
        }
    }
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn signed(count: u64) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

impl State {
    pub(super) fn look(&self) {
        self.asked.notify_one();
    }

    fn changed(&self) {
        self.settings.send_modify(|version| *version += 1);
        self.look();
    }

    pub(super) fn sending(&self) -> Option<t::CopyProgress> {
        held(&self.sending).map(|moved| t::CopyProgress {
            done: signed(moved.done),
            total: signed(moved.total),
        })
    }

    pub(super) fn moving(&self) -> bool {
        held(&self.sending).is_some() || matches!(*held(&self.fetching), Some(Fetching::Running(_)))
    }

    pub(super) fn fetching(&self, language: Language) -> Option<t::CopyFetch> {
        let fetching = (*held(&self.fetching))?;
        let (moved, problem) = match fetching {
            Fetching::Running(moved) => (moved, None),
            Fetching::Failed(moved, problem) => (moved, Some(problem)),
        };
        Some(t::CopyFetch {
            done: signed(moved.done),
            total: signed(moved.total),
            reason: problem.map(|problem| problem.name().to_owned()),
            advice: problem.map(|problem| problem.advice(language).to_owned()),
        })
    }
}

struct Sends<'a>(&'a State);

impl Watch for Sends<'_> {
    fn moved(&self, done: u64, total: u64) {
        *held(&self.0.sending) = Some(Moved { done, total });
    }
}

impl Drop for Sends<'_> {
    fn drop(&mut self) {
        *held(&self.0.sending) = None;
    }
}

pub(super) fn shown(status: Status, sending: Option<t::CopyProgress>, language: Language) -> t::BackupStorage {
    let last = |last: Last| t::SentCopy {
        number: last.number,
        made_at: last.made_at,
        sent_at: last.sent_at,
        bytes: signed(last.bytes),
    };
    t::BackupStorage {
        address: status.address,
        bucket: status.bucket,
        region: status.region,
        key_id: status.key_id,
        on: status.on,
        unconfirmed: status.unconfirmed,
        last: status.last.map(last),
        sending: sending.filter(|_| status.on),
        problem: status.trouble.map(|trouble| t::CopyProblem {
            reason: trouble.problem.name().to_owned(),
            advice: trouble.problem.advice(language).to_owned(),
            since: trouble.since,
        }),
        gone_at: status.gone_at,
    }
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let result = match route {
        Route::Set => set(api, &mut call).await,
        Route::Delete => delete(api, &call.parts).await,
        Route::Renew => renew(api, &call.parts).await,
        Route::Confirm => confirm(api, &mut call).await,
        Route::Copy => copy(api, &call.parts).await,
        Route::Find => find(api, &mut call).await,
        Route::Restore => fetching::restore(api, &mut call).await,
    };
    Ok(finish(Private::After, result))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    recovery_key: Option<String>,
    backups: Listing,
}

impl std::fmt::Debug for Saved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Saved").finish_non_exhaustive()
    }
}

fn trouble(problem: Problem) -> Stop {
    refuse(StatusCode::UNPROCESSABLE_ENTITY, problem.name())
}

fn keys<S: Services>(api: &Api<S>) -> Result<Arc<Aead>, Stop> {
    api.installation_key()
        .ok_or_else(|| refuse(StatusCode::SERVICE_UNAVAILABLE, "encryption_key_unavailable"))
}

async fn entered<S: Services>(api: &Arc<Api<S>>, change: t::BackupStorageChange) -> Result<Place, Stop> {
    let trimmed = |text: &str| text.trim().to_owned();
    let address = trimmed(&change.address);
    let address = if address.contains("://") {
        address
    } else {
        format!("https://{address}")
    };
    let region = change
        .region
        .as_deref()
        .map(trimmed)
        .filter(|region| !region.is_empty());
    let mut place = Place {
        region: region.unwrap_or_else(|| Place::region_of(&address)),
        address: address.trim_end_matches('/').to_owned(),
        bucket: trimmed(&change.bucket),
        key_id: trimmed(&change.key_id),
        secret: change.secret.as_deref().map_or_else(String::new, trimmed),
    };
    let sized = |text: &str, most: usize| !text.is_empty() && text.len() <= most;
    let fits = sized(&place.address, 500)
        && sized(&place.bucket, 100)
        && sized(&place.region, 100)
        && sized(&place.key_id, 500)
        && place.secret.len() <= 4000;
    if !fits {
        return Err(refuse(StatusCode::UNPROCESSABLE_ENTITY, "backup_storage_incomplete"));
    }
    if place.secret.is_empty() {
        let same = |saved: &Place| {
            saved.address == place.address && saved.bucket == place.bucket && saved.key_id == place.key_id
        };
        let kept = saved(api).await?.filter(same);
        place.secret = kept
            .ok_or_else(|| refuse(StatusCode::UNPROCESSABLE_ENTITY, "storage_key_needed"))?
            .secret;
    }
    Ok(place)
}

async fn saved<S: Services>(api: &Arc<Api<S>>) -> Result<Option<Place>, Stop> {
    let keys = keys(api)?;
    Ok(api
        .db(move |store| store.read(|db| S::BackupStorage::place(db, &keys)))
        .await?)
}

async fn storage<S: Services>(api: &Arc<Api<S>>, place: &Place) -> Result<Arc<dyn Storage>, Problem> {
    if need(api, S3_STORAGE, Language::English).await.is_some() {
        return Err(Problem::NoPlugin);
    }
    let host = api.plugin_host().await.ok_or(Problem::NoPlugin)?;
    host.backup_storage(S3_STORAGE, place).map_err(|failure| {
        tracing::info!(%failure, "The backup storage could not be opened");
        Problem::from(&failure)
    })
}

fn unopened(problem: Problem) -> Stop {
    if problem == Problem::NoPlugin {
        trouble(problem)
    } else {
        refuse(StatusCode::UNPROCESSABLE_ENTITY, "storage_address_refused")
    }
}

async fn set<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let change: t::BackupStorageChange = call.json(MOST, "invalid_backup_storage").await?;
    let keys = keys(api)?;
    let place = entered(api, change).await?;
    let opened = storage(api, &place).await.map_err(unopened)?;
    S::BackupStorage::check(&*opened).await.map_err(trouble)?;
    let shown = api
        .db(move |store| store.write(|tx| S::BackupStorage::enter(tx, &keys, &place)))
        .await?;
    api.copies.changed();
    replied(api, &call.parts, shown).await
}

async fn replied<S: Services>(api: &Arc<Api<S>>, parts: &Parts, shown: Option<Shown>) -> Result<Response, Stop> {
    Ok(ok(&Saved {
        recovery_key: shown.map(|Shown(key)| key.written().to_string()),
        backups: listed(api, language(parts)).await?,
    }))
}

async fn delete<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    api.db(|store| store.write(|tx| S::BackupStorage::forget(tx))).await?;
    api.copies.changed();
    api.alerts.look();
    Ok(ok(&listed(api, language(parts)).await?))
}

fn not_set_up() -> Stop {
    refuse(StatusCode::NOT_FOUND, "backup_storage_not_set_up")
}

async fn renew<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let keys = keys(api)?;
    let shown = api
        .db(move |store| store.write(|tx| S::BackupStorage::renew(tx, &keys)))
        .await?;
    replied(api, parts, Some(shown.ok_or_else(not_set_up)?)).await
}

async fn confirm<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let typed: t::RecoveryKeyConfirmation = call.json(MOST, "invalid_recovery_key").await?;
    let keys = keys(api)?;
    let confirmed = api
        .db(move |store| store.write(|tx| S::BackupStorage::confirm(tx, &keys, &typed.end, now())))
        .await?;
    match confirmed {
        Confirmed::Done => {}
        Confirmed::Mistyped => return Err(refuse(StatusCode::UNPROCESSABLE_ENTITY, "recovery_key_end_wrong")),
        Confirmed::NothingToConfirm => return Err(refuse(StatusCode::CONFLICT, "recovery_key_not_shown")),
    }
    api.copies.changed();
    let folder = api.config.backups.clone();
    let recent = tokio::task::spawn_blocking(move || sending::newest::<S>(&folder)).await;
    let recent = recent.ok().flatten().map(|newest| newest.at);
    if recent.is_none_or(|at| now() - at >= RECENT_BACKUP) {
        super::backups::back_up_now(api).await?;
    }
    Ok(ok(&listed(api, language(&call.parts)).await?))
}

async fn copy<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    sent_from_here(api, parts)?;
    let on = api
        .db(|store| store.read(|db| Ok(S::BackupStorage::status(db)?.is_some_and(|status| status.on))))
        .await?;
    if !on {
        return Err(not_set_up());
    }
    super::jobs::back_up_by_hand(api).await?;
    Ok(private_json(StatusCode::ACCEPTED, &listed(api, language(parts)).await?))
}

fn typed(key: &str) -> Result<RecoveryKey, Stop> {
    RecoveryKey::typed(key).map_err(|mistake| {
        let code = match mistake {
            Mistake::Length => "recovery_key_length",
            Mistake::Letter => "recovery_key_letter",
            Mistake::Mistyped => "recovery_key_mistyped",
        };
        refuse(StatusCode::UNPROCESSABLE_ENTITY, code)
    })
}

async fn looked_in<S: Services>(
    api: &Arc<Api<S>>,
    change: Option<t::BackupStorageChange>,
) -> Result<Arc<dyn Storage>, Stop> {
    let place = match change {
        Some(change) => entered(api, change).await?,
        None => saved(api).await?.ok_or_else(not_set_up)?,
    };
    storage(api, &place).await.map_err(unopened)
}

async fn find<S: Services>(api: &Arc<Api<S>>, call: &mut Call) -> Result<Response, Stop> {
    sent_from_here(api, &call.parts)?;
    let search: t::BackupCopySearch = call.json(MOST, "invalid_backup_storage").await?;
    let key = typed(&search.recovery_key)?;
    let storage = looked_in(api, search.storage).await?;
    let found = S::BackupStorage::find(&*storage, &key).await.map_err(trouble)?;
    let copies = found.into_iter().map(|found| t::BackupCopy {
        copy: found.copy,
        number: found.number,
        made_at: found.made_at,
        bytes: signed(found.bytes),
        books: i64::try_from(found.books).unwrap_or(i64::MAX),
        complete: found.complete,
    });
    Ok(ok(&t::BackupCopies {
        copies: copies.collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::{Listing, Saved};

    #[test]
    fn printing_a_saved_storage_never_shows_the_recovery_key() {
        let saved = Saved {
            recovery_key: Some("made-up-key".to_owned()),
            backups: Listing::default(),
        };
        for printed in [format!("{saved:?}"), format!("{saved:#?}")] {
            assert!(!printed.contains("made-up"), "{printed}");
        }
    }
}
