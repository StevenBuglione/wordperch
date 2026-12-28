#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the tests seed the database directly")]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use wordperch_library_api::offline;
use wordperch_store::now;

use super::access::{self, Readable};
use super::turns::{Turn, Turns};
use super::{ReadingCopy, Seen, Staged, chosen, downloaded, files, lock};
use crate::Services;
use crate::api::Api;
use crate::api::account::Stop;
use crate::api::catalog::Reader;

const LATELY_SECONDS: i64 = 3600;
const COPY_CHECK: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
struct Verified {
    edition: String,
    digest: String,
    revision: String,
    at: i64,
    text_version: String,
}

impl Verified {
    fn lately(&self) -> bool {
        now() - self.at < LATELY_SECONDS
    }
}

#[derive(Debug, Default)]
pub(super) struct Known {
    copies: Mutex<HashMap<(String, String), Verified>>,
    checks: Mutex<HashMap<String, Instant>>,
    openings: Turns,
}

impl Known {
    fn of(&self, reader: &Reader, book: &str) -> Option<Verified> {
        lock(&self.copies)
            .get(&(reader.grant.id.clone(), book.to_owned()))
            .cloned()
    }

    pub(super) fn lately(&self, reader: &Reader, book: &str) -> bool {
        self.of(reader, book).is_some_and(|known| known.lately())
    }

    pub(super) fn keep(&self, reader: &Reader, book: &str, copy: &ReadingCopy, revision: String) {
        lock(&self.copies).insert(
            (reader.grant.id.clone(), book.to_owned()),
            Verified {
                edition: copy.edition_id.clone(),
                digest: copy.source_sha256.clone(),
                revision,
                at: now(),
                text_version: copy.text_version.clone(),
            },
        );
    }

    pub(super) fn forget_file(&self, digest: &str) {
        lock(&self.copies).retain(|_, known| known.digest != digest);
    }

    fn unchanged(&self, reader: &Reader, book: &str, digest: &str) {
        if let Some(known) = lock(&self.copies).get_mut(&(reader.grant.id.clone(), book.to_owned()))
            && known.digest == digest
        {
            known.at = now();
        }
    }

    fn changed(&self, book: &str, digest: &str) {
        lock(&self.copies).retain(|(_, of), known| of != book || known.digest != digest);
    }

    fn refused(&self, reader: &Reader, book: &str) {
        lock(&self.copies).remove(&(reader.grant.id.clone(), book.to_owned()));
    }

    fn due(&self, book: &str, lately: bool) -> bool {
        let mut checks = lock(&self.checks);
        if lately && checks.get(book).is_some_and(|last| last.elapsed() < COPY_CHECK) {
            return false;
        }
        checks.insert(book.to_owned(), Instant::now());
        true
    }
}

pub(super) async fn reuse<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    readable: &mut Readable<S::KavitaClient>,
    revision: Option<&String>,
) -> Result<Option<Staged>, Stop> {
    let Some(revision) = revision else { return Ok(None) };
    let state = &api.prepare.known;
    let usable = |known: &Verified| {
        known.revision == *revision && files::is_file(&api.prepare.dirs.original::<S>(&known.digest))
    };
    let Some(mut known) = state.of(reader, book).filter(usable) else {
        return Ok(None);
    };
    let mut opening = None;
    if !known.lately() {
        opening = Some(state.openings.take(&format!("{}\n{book}", reader.grant.id)).await);
        match state.of(reader, book).filter(usable) {
            Some(still) => known = still,
            None => return Ok(None),
        }
    }
    let seen = if known.lately() {
        if state.due(book, true) {
            check(api, reader, book, readable.clone(), &known.digest, Ahead::default());
        }
        Seen::Lately
    } else {
        let file = chosen(api, reader, readable).await?;
        state.due(book, false);
        check(
            api,
            reader,
            book,
            readable.clone(),
            &known.digest,
            Ahead {
                file: Some(file),
                turn: opening,
            },
        );
        Seen::Before
    };
    Ok(Some(Staged {
        digest: known.digest,
        title: readable.title.clone(),
        read: None,
        text_version: known.text_version,
        existing: Some(known.edition),
        revision: Some(revision.clone()),
        seen,
    }))
}

#[derive(Default)]
struct Ahead {
    file: Option<String>,
    turn: Option<Turn>,
}

fn check<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    mut readable: Readable<S::KavitaClient>,
    digest: &str,
    ahead: Ahead,
) {
    let (api, reader) = (Arc::clone(api), reader.clone());
    let (book, digest) = (book.to_owned(), digest.to_owned());
    tokio::spawn(async move {
        let found = async {
            let file = match ahead.file {
                Some(file) => file,
                None => chosen(&api, &reader, &mut readable).await?,
            };
            let (path, found) = downloaded(&api, &reader, &book, &readable, &file, "check-").await?;
            drop(tokio::fs::remove_file(&path).await);
            found
        }
        .await;
        let state = &api.prepare.known;
        match access::close(&api, &reader, &book, &readable, found).await {
            Ok(found) if found == digest => state.unchanged(&reader, &book, &digest),
            Ok(_) => state.changed(&book, &digest),
            Err(Stop::Library(code)) if offline::DOWN.contains(&code) => {}
            Err(_) => state.refused(&reader, &book),
        }
        drop(ahead.turn);
    });
}
