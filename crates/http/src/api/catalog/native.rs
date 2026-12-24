use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wordperch_accounts_api::{reader::Reader as _, upstream::Upstream as _};
use wordperch_folders_api::{Folders as _, Job, NATIVE, NativeProvider as _};
use wordperch_kavita_api::client::Adapt as _;
use wordperch_library_api::catalog::sync::{Finish, Sync as _};
use wordperch_library_provider_api::LibrarySection;
use wordperch_store::{Error, Result, now, now_millis};
use zeroize::Zeroizing;

use super::{Api, Reader, Services, Stop, Upstream};
use crate::api::access::granted;

#[derive(Debug)]
struct Cached<P> {
    principal: String,
    sections: Vec<LibrarySection>,
    snapshot: P,
}

#[derive(Debug)]
pub(in crate::api) struct Cache<P>(Mutex<Vec<Cached<P>>>);

impl<P> Default for Cache<P> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<P> Cache<P> {
    pub(in crate::api) fn clear(&self) {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
    }
}

pub(super) async fn open<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
) -> std::result::Result<Upstream<S::KavitaClient>, Stop> {
    let state = Arc::clone(api);
    let (grant, asking) = (reader.grant.clone(), reader.asking.clone());
    let (snapshot, sections, can_download, projected) = api
        .db(move |store| {
            let mut held = state
                .folders
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let p = &grant.id;
            let (sections, can_download) = store.read(|db| -> Result<_> {
                if !S::AccountsReader::still_current(db, &grant, NATIVE, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let mut sections = S::Folders::sections(db)?;
                let ids = sections.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
                let granted = granted::<S>(db, p, asking.as_deref())?;
                let allowed = S::AccountsUpstream::scoped_sections(granted.libraries.as_deref(), NATIVE, &ids);
                sections.retain(|s| allowed.contains(&s.id));
                Ok((sections, granted.download))
            })?;
            if let Some(hit) = held.iter().find(|hit| hit.principal == *p && hit.sections == sections) {
                return Ok((hit.snapshot.clone(), sections, can_download, false));
            }
            let snapshot = store.write(|tx| -> Result<_> {
                let snapshot = S::FolderProvider::open(
                    tx,
                    state.store()?,
                    state.config.state.join("library-files"),
                    p,
                    &sections,
                )?;
                project::<S>(tx, &snapshot, p, &sections)?;
                Ok(snapshot)
            })?;
            held.retain(|hit| hit.principal != *p);
            if held.len() >= 4 {
                held.remove(0);
            }
            held.push(Cached {
                principal: p.clone(),
                sections: sections.clone(),
                snapshot: snapshot.clone(),
            });
            Ok((snapshot, sections, can_download, true))
        })
        .await?;
    if projected {
        let ids: Vec<String> = sections.iter().map(|section| section.id.clone()).collect();
        let principal = &reader.grant.id;
        let view = crate::api::cover_checks::view_of(NATIVE, principal, &ids, None);
        crate::api::cover_checks::queue(api, NATIVE, principal, view).await;
    }
    Ok(Upstream {
        source: reader.clone(),
        others: Vec::new(),
        kavita: S::KavitaClient::local(snapshot),
        key: Zeroizing::new(String::new()),
        libraries: sections.into_iter().map(|s| (s.id, s.name)).collect(),
        can_download,
        age: None,
    })
}

fn project<S: Services>(
    tx: &rusqlite::Transaction<'_>,
    snapshot: &S::FolderProvider,
    principal: &str,
    sections: &[LibrarySection],
) -> Result<()> {
    let listed = snapshot.listings();
    let generation = now_millis();
    let ids = sections.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
    S::LibraryCatalogSync::begin(tx, principal, NATIVE, now())?;
    let changed = S::LibraryCatalogSync::store_listed(tx, principal, NATIVE, &listed, generation)?
        .into_iter()
        .collect::<HashSet<_>>();
    for row in &listed {
        if changed.contains(&row.id) {
            let books = snapshot.volumes(&row.id);
            S::LibraryCatalogSync::store_books(tx, principal, NATIVE, row, &books, now())?;
        }
    }
    S::LibraryCatalogSync::totals(tx, principal, NATIVE, listed.len(), listed.len())?;
    S::LibraryCatalogSync::finish(
        tx,
        Finish {
            principal,
            connection: NATIVE,
            generation,
            restricted: false,
            libraries: &ids,
        },
        now(),
    )?;
    Ok(())
}

pub(in crate::api) fn start<S: Services>(api: &Arc<Api<S>>) {
    let current = Arc::downgrade(api);
    tokio::spawn(async move {
        let mut delay = Duration::from_secs(3);
        loop {
            tokio::time::sleep(delay).await;
            let Some(api) = current.upgrade() else {
                return;
            };
            delay = scan(&api).await;
        }
    });
}

async fn scan<S: Services>(api: &Arc<Api<S>>) -> Duration {
    let mut delay = Duration::from_secs(60);
    let Ok(sections) = api.db(|store| store.read(S::Folders::sections)).await else {
        return delay;
    };
    for section in sections {
        let root = api.config.state.join("library-files");
        let result = api
            .db(move |store| {
                S::Folders::scan(
                    store,
                    Job {
                        root: &root,
                        connection: &section.id,
                    },
                    256,
                    now(),
                )
            })
            .await;
        if let Ok(report) = result {
            if report.remaining > 0 {
                delay = Duration::from_secs(2);
            }
            if report.indexed > 0 || report.removed > 0 || report.refused > 0 {
                api.folders.clear();
                api.home.libraries_changed();
            }
        }
    }
    delay
}

pub(in crate::api) fn link(grant: &super::Grant) -> super::Linked {
    super::Linked {
        id: grant.id.clone(),
        upstream_id: grant.id.clone(),
        name: grant.name.clone(),
        fence: grant.fence.clone(),
        created: None,
        in_vault: false,
    }
}
