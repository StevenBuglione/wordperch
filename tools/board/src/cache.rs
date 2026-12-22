use std::collections::BTreeMap;
use std::fs::File;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::fetch;
use crate::github::Transport;
use crate::model::Card;

const SECONDS_KEPT: u64 = 180;
const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
pub(crate) struct Snapshot {
    format: u32,
    pub(crate) taken: u64,
    pub(crate) cards: BTreeMap<u64, Card>,
    #[serde(skip)]
    pub(crate) unreachable: Option<String>,
}

pub(crate) struct Cache {
    folder: PathBuf,
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

impl Cache {
    pub(crate) fn open() -> anyhow::Result<Self> {
        let base = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|home| home.join(".cache")))
            .context("no home folder for the board's cache")?;
        Ok(Self::at(base.join("wordperch/board")))
    }

    pub(crate) const fn at(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn file(&self) -> PathBuf {
        self.folder.join("open.json")
    }

    fn kept(&self) -> Option<Snapshot> {
        let text = std::fs::read(self.file()).ok()?;
        serde_json::from_slice(&text)
            .ok()
            .filter(|s: &Snapshot| s.format == FORMAT)
    }

    pub(crate) fn snapshot(&self, github: &impl Transport, fresh: bool) -> anyhow::Result<Snapshot> {
        let kept = self.kept();
        if let Some(kept) = kept
            .as_ref()
            .filter(|k| !fresh && now().saturating_sub(k.taken) < SECONDS_KEPT)
        {
            return Ok(Snapshot {
                format: FORMAT,
                taken: kept.taken,
                cards: kept.cards.clone(),
                unreachable: None,
            });
        }
        match fetch::cards(github, "OPEN") {
            Ok(cards) => {
                let snapshot = Snapshot {
                    format: FORMAT,
                    taken: now(),
                    cards,
                    unreachable: None,
                };
                drop(self.keep(&snapshot));
                Ok(snapshot)
            }
            Err(problem) => match kept {
                Some(old) if !fresh => Ok(Snapshot {
                    unreachable: Some(problem.to_string()),
                    ..old
                }),
                _ => Err(problem),
            },
        }
    }

    fn keep(&self, snapshot: &Snapshot) -> anyhow::Result<()> {
        std::fs::create_dir_all(&self.folder)?;
        let partial = self.folder.join(format!("open.{}.json", std::process::id()));
        std::fs::write(&partial, serde_json::to_vec(snapshot)?)?;
        std::fs::rename(&partial, self.file())?;
        Ok(())
    }

    pub(crate) fn forget(&self) {
        drop(std::fs::remove_file(self.file()));
    }

    pub(crate) fn lock(&self) -> anyhow::Result<File> {
        std::fs::create_dir_all(&self.folder).with_context(|| format!("creating {}", self.folder.display()))?;
        let file = File::create(self.folder.join("write.lock"))?;
        file.lock().context("waiting for another board command")?;
        Ok(file)
    }
}
