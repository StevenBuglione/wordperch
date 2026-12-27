use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::os::fd::AsRawFd as _;
use std::path::PathBuf;
use std::sync::Mutex;

use rusqlite::{Connection, params};
use sha2::{Digest as _, Sha256};
use wordperch_audiobooks_api::{Report, Told};
use wordperch_content::audiobook::Recording;
use wordperch_content::blocks::hex;
use wordperch_folders_api::Job;
use wordperch_folders_api::audio::{Audio, AudioFile, is_audio};
use wordperch_store::{Error, Result, Sqlite, Store};

use crate::settle;

static SCAN: Mutex<()> = Mutex::new(());

const AT_ONCE: usize = 16;
const ENDS: u64 = 64 << 10;

#[derive(Debug, Default)]
struct Known {
    stamp: String,
    tried: Option<String>,
    tries: i64,
    tried_at: i64,
}

const fn wait_after(tries: i64) -> Option<i64> {
    match tries {
        ..=1 => Some(60),
        2 => Some(600),
        3 => Some(3_600),
        4 => Some(86_400),
        _ => None,
    }
}

impl Known {
    fn is_due(&self, stamp: &str, now: i64) -> bool {
        if self.tried.as_deref() == Some(stamp) {
            return wait_after(self.tries).is_some_and(|wait| now.saturating_sub(self.tried_at) >= wait);
        }
        self.stamp != stamp
    }
}

enum Heard {
    Told(Option<Box<Recording>>),
    Failed,
}

struct Opened<'a> {
    file: File,
    asked: &'a AudioFile,
    bytes: i64,
    mark: String,
}

fn mark(file: &File, bytes: u64) -> std::io::Result<String> {
    let mut hash = Sha256::new().chain_update(bytes.to_be_bytes());
    let mut file = file;
    for start in [0, bytes.saturating_sub(ENDS)] {
        let mut end = Vec::new();
        file.seek(SeekFrom::Start(start))?;
        file.take(ENDS).read_to_end(&mut end)?;
        hash.update(&end);
    }
    file.seek(SeekFrom::Start(0))?;
    Ok(hex(hash.finalize().get(..16).unwrap_or_default()))
}

fn opened<'a, F: Audio<Sqlite>>(folder: &File, asked: &'a AudioFile) -> Option<Opened<'a>> {
    let (file, stamp) = F::audio_file(folder, &asked.path).ok()?;
    let bytes = file.metadata().ok()?.len();
    (stamp == asked.stamp).then_some(())?;
    Some(Opened {
        mark: mark(&file, bytes).ok()?,
        bytes: i64::try_from(bytes).ok()?,
        file,
        asked,
    })
}

fn path(file: &File) -> PathBuf {
    PathBuf::from(format!("/proc/{}/fd/{}", std::process::id(), file.as_raw_fd()))
}

fn heard(files: &[Opened<'_>], read: &impl Fn(Vec<PathBuf>) -> Told) -> Vec<Heard> {
    let together = read(files.iter().map(|opened| path(&opened.file)).collect());
    if let Some(told) = together
        && told.len() == files.len()
    {
        return told.into_iter().map(|told| Heard::Told(told.map(Box::new))).collect();
    }
    let alone = files.iter().map(|opened| {
        let told = read(vec![path(&opened.file)]).and_then(|mut told| told.pop());
        told.map_or(Heard::Failed, |told| Heard::Told(told.map(Box::new)))
    });
    alone.collect()
}

fn known(db: &Connection, connection: &str) -> Result<BTreeMap<String, Known>> {
    let mut query = db.prepare("SELECT path,stamp,tried,tries,tried_at FROM audiobook_file WHERE connection_id=?")?;
    let known = query.query_map([connection], |r| {
        let known = Known {
            stamp: r.get(1)?,
            tried: r.get(2)?,
            tries: r.get(3)?,
            tried_at: r.get::<_, Option<i64>>(4)?.unwrap_or_default(),
        };
        Ok((r.get(0)?, known))
    })?;
    Ok(known.collect::<rusqlite::Result<_>>()?)
}

fn keep(db: &Connection, connection: &str, opened: &Opened<'_>, told: Option<&Recording>) -> Result<()> {
    let told = told.map(serde_json::to_string).transpose();
    db.prepare_cached(
        "INSERT INTO audiobook_file(connection_id,path,stamp,bytes,mark,told) VALUES(?,?,?,?,?,?)
         ON CONFLICT(connection_id,path) DO UPDATE SET stamp=excluded.stamp,bytes=excluded.bytes,mark=excluded.mark,
            told=excluded.told,placed=0,tried=NULL,tries=0,tried_at=NULL",
    )?
    .execute(params![
        connection,
        opened.asked.path,
        opened.asked.stamp,
        opened.bytes,
        opened.mark,
        told.map_err(|_| Error::Failure("invalid_audiobook"))?,
    ])?;
    Ok(())
}

fn failed(db: &Connection, connection: &str, opened: &Opened<'_>, before: Option<&Known>, now: i64) -> Result<()> {
    let stamp = &opened.asked.stamp;
    let again = before.filter(|known| known.tried.as_ref() == Some(stamp));
    let tries = again.map_or(1, |known| known.tries.saturating_add(1));
    if before.is_none() || wait_after(tries).is_none() {
        keep(db, connection, opened, None)?;
    }
    db.prepare_cached("UPDATE audiobook_file SET tried=?,tries=?,tried_at=? WHERE connection_id=? AND path=?")?
        .execute(params![stamp, tries, now, connection, opened.asked.path])?;
    Ok(())
}

pub(crate) fn run<F: Audio<Sqlite>>(
    store: &Store,
    job: Job<'_>,
    read: &impl Fn(Vec<PathBuf>) -> Told,
    budget: usize,
    now: i64,
) -> Result<Report> {
    let _one = SCAN.lock().map_err(|_| Error::Failure("scan_unavailable"))?;
    let folder = store.read(|db| F::audio_folder(db, job))?;
    let (files, pictures): (Vec<AudioFile>, Vec<AudioFile>) = F::audio_files(&folder)?
        .into_iter()
        .partition(|file| is_audio(&file.path));
    let known = store.read(|db| known(db, job.connection))?;
    let new: Vec<&AudioFile> = files
        .iter()
        .filter(|file| known.get(&file.path).is_none_or(|known| known.is_due(&file.stamp, now)))
        .collect();
    let mut report = Report {
        found: files.len(),
        remaining: new.len().saturating_sub(budget),
        ..Report::default()
    };
    for some in new.get(..budget.min(new.len())).unwrap_or_default().chunks(AT_ONCE) {
        let opened: Vec<Opened<'_>> = some.iter().filter_map(|file| opened::<F>(&folder, file)).collect();
        let heard = heard(&opened, read);
        store.write(|tx| {
            opened.iter().zip(&heard).try_for_each(|(opened, heard)| match heard {
                Heard::Told(told) => keep(tx, job.connection, opened, told.as_deref()),
                Heard::Failed => failed(tx, job.connection, opened, known.get(&opened.asked.path), now),
            })
        })?;
        report.read += opened.len();
    }
    if report.remaining == 0 {
        let pictures: Vec<String> = pictures.into_iter().map(|file| file.path).collect();
        report.changed = store.write(|tx| settle::run(tx, job.connection, &files, &pictures, now))?;
    }
    Ok(report)
}
