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

fn heard(files: &[Opened<'_>], read: &impl Fn(Vec<PathBuf>) -> Told) -> Vec<Option<Recording>> {
    let together = read(files.iter().map(|opened| path(&opened.file)).collect());
    if let Some(told) = together
        && told.len() == files.len()
    {
        return told;
    }
    let alone = files
        .iter()
        .map(|opened| read(vec![path(&opened.file)]).and_then(|mut told| told.pop()).flatten());
    alone.collect()
}

fn known(db: &Connection, connection: &str) -> Result<BTreeMap<String, String>> {
    let mut query = db.prepare("SELECT path,stamp FROM audiobook_file WHERE connection_id=?")?;
    let known = query.query_map([connection], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(known.collect::<rusqlite::Result<_>>()?)
}

fn keep(db: &Connection, connection: &str, files: &[Opened<'_>], told: &[Option<Recording>]) -> Result<()> {
    let mut insert = db.prepare(
        "INSERT INTO audiobook_file(connection_id,path,stamp,bytes,mark,told) VALUES(?,?,?,?,?,?)
         ON CONFLICT(connection_id,path) DO UPDATE SET stamp=excluded.stamp,bytes=excluded.bytes,mark=excluded.mark,
            told=excluded.told,placed=0",
    )?;
    for (opened, told) in files.iter().zip(told) {
        let told = told.as_ref().map(serde_json::to_string).transpose();
        insert.execute(params![
            connection,
            opened.asked.path,
            opened.asked.stamp,
            opened.bytes,
            opened.mark,
            told.map_err(|_| Error::Failure("invalid_audiobook"))?,
        ])?;
    }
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
        .filter(|file| known.get(&file.path) != Some(&file.stamp))
        .collect();
    let mut report = Report {
        found: files.len(),
        remaining: new.len().saturating_sub(budget),
        ..Report::default()
    };
    for some in new.get(..budget.min(new.len())).unwrap_or_default().chunks(AT_ONCE) {
        let opened: Vec<Opened<'_>> = some.iter().filter_map(|file| opened::<F>(&folder, file)).collect();
        let told = heard(&opened, read);
        store.write(|tx| keep(tx, job.connection, &opened, &told))?;
        report.read += opened.len();
    }
    if report.remaining == 0 {
        let pictures: Vec<String> = pictures.into_iter().map(|file| file.path).collect();
        report.changed = store.write(|tx| settle::run(tx, job.connection, &files, &pictures, now))?;
    }
    Ok(report)
}
