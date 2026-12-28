use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use wordperch_accounts_api::upstream::{Library, Upstream as _};
use wordperch_audiobooks_api::Audiobooks as _;
use wordperch_folders_api::{Files, Folders as _, NATIVE, NativeProvider as _, adding::Adding as _};
use wordperch_kavita_api::client::Adapt as _;
use wordperch_library_api::catalog::query::{QueryCalls as _, Scope, View};
use wordperch_library_api::catalog::sync::{Finish, Sync as _};
use wordperch_library_provider_api::LibrarySection;
use wordperch_store::{Result, Store, now, now_millis};
use zeroize::Zeroizing;

use super::{Api, Reader, Services, Stop, Upstream};
use crate::api::access::{Asking, granted};
use crate::api::audiobooks::scanning;
use crate::api::prepare::require_current;

mod held;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

pub(in crate::api) use held::Cache;

const EVERY: Duration = Duration::from_secs(60);
const SOON: Duration = Duration::from_secs(2);

pub(super) async fn open<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
) -> std::result::Result<Upstream<S::KavitaClient>, Stop> {
    let state = Arc::clone(api);
    let asked = reader.clone();
    let (snapshot, sections, can_download, projected) = api
        .db(move |store| {
            let p = &asked.grant.id;
            let (sections, can_download) = store.read(|db| -> Result<_> {
                require_current::<S>(db, &asked)?;
                allowed::<S>(db, p, asked.asking.as_deref())
            })?;
            let (snapshot, projected) = listed(&state, store, p, &sections)?;
            Ok((snapshot, sections, can_download, projected))
        })
        .await?;
    if projected {
        look_at_covers(api, &reader.grant.id, &sections).await;
    }
    Ok(Upstream {
        missed: Vec::new(),
        source: reader.clone(),
        others: Vec::new(),
        kavita: S::KavitaClient::local(snapshot),
        key: Zeroizing::new(String::new()),
        libraries: sections
            .into_iter()
            .map(|section| (section.id, section.name))
            .filter(|(id, _)| reader.key_opens(id))
            .collect(),
        can_download,
        age: None,
    })
}

async fn look_at_covers<S: Services>(api: &Arc<Api<S>>, principal: &str, sections: &[LibrarySection]) {
    let ids: Vec<String> = sections.iter().map(|section| section.id.clone()).collect();
    let view = crate::api::cover_checks::view_of(NATIVE, principal, &ids, None);
    crate::api::cover_checks::queue(api, NATIVE, principal, view).await;
}

fn allowed<S: Services>(
    db: &rusqlite::Connection,
    principal: &str,
    asking: Option<&Asking>,
) -> Result<(Vec<LibrarySection>, bool)> {
    let mut sections = S::Folders::sections(db)?;
    let ids = sections.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
    let granted = granted::<S>(db, principal, asking)?;
    let allowed = S::AccountsUpstream::scoped_sections(granted.libraries.as_deref(), NATIVE, &ids);
    sections.retain(|s| allowed.contains(&s.id));
    sections.extend(S::Adding::own_sections(db, principal)?);
    Ok((sections, granted.download))
}

pub(in crate::api) fn open_to<S: Services>(
    db: &rusqlite::Connection,
    principal: &str,
    asking: Option<&Asking>,
) -> Result<Vec<LibrarySection>> {
    Ok(allowed::<S>(db, principal, asking)?.0)
}

pub(in crate::api) fn sections<S: Services>(db: &rusqlite::Connection, principal: &str) -> Result<Vec<LibrarySection>> {
    Ok(allowed::<S>(db, principal, None)?.0)
}

pub(in crate::api) fn provider<S: Services>(
    db: &rusqlite::Connection,
    api: &Api<S>,
    principal: &str,
    sections: &[LibrarySection],
) -> Result<S::FolderProvider> {
    let ids: Vec<String> = sections.iter().map(|section| section.id.clone()).collect();
    let recorded = S::Audiobooks::shelved(db, &ids)?;
    S::FolderProvider::open(db, api.store()?, api.library_files(), principal, sections, recorded)
}

