use std::path::PathBuf;
use std::sync::Arc;

use wordperch_audiobooks_api::{Audiobooks as _, Told};
use wordperch_content::audiobook::recordings;
use wordperch_store::{Error, now};

use crate::Services;
use crate::api::Api;

const AT_ONCE: usize = 128;

pub(in crate::api) async fn look<S: Services>(api: &Arc<Api<S>>, library: String) -> bool {
    let state = Arc::clone(api);
    let named = library.clone();
    let looked = api
        .db(move |store| {
            let Some(helper) = &state.prepare.helper else {
                return Ok(None);
            };
            let read = |files: Vec<PathBuf>| -> Told { recordings(helper, files).ok() };
            let files = state.library_files();
            S::Audiobooks::scan::<S::FolderAudio>(store, files.job(&library), read, AT_ONCE, now()).map(Some)
        })
        .await;
    match looked {
        Ok(Some(report)) => {
            if report.changed {
                api.folders.clear();
                api.home.libraries_changed();
                tracing::info!(
                    library = named,
                    files = report.found,
                    "the audiobooks of a library changed"
                );
            }
            report.remaining > 0
        }
        Ok(None) | Err(Error::Failure(_)) => false,
        Err(error) => {
            tracing::warn!(library = named, %error, "the audiobooks of a library could not be read");
            false
        }
    }
}
