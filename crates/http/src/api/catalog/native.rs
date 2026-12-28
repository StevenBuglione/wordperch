use std::sync::Arc;
use std::time::Duration;
use wordperch_accounts_api::upstream::{Library, Upstream as _};
use wordperch_audiobooks_api::Audiobooks as _;
use wordperch_folders_api::{Files, Folders as _, NATIVE, NativeProvider as _, adding::Adding as _};
use wordperch_kavita_api::client::Adapt as _;
use wordperch_library_api::catalog::query::{QueryCalls as _, Scope, View};
use wordperch_library_provider_api::LibrarySection;
use wordperch_store::{Result, now};
use zeroize::Zeroizing;

use super::{Api, Reader, Services, Stop, Upstream};
use crate::api::access::{Asking, granted};
use crate::api::audiobooks::scanning;
use crate::api::prepare::require_current;

mod held;
mod storing;
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

pub(in crate::api) use held::Cache;
use held::State;

const EVERY: Duration = Duration::from_secs(60);
const SOON: Duration = Duration::from_secs(2);
const ROUNDS_BETWEEN: u32 = 8;

pub(super) async fn open<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: Option<(&str, &str)>,
) -> std::result::Result<Upstream<S::KavitaClient>, Stop> {
    let asked = reader.clone();
    let (sections, can_download) = api
        .db(move |store| {
            store.read(|db| {
                require_current::<S>(db, &asked)?;
                allowed::<S>(db, &asked.grant.id, asked.asking.as_deref())
            })
        })
        .await?;
    let known = book.and_then(|(series, volume)| {
        let snapshot = api.folders.for_a_book(&reader.grant.id, &sections)?;
        let listed = snapshot.volumes(series).iter().any(|one| one.id == volume);
        listed.then_some(snapshot)
    });
    let (snapshot, listed) = match known.or_else(|| api.folders.any(&reader.grant.id, &sections)) {
        Some(snapshot) => (snapshot, Listed::Before),
        None => listed(api, &reader.grant.id, &sections).await?,
    };
    if matches!(listed, Listed::Now) {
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

enum Listed {
    Before,
    Now,
    InPart(wordperch_store::Error),
}

async fn listed<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
    sections: &[LibrarySection],
) -> Result<(S::FolderProvider, Listed)> {
    let _turn = api.folders.one_at_a_time().await;
    if let Some(snapshot) = api.folders.current(principal, sections) {
        return Ok((snapshot, Listed::Before));
    }
    let round = api.folders.round();
    let (state, person, open) = (Arc::clone(api), principal.to_owned(), sections.to_vec());
    let snapshot = api
        .db(move |store| store.read(|db| provider::<S>(db, &state, &person, &open)))
        .await?;
    let (state, listed) = match storing::store(api, &snapshot, principal, sections).await {
        Ok(()) => (State::Current, Listed::Now),
        Err(error) => {
            unfinished(api, &error);
            (State::Unstored, Listed::InPart(error))
        }
    };
    api.folders.keep(round, principal, sections, snapshot.clone(), state);
    Ok((snapshot, listed))
}

fn unfinished<S: Services>(api: &Api<S>, error: &wordperch_store::Error) {
    if !api.folders.set_unfinished(true) {
        tracing::warn!(%error, "new books could not be stored, so the lists show what is stored until it works");
    }
}

pub(in crate::api) async fn list<S: Services>(api: &Arc<Api<S>>, principal: &str) -> Result<()> {
    let person = principal.to_owned();
    let sections = api.db(move |store| store.read(|db| sections::<S>(db, &person))).await?;
    match listed(api, principal, &sections).await?.1 {
        Listed::Before => {}
        Listed::Now => look_at_covers(api, principal, &sections).await,
        Listed::InPart(error) => return Err(error),
    }
    Ok(())
}

pub(in crate::api) async fn scanned<S: Services>(api: &Arc<Api<S>>, changed: bool, last: bool) {
    let waiting = if changed {
        api.folders.outdate();
        api.folders.round_waits()
    } else {
        api.folders.rounds_waiting()
    };
    if waiting > 0 && last {
        arrives_behind(api);
    } else if waiting >= ROUNDS_BETWEEN {
        arrived(api).await;
    } else if waiting > 0 {
        tokio::spawn(arrives_unless_scanned_on(Arc::clone(api), api.folders.rounds_begun()));
    }
}

async fn arrives_unless_scanned_on<S: Services>(api: Arc<Api<S>>, begun: u64) {
    tokio::time::sleep(SOON).await;
    if api.folders.rounds_begun() == begun && api.folders.rounds_waiting() > 0 {
        arrived(&api).await;
    }
}

fn arrives_behind<S: Services>(api: &Arc<Api<S>>) {
    api.folders.keep_for_books_only();
    api.home.libraries_changed();
    let api = Arc::clone(api);
    tokio::spawn(async move { arrived(&api).await });
}

pub(in crate::api) async fn arrived<S: Services>(api: &Arc<Api<S>>) {
    api.folders.none_waits();
    api.folders.outdate();
    let (readers, done) = match api.db(|store| store.read(readers::<S>)).await {
        Ok(readers) => {
            let done = list_all(api, &readers).await;
            (readers, done)
        }
        Err(error) => {
            unfinished(api, &error);
            (Vec::new(), false)
        }
    };
    if done {
        api.folders.set_unfinished(false);
    }
    api.folders.forget_outdated();
    api.home.libraries_changed();
    for reader in &readers {
        api.live.shelf_changes_by_itself(reader);
    }
}

async fn list_all<S: Services>(api: &Arc<Api<S>>, readers: &[String]) -> bool {
    let mut done = true;
    for reader in readers {
        if let Err(error) = list(api, reader).await {
            unfinished(api, &error);
            done = false;
        }
    }
    done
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
    go_on(api).await;
    delay
}

async fn go_on<S: Services>(api: &Arc<Api<S>>) {
    if api.folders.unfinished() {
        arrived(api).await;
    }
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