pub(in crate::api) fn held<S: Services>(
    db: &rusqlite::Connection,
    sections: &[LibrarySection],
    books: &[String],
) -> Result<Vec<String>> {
    let scope = Scope {
        connection: NATIVE.to_owned(),
        sections: sections.iter().map(|section| section.id.clone()).collect(),
        age: None,
        listed: None,
    };
    let view = View {
        sources: vec![scope],
        by_key: false,
    };
    Ok(S::LibraryCatalogQuery::view_visible_books(&view, db, books)?)
}

fn listed<S: Services>(
    api: &Api<S>,
    store: &Store,
    principal: &str,
    sections: &[LibrarySection],
) -> Result<(S::FolderProvider, bool)> {
    match api.folders.any(principal, sections) {
        Some(snapshot) => Ok((snapshot, false)),
        None => listed_now(api, store, principal, sections),
    }
}

fn listed_now<S: Services>(
    api: &Api<S>,
    store: &Store,
    principal: &str,
    sections: &[LibrarySection],
) -> Result<(S::FolderProvider, bool)> {
    let _turn = api.folders.one_at_a_time();
    if let Some(snapshot) = api.folders.current(principal, sections) {
        return Ok((snapshot, false));
    }
    let round = api.folders.round();
    let snapshot = store.write(|tx| -> Result<_> {
        let snapshot = provider::<S>(tx, api, principal, sections)?;
        project::<S>(tx, &snapshot, principal, sections)?;
        Ok(snapshot)
    })?;
    api.folders.keep(round, principal, sections, snapshot.clone());
    Ok((snapshot, true))
}

pub(in crate::api) async fn list<S: Services>(api: &Arc<Api<S>>, principal: &str) -> Result<()> {
    let (state, person) = (Arc::clone(api), principal.to_owned());
    let (sections, projected) = api
        .db(move |store| {
            let sections = store.read(|db| sections::<S>(db, &person))?;
            let (_, projected) = listed_now(&state, store, &person, &sections)?;
            Ok((sections, projected))
        })
        .await?;
    if projected {
        look_at_covers(api, principal, &sections).await;
    }
    Ok(())
}

pub(in crate::api) async fn arrived<S: Services>(api: &Arc<Api<S>>) {
    api.folders.outdate();
    let readers = api.db(|store| store.read(readers::<S>)).await.unwrap_or_else(|error| {
        tracing::warn!(%error, "the readers of the folder libraries could not be found");
        Vec::new()
    });
    for reader in readers {
        if let Err(error) = list(api, &reader).await {
            tracing::warn!(%error, "new books could not be listed ahead of time");
        }
    }
    api.folders.forget_outdated();
    api.home.libraries_changed();
}

fn readers<S: Services>(db: &rusqlite::Connection) -> Result<Vec<String>> {
    let mut found = Vec::new();
    for section in S::Folders::sections(db)? {
        let library = Library {
            connection: NATIVE,
            section: &section.id,
        };
        for reader in S::AccountsUpstream::readers_of(db, library, now())? {
            if !found.contains(&reader) {
                found.push(reader);
            }
        }
    }
    Ok(found)
}

impl<S: Services> Api<S> {
    pub(in crate::api) fn library_files(&self) -> Files {
        Files {
            root: self.config.state.join("library-files"),
            originals: self.prepare.dirs.originals(),
        }
    }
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
    if !changed.is_empty() {
        crate::api::tidy::join_namesakes::<S>(tx, now())?;
    }
    Ok(())
}

pub(in crate::api) fn start<S: Services>(api: &Arc<Api<S>>) {
    let current = Arc::downgrade(api);
    tokio::spawn(async move {
        let mut delay = Duration::from_secs(3);
        let mut audiobooks = scanning::Rounds::default();
        loop {
            tokio::time::sleep(delay).await;
            let Some(api) = current.upgrade() else {
                return;
            };
            delay = scan(&api).await;
            if audiobooks.look(&api).await {
                delay = SOON;
            }
        }
    });
}

async fn scan<S: Services>(api: &Arc<Api<S>>) -> Duration {
    let mut delay = EVERY;
    let Ok(sections) = api.db(|store| store.read(S::Folders::sections)).await else {
        return delay;
    };
    for section in sections {
        let files = api.library_files();
        let result = api
            .db(move |store| S::Folders::scan(store, files.job(&section.id), 256, now()))
            .await;
        if let Ok(report) = result {
            if report.remaining > 0 {
                delay = SOON;
            }
            if report.indexed > 0 || report.removed > 0 || report.refused > 0 {
                arrived(api).await;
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
