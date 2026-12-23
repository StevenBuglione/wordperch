use std::collections::BTreeSet;
use std::io::BufWriter;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use wordperch_artifacts::checksum;
use wordperch_artifacts::download::{Downloader, Received};

use crate::files::{Digests, random_name};
use crate::progress::{Install, Phase};
use crate::recipes::document::Addresses;

const FOLDER: &str = "agent-programs";
const LARGEST: u64 = 512 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub source: String,
    pub sha256: String,
}

#[derive(Debug)]
pub struct ProgramCache {
    folder: PathBuf,
    addresses: Addresses,
    largest: u64,
    digests: Digests,
    turn: tokio::sync::Mutex<()>,
}

#[derive(Debug, Clone)]
pub enum Placed {
    File(PathBuf),
    Download(Pin),
}

#[derive(Debug, Clone)]
pub struct Supply {
    pub cache: Arc<ProgramCache>,
    pub program: Placed,
    pub extras: Vec<Pin>,
}

struct Partial(PathBuf);

impl Drop for Partial {
    fn drop(&mut self) {
        drop(std::fs::remove_file(&self.0));
    }
}

impl Supply {
    pub(crate) async fn fetch(&self, install: &Install) -> Result<Vec<u8>, String> {
        let mut before = 0u64;
        for extra in &self.extras {
            let received = |count, _| {
                install.reach(Phase::Downloading {
                    received: before.saturating_add(count),
                    total: None,
                });
            };
            let path = self.cache.get(extra, &received).await?;
            before = before.saturating_add(tokio::fs::metadata(path).await.map_or(0, |meta| meta.len()));
        }
        match &self.program {
            Placed::File(path) => {
                let real = tokio::fs::canonicalize(path).await.map_err(|e| e.to_string())?;
                tokio::fs::read(real).await.map_err(|e| e.to_string())
            }
            Placed::Download(pin) => {
                let received = |count, total: Option<u64>| {
                    install.reach(Phase::Downloading {
                        received: before.saturating_add(count),
                        total: total.map(|total| before.saturating_add(total)),
                    });
                };
                let path = self.cache.get(pin, &received).await?;
                tokio::fs::read(path).await.map_err(|e| e.to_string())
            }
        }
    }
}

impl ProgramCache {
    pub(crate) fn new(state: &Path) -> Self {
        Self {
            folder: state.join(FOLDER),
            addresses: Addresses::Official,
            largest: LARGEST,
            digests: Digests::default(),
            turn: tokio::sync::Mutex::new(()),
        }
    }

    pub(crate) fn allowing_loopback_for_tests(mut self) -> Self {
        self.addresses = Addresses::LoopbackForTests;
        self
    }

    pub(crate) fn at_most(mut self, largest: u64) -> Self {
        self.largest = largest;
        self
    }

    pub fn read(&self, sha256: &str) -> Result<Vec<u8>, String> {
        let bytes = std::fs::read(self.folder.join(sha256)).map_err(|e| e.to_string())?;
        if checksum::matches(&bytes, sha256) {
            Ok(bytes)
        } else {
            Err("A downloaded file changed on this server".to_owned())
        }
    }

    pub async fn get(&self, pin: &Pin, received: Received<'_>) -> Result<PathBuf, String> {
        let _turn = self.turn.lock().await;
        let path = self.folder.join(&pin.sha256);
        if self.digests.matches(&path, &pin.sha256) {
            return Ok(path);
        }
        self.prepare()?;
        let partial = Partial(self.folder.join(random_name("partial-")));
        received(0, None);
        self.save(pin, &partial.0, received).await?;
        std::fs::rename(&partial.0, &path).map_err(|e| e.to_string())?;
        Ok(path)
    }

    fn prepare(&self) -> Result<(), String> {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.folder)
            .map_err(|e| e.to_string())?;
        let meta = std::fs::symlink_metadata(&self.folder).map_err(|e| e.to_string())?;
        if meta.is_dir() {
            Ok(())
        } else {
            Err("The folder for downloaded programs must be a real folder".to_owned())
        }
    }

    async fn save(&self, pin: &Pin, partial: &Path, received: Received<'_>) -> Result<(), String> {
        let mut downloader = Downloader::new().map_err(|fault| fault.message())?;
        if self.addresses == Addresses::LoopbackForTests {
            downloader = downloader.allowing_loopback_http_for_tests();
        }
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(partial)
            .map_err(|e| e.to_string())?;
        let mut out = BufWriter::with_capacity(1 << 20, file);
        downloader
            .fetch(&pin.source, &pin.sha256, self.largest, &mut out, received)
            .await
            .map_err(|fault| fault.message())?;
        let file = out.into_inner().map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())
    }

    pub(crate) async fn keep_only(&self, wanted: &BTreeSet<String>) {
        let _turn = self.turn.lock().await;
        let Ok(entries) = std::fs::read_dir(&self.folder) else {
            return;
        };
        for entry in entries.flatten() {
            let kept = entry.file_name().to_str().is_some_and(|name| wanted.contains(name));
            if !kept {
                drop(std::fs::remove_file(entry.path()));
            }
        }
    }
}
