use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::time::Instant;
use wordperch_audiobooks_api::{Audiobooks as _, Told};
use wordperch_content::audiobook::recordings;
use wordperch_folders_api::Folders as _;
use wordperch_store::{Error, now};

use crate::Services;
use crate::api::Api;
use crate::api::catalog::native;

const AT_ONCE: usize = 128;
const RESTS: u32 = 4;
const APART: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
pub(super) struct Asked(Mutex<HashMap<String, Option<Instant>>>);

impl Asked {
    fn all(&self) -> MutexGuard<'_, HashMap<String, Option<Instant>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begins(&self, library: &str) -> bool {
        let mut all = self.all();
        let rests = match all.get(library) {
            None => false,
            Some(None) => true,
            Some(Some(ended)) => ended.elapsed() < APART,
        };
        if !rests {
            all.insert(library.to_owned(), None);
        }
        !rests
    }

    fn ends(&self, library: String) {
        self.all().insert(library, Some(Instant::now()));
    }
}

pub(super) fn look_now<S: Services>(api: &Arc<Api<S>>, library: String) {
    if !api.audiobooks.asked.begins(&library) {
        return;
    }
    let api = Arc::clone(api);
    tokio::spawn(async move {
        while look(&api, library.clone()).await {}
        api.audiobooks.asked.ends(library);
    });
}

#[derive(Debug, Default)]
pub(in crate::api) struct Rounds {
    rests: u32,
    known: HashSet<String>,
}

impl Rounds {
    pub(in crate::api) async fn look<S: Services>(&mut self, api: &Arc<Api<S>>) -> bool {
        let Ok(sections) = api.db(|store| store.read(S::Folders::sections)).await else {
            return false;
        };
        let due = self.rests == 0;
        let mut more = false;
        for section in sections {
            if self.known.insert(section.id.clone()) || due {
                more |= look(api, section.id).await;
            }
        }
        self.rests = match self.rests.checked_sub(1) {
            _ if more => 0,
            Some(left) => left,
            None => RESTS,
        };
        more
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub(in crate::api) struct Looked {
    pub(in crate::api) changed: bool,
    more: bool,
}

pub(in crate::api) async fn look<S: Services>(api: &Arc<Api<S>>, library: String) -> bool {
    let found = looked(api, library).await;
    if found.changed {
        native::arrived(api).await;
    }
    found.more
}

pub(in crate::api) async fn looked<S: Services>(api: &Arc<Api<S>>, library: String) -> Looked {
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
                tracing::info!(
                    library = named,
                    files = report.found,
                    "the audiobooks of a library changed"
                );
            }
            Looked {
                changed: report.changed,
                more: report.remaining > 0,
            }
        }
        Ok(None) | Err(Error::Failure(_)) => Looked::default(),
        Err(error) => {
            tracing::warn!(library = named, %error, "the audiobooks of a library could not be read");
            Looked::default()
        }
    }
}
