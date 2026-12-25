use std::sync::Arc;
use std::time::Instant;

use wordperch_kavita_api::client::Client as _;
use wordperch_kavita_api::download::MAX_ORIGINAL_BYTES;
use wordperch_store::now;

use super::access::Readable;
use super::files::{self, temp};
use super::{COPY_CHECK, Staged, VERIFIED_SECONDS, lock};
use crate::Services;
use crate::api::Api;
use crate::api::book::WHOLE_SERIES;
use crate::api::catalog::Reader;

pub(super) fn verified_lately<S: Services>(api: &Api<S>, book: &str) -> bool {
    lock(&api.prepare.verified)
        .get(book)
        .is_some_and(|verified| now() - verified.at < VERIFIED_SECONDS)
}

pub(super) fn reuse<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    readable: &Readable<S::KavitaClient>,
    revision: Option<&String>,
) -> Option<Staged> {
    let revision = revision?;
    let verified = lock(&api.prepare.verified).get(book).cloned()?;
    if verified.revision != *revision
        || now() - verified.at >= VERIFIED_SECONDS
        || !files::is_file(&api.prepare.dirs.original::<S>(&verified.digest))
    {
        return None;
    }
    check_reused(api, reader, book, readable, &verified.digest);
    Some(Staged {
        digest: verified.digest,
        title: readable.title.clone(),
        read: None,
        text_version: verified.text_version,
        existing: Some(verified.edition),
        revision: Some(revision.clone()),
        reused: true,
    })
}

fn check_reused<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    readable: &Readable<S::KavitaClient>,
    digest: &str,
) {
    {
        let mut checks = lock(&api.prepare.checks);
        if checks.get(book).is_some_and(|last| last.elapsed() < COPY_CHECK) {
            return;
        }
        checks.insert(book.to_owned(), Instant::now());
    }
    let (api, book, digest) = (Arc::clone(api), book.to_owned(), digest.to_owned());
    let (kavita, key, series, chapter) = (
        readable.upstream.kavita.clone(),
        readable.upstream.key.clone(),
        readable.series.clone(),
        readable.chapter.clone(),
    );
    let _ = reader;
    tokio::spawn(async move {
        let Ok(files) = kavita.reading_order(&key, &series).await else {
            return;
        };
        let pick = if chapter == WHOLE_SERIES {
            files.into_iter().next()
        } else {
            files.into_iter().find(|f| *f == chapter)
        };
        let Some(pick) = pick else {
            lock(&api.prepare.verified).remove(&book);
            return;
        };
        let Ok(path) = temp(api.prepare.dirs.staging(), "check-", ".part") else {
            return;
        };
        let fetched = kavita.download(&key, &pick, &path, MAX_ORIGINAL_BYTES).await;
        drop(tokio::fs::remove_file(&path).await);
        if let Ok(receipt) = fetched
            && receipt.sha256 != digest
        {
            let mut verified = lock(&api.prepare.verified);
            if verified.get(&book).is_some_and(|v| v.digest == digest) {
                verified.remove(&book);
            }
        }
    });
}
