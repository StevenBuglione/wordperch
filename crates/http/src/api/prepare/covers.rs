use std::path::PathBuf;
use std::sync::Arc;

use sha2::{Digest as _, Sha256};
use wordperch_content::blocks::hex;
use wordperch_content::book_cover::{RULES, whole};
use wordperch_content::helper::{Helper, HelperError};
use wordperch_kavita_api::cover::Cover;
use wordperch_library_api::offline::Offline as _;

use super::files::{Dirs, is_file, read, write_atomically};
use super::lock;
use crate::Services;
use crate::api::Api;

const DRAWN: &str = "image/jpeg";

struct Kept {
    picture: PathBuf,
    refused: PathBuf,
}

enum Known {
    Whole(Vec<u8>),
    Refused,
    New,
}

impl Kept {
    fn of(dirs: &Dirs, book: &str, library: &[u8]) -> Self {
        let digest = Sha256::new().chain_update(RULES).chain_update(library).finalize();
        let name = hex(digest.get(..16).unwrap_or_default());
        let folder = dirs.whole_covers(book);
        Self {
            picture: folder.join(format!("{name}.jpg")),
            refused: folder.join(format!("{name}.none")),
        }
    }

    fn known(&self) -> Known {
        match read(&self.picture) {
            Some(bytes) => Known::Whole(bytes),
            None if is_file(&self.refused) => Known::Refused,
            None => Known::New,
        }
    }
}

fn looked_for<S: Services>(
    api: &Api<S>,
    helper: &Helper,
    book: &str,
    library: &[u8],
) -> Result<Option<Vec<u8>>, HelperError> {
    let dirs = &api.prepare.dirs;
    let kept = Kept::of(dirs, book, library);
    match kept.known() {
        Known::Whole(bytes) => return Ok(Some(bytes)),
        Known::Refused => return Ok(None),
        Known::New => {}
    }
    let (original, converted) = (dirs.original::<S>(book), dirs.converted(book));
    let source = if is_file(&converted) { &converted } else { &original };
    let found = match whole(helper, source, library) {
        Err(HelperError::Crashed { .. } | HelperError::TimedOut(_) | HelperError::OutputTooLarge(_)) => None,
        other => other?,
    };
    let _staying = lock(&api.prepare.originals_lock);
    if is_file(&original) {
        std::fs::create_dir_all(dirs.whole_covers(book))?;
        match &found {
            Some(bytes) => write_atomically(&kept.picture, bytes)?,
            None => std::fs::write(&kept.refused, [])?,
        }
    }
    Ok(found)
}

async fn found<S: Services>(api: &Arc<Api<S>>, work: &str, library: &Cover) -> Option<Vec<u8>> {
    let helper = api.prepare.helper.clone()?;
    let (originals, work) = (api.prepare.dirs.originals(), work.to_owned());
    let copy = api
        .db(move |store| store.read(|db| Ok(S::LibraryOffline::copy(db, &work, &originals)?)))
        .await
        .ok()?;
    let (_, book, _) = copy?;
    let kept = Kept::of(&api.prepare.dirs, &book, &library.bytes);
    let known = tokio::task::spawn_blocking(move || kept.known()).await.ok()?;
    match known {
        Known::Whole(bytes) => return Some(bytes),
        Known::Refused => return None,
        Known::New => {}
    }
    let _turn = api.prepare.covering.acquire().await.ok()?;
    let (state, bytes) = (Arc::clone(api), library.bytes.clone());
    let looked = tokio::task::spawn_blocking(move || looked_for(&state, &helper, &book, &bytes)).await;
    match looked {
        Ok(Ok(found)) => found,
        Ok(Err(error)) => {
            tracing::warn!(%error, "A book's own cover could not be read from its file");
            None
        }
        Err(_) => None,
    }
}

pub(in crate::api) async fn whole_cover<S: Services>(api: &Arc<Api<S>>, work: &str, library: Cover) -> Cover {
    match found(api, work, &library).await {
        Some(bytes) => Cover {
            content_type: DRAWN,
            bytes,
        },
        None => library,
    }
}
