use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use wordperch_manager_api::{Code, Problem, Release};

use crate::bundle::{MANIFEST, Manifest};
use crate::files::{read_record, write_record};
use crate::{Host, Installer, failed};

const FORMAT: u32 = 1;
const FAILED: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Installation {
    pub(crate) format: u32,
    pub(crate) complete: bool,
    pub(crate) port: u16,
    pub(crate) own_key: Option<String>,
    pub(crate) command: Option<PathBuf>,
    pub(crate) units: Vec<PathBuf>,
    pub(crate) releases: Vec<Release>,
    pub(crate) manager: Option<Release>,
    pub(crate) previous: Option<Previous>,
    pub(crate) went_back_from: Option<Release>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) source: Option<Source>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) failed: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) took_over: Option<crate::takeover::TookOver>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) waiting: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Source {
    Folder(PathBuf),
    Releases(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Previous {
    pub(crate) release: Release,
    pub(crate) backup: Option<String>,
    #[serde(default)]
    pub(crate) since: i64,
}

impl Installation {
    pub(crate) fn new(port: u16, own_key: Option<String>) -> Self {
        Self {
            format: FORMAT,
            complete: false,
            port,
            own_key,
            command: None,
            units: Vec::new(),
            releases: Vec::new(),
            manager: None,
            previous: None,
            went_back_from: None,
            source: None,
            failed: Vec::new(),
            took_over: None,
            waiting: Vec::new(),
        }
    }

    pub(crate) fn add(&mut self, release: &Release) {
        self.releases.retain(|held| held.name != release.name);
        self.releases.push(release.clone());
    }

    pub(crate) fn set_aside(&mut self, release: &Release) {
        self.failed.retain(|name| *name != release.name);
        self.failed.push(release.name.clone());
        let over = self.failed.len().saturating_sub(FAILED);
        self.failed.drain(..over);
    }

    pub(crate) fn release(&self, name: &str) -> Option<&Release> {
        self.releases.iter().find(|held| held.name == name)
    }
}

pub(crate) fn unreadable(what: &str, error: &dyn std::fmt::Display) -> Problem {
    Problem::new(Code::RecordUnreadable, format!("WordPerch can't read {what}: {error}."))
}

impl<H: Host> Installer<H> {
    pub(crate) fn record(&self) -> Result<Option<Installation>, Problem> {
        let path = self.place.record();
        let found: Option<Installation> =
            read_record(&path).map_err(|error| unreadable(&path.display().to_string(), &error))?;
        match found {
            Some(record) if record.format > FORMAT => {
                Err(unreadable(&path.display().to_string(), &"a newer manager wrote it"))
            }
            found => Ok(found),
        }
    }

    pub(crate) fn installed(&self) -> Result<Installation, Problem> {
        self.record()?
            .filter(|record| record.complete)
            .ok_or_else(|| self.not_installed())
    }

    pub(crate) fn not_installed(&self) -> Problem {
        Problem::new(
            Code::NotInstalled,
            format!("WordPerch isn't installed in {}.", self.place.shown()),
        )
    }

    pub(crate) fn save(&self, record: &Installation) -> Result<(), Problem> {
        write_record(&self.place.record(), record).map_err(|error| failed("save its records", &error))
    }

    pub(crate) fn current(&self, record: &Installation) -> Result<Release, Problem> {
        let link = self.place.current();
        let target = std::fs::read_link(&link).map_err(|error| unreadable("which version runs", &error))?;
        target
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| record.release(name))
            .cloned()
            .ok_or_else(|| unreadable("which version runs", &"the link names a version it didn't install"))
    }

    pub(crate) fn manifest(&self, release: &Release) -> Result<Manifest, Problem> {
        let path = self.place.release(&release.name).join(MANIFEST);
        let text = std::fs::read(&path).map_err(|error| unreadable(&path.display().to_string(), &error))?;
        Manifest::parse(&text).map_err(|error| unreadable(&path.display().to_string(), &error))
    }
}
