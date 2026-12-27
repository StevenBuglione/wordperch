use std::fs::File;
use std::os::fd::AsRawFd as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use wordperch_content::film::{self, Film};
use wordperch_content::helper::{Helper, HelperError, Limits};
use wordperch_plugins_api::host::PluginVideo;
use wordperch_store::Error;
use wordperch_video_api::{Contents, Films as _, Mark, Source};

use super::index::Trouble;
use crate::Services;
use crate::api::Api;
use crate::api::plugins::blocking;

const MOST_A_ROUND: u32 = 256;
const AT_ONCE: usize = 16;
pub(super) const LIMITS: Limits = Limits {
    timeout: Duration::from_secs(30),
    memory_bytes: 512 << 20,
    cpu_seconds: 30,
    file_bytes: 1 << 20,
    output_bytes: 4 << 20,
};

type Unread = (String, wordperch_video_api::File);

fn halved(helper: &Helper, files: &[PathBuf]) -> Option<Vec<Option<Film>>> {
    match film::read(helper, files.to_vec()) {
        Ok(read) => Some(read),
        Err(HelperError::Start(_)) => None,
        Err(_) if files.len() <= 1 => Some(vec![None; files.len()]),
        Err(_) => {
            let (first, second) = files.split_at(files.len() / 2);
            let mut both = halved(helper, first)?;
            both.extend(halved(helper, second)?);
            Some(both)
        }
    }
}

fn contents(film: Option<Film>) -> Contents {
    let film = film.unwrap_or_default();
    let marks = film.marks.into_iter().map(|mark| Mark {
        start_ms: mark.start_ms,
        title: mark.title,
    });
    Contents {
        duration_ms: film.duration_ms.filter(|length| *length > 0),
        picture: film.picture,
        width: film.width,
        height: film.height,
        sounds: film.sounds,
        marks: marks.collect(),
    }
}

pub(super) fn shared(file: &File) -> PathBuf {
    PathBuf::from(format!("/proc/{}/fd/{}", std::process::id(), file.as_raw_fd()))
}

fn look(helper: &Helper, source: &dyn Source, files: Vec<Unread>) -> Option<Vec<(Unread, Contents)>> {
    let there = files.into_iter().filter_map(|one| {
        let opened = source.open(&one.1.place).ok()?;
        Some((one, opened.file))
    });
    let (asked, open): (Vec<Unread>, Vec<File>) = there.unzip();
    if asked.is_empty() {
        return Some(Vec::new());
    }
    let paths: Vec<PathBuf> = open.iter().map(shared).collect();
    let read = halved(helper, &paths)?;
    drop(open);
    Some(asked.into_iter().zip(read.into_iter().map(contents)).collect())
}

pub(super) async fn plugin<S: Services>(api: &Arc<Api<S>>, plugin: &PluginVideo) -> Result<(), Trouble> {
    let Some(helper) = &api.prepare.helper else {
        return Ok(());
    };
    let helper = Helper::new(helper.program(), LIMITS);
    let id = plugin.id.clone();
    let unread = api
        .db(move |store| store.read(|db| S::Video::unread(db, &id, MOST_A_ROUND)))
        .await?;
    let more = u32::try_from(unread.len()).is_ok_and(|count| count == MOST_A_ROUND);
    let mut any = false;
    for batch in unread.chunks(AT_ONCE) {
        let (helper, source, batch) = (helper.clone(), Arc::clone(&plugin.source), batch.to_vec());
        let Some(read) = blocking(move || Ok(look(&helper, source.as_ref(), batch))).await? else {
            return Err(Error::Internal("the program that reads films could not start").into());
        };
        if read.is_empty() {
            continue;
        }
        any = true;
        let id = plugin.id.clone();
        api.db(move |store| {
            store.write(|tx| {
                let mut all = read.iter();
                all.try_for_each(|((item, file), contents)| S::Video::read(tx, &id, item, file, contents))
            })
        })
        .await?;
    }
    if more && any {
        api.screen.look.notify_one();
    }
    Ok(())
}
