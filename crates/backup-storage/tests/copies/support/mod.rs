pub(crate) mod shelf;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use sha2::{Digest as _, Sha256};
use shelf::Shelf;
use wordperch_backup_storage::{Pace, fetch, find, send, tidy};
use wordperch_backup_storage_api::{Fetched, Found, Job, Last, Problem, Sent, Set, Storage, Watch};
use wordperch_crypto::copies::{RecoveryKey, SetKey};
use wordperch_crypto::tink::Keyset;
use wordperch_crypto::tokens::to_hex;
use wordperch_store::snapshot::{self, MANIFEST_FILE, Manifest, Original};
use wordperch_store::{DATABASE_FILE, Error, Store, migrate};

pub(crate) const AT_ONCE: Pace = Pace::of(&[Duration::ZERO, Duration::ZERO, Duration::ZERO]);

#[derive(Default)]
pub(crate) struct Progress(pub(crate) Mutex<Vec<(u64, u64)>>);

impl Watch for Progress {
    fn moved(&self, done: u64, total: u64) {
        self.0.lock().expect("a lock").push((done, total));
    }
}

pub(crate) struct Server {
    pub(crate) dir: tempfile::TempDir,
    pub(crate) recovery: RecoveryKey,
    pub(crate) set: Set,
    pub(crate) former: Vec<Set>,
    pub(crate) keyset: Keyset,
    pub(crate) last: Option<Last>,
    pub(crate) number: i64,
}

pub(crate) fn set(recovery: &RecoveryKey, id: &str) -> Set {
    Set {
        id: id.to_owned(),
        key: SetKey::new(recovery, id).expect("a key"),
    }
}

fn digest(bytes: &[u8]) -> String {
    to_hex(&Sha256::digest(bytes))
}

impl Server {
    pub(crate) fn new(id: char) -> Self {
        let recovery = RecoveryKey::generate().expect("a key");
        Self {
            dir: tempfile::tempdir().expect("a folder"),
            set: set(&recovery, &id.to_string().repeat(32)),
            recovery,
            former: Vec::new(),
            keyset: Keyset::generate().expect("a keyset"),
            last: None,
            number: 0,
        }
    }

    pub(crate) fn real_backup(&self, name: &str, books: &[&[u8]]) -> PathBuf {
        let state = self.dir.path().join(format!("state-{name}"));
        let assets = self.dir.path().join("assets");
        fs::create_dir_all(assets.join("originals")).expect("a folder");
        fs::create_dir_all(&state).expect("a folder");
        migrate(&state, &assets).expect("a database");
        let store = Store::open(state.join(DATABASE_FILE)).expect("a store");
        store
            .write(|tx| {
                tx.execute("INSERT INTO library_series(id) VALUES('series')", [])?;
                for book in books {
                    let sha = digest(book);
                    fs::write(assets.join("originals").join(format!("{sha}.epub")), book).expect("a book");
                    tx.execute(
                        "INSERT INTO reading_edition(id,series_id,source_sha256,text_version)
                         VALUES(?,'series',?,'wp-epub-text-1')",
                        [&sha, &sha],
                    )?;
                }
                Ok::<_, Error>(())
            })
            .expect("books");
        let folder = self.dir.path().join(name);
        snapshot::write(&store, &folder, Some(&assets), &mut |_, _| true, &|| {
            "2026-12-23T03:00:00Z".to_owned()
        })
        .expect("a backup");
        folder
    }

    pub(crate) fn small_backup(&self, name: &str, database: &[u8], books: &[&[u8]]) -> PathBuf {
        let folder = self.dir.path().join(name);
        fs::create_dir_all(folder.join("originals")).expect("a folder");
        fs::write(folder.join(DATABASE_FILE), database).expect("a database");
        let originals = books.iter().map(|book| {
            let sha256 = digest(book);
            fs::write(folder.join("originals").join(format!("{sha256}.epub")), book).expect("a book");
            Original {
                sha256,
                bytes: u64::try_from(book.len()).expect("a size"),
            }
        });
        let manifest = Manifest {
            format: 2,
            schema: 116,
            sha256: digest(database),
            bytes: u64::try_from(database.len()).expect("a size"),
            captured_at: "2026-12-23T03:00:00Z".to_owned(),
            originals: originals.collect(),
        };
        fs::write(folder.join(MANIFEST_FILE), manifest.to_text()).expect("a manifest");
        folder
    }

    pub(crate) async fn send(&mut self, storage: &dyn Storage, backup: &Path, made_at: i64) -> Result<Sent, Problem> {
        self.watched(storage, backup, made_at, &Progress::default()).await
    }

    pub(crate) async fn watched(
        &mut self,
        storage: &dyn Storage,
        backup: &Path,
        made_at: i64,
        watch: &dyn Watch,
    ) -> Result<Sent, Problem> {
        self.number += 1;
        let job = Job {
            set: &self.set,
            backup,
            name: backup.file_name().and_then(|name| name.to_str()).expect("a name"),
            made_at,
            number: self.number,
            last: self.last.as_ref(),
            keyset: &self.keyset,
            watch,
        };
        let sent = send(storage, job, AT_ONCE).await?;
        self.last = Some(sent.last.clone());
        Ok(sent)
    }

    pub(crate) async fn tidy(&self, storage: &dyn Storage, sent: &Sent) -> Result<Vec<String>, Problem> {
        tidy(storage, &self.set, &self.former, sent, AT_ONCE).await
    }

    pub(crate) async fn night(&mut self, storage: &Shelf, day: i64, books: &[&[u8]]) -> Sent {
        storage.days(day);
        let backup = self.small_backup(&format!("night-{day}"), format!("day {day}").as_bytes(), books);
        let sent = self.send(storage, &backup, day * 86_400).await.expect("sent");
        let emptied = self.tidy(storage, &sent).await.expect("tidied");
        self.former.retain(|set| !emptied.contains(&set.id));
        sent
    }

    pub(crate) async fn found(&self, storage: &dyn Storage) -> Result<Vec<Found>, Problem> {
        find(storage, &self.recovery, AT_ONCE).await
    }

    pub(crate) async fn fetched(&self, storage: &dyn Storage, copy: &str) -> Result<Fetched, Problem> {
        let into = self.dir.path().join("backups");
        fetch(storage, &self.recovery, copy, &into, &Progress::default(), AT_ONCE).await
    }
}
