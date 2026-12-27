use std::collections::BTreeSet;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use wordperch_manager_api::{Code, Problem, Release};

use super::{FORMAT, damaged};

const MAX_FILES: usize = 20_000;
const MOST_NEWS: usize = 12;
const LONGEST_NEWS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub format: u32,
    pub version: String,
    pub build: u32,
    pub commit: String,
    pub system: String,
    pub processor: String,
    pub glibc: String,
    pub database: Database,
    pub manager: Packed,
    pub files_archive: Packed,
    pub files: Vec<Listed>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub whats_new: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Database {
    pub oldest: u64,
    pub newest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Packed {
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub program: bool,
}

impl Database {
    pub(crate) fn opens(self, database: Option<u64>) -> bool {
        database.is_none_or(|version| (self.oldest..=self.newest).contains(&version))
    }
}

#[derive(Deserialize)]
struct Format {
    format: u32,
}

impl Manifest {
    pub fn parse(text: &[u8]) -> Result<Self, Problem> {
        let format: Format = serde_json::from_slice(text).map_err(|_| damaged("its manifest can't be read"))?;
        if format.format > FORMAT {
            return Err(Problem::new(
                Code::BundleTooNew,
                format!(
                    "The bundle has format {}, and this manager knows {FORMAT}.",
                    format.format
                ),
            ));
        }
        let manifest: Self = serde_json::from_slice(text).map_err(|_| damaged("its manifest can't be read"))?;
        if manifest.is_sound() {
            Ok(manifest)
        } else {
            Err(damaged("its manifest names something it can't hold"))
        }
    }

    fn is_sound(&self) -> bool {
        let mut seen = BTreeSet::new();
        let word = |text: &str, most: usize| {
            (1..=most).contains(&text.len())
                && text
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
                && !text.starts_with(['.', '-'])
        };
        self.format == FORMAT
            && word(&self.version, 40)
            && word(&self.commit, 64)
            && self.database.oldest <= self.database.newest
            && self.files.len() <= MAX_FILES
            && is_news(&self.whats_new)
            && self
                .files
                .iter()
                .all(|file| inside(&file.path) && seen.insert(&file.path))
    }

    pub fn name(&self) -> String {
        let archive = self.files_archive.sha256.get(..12).unwrap_or("unknown");
        format!("{}-{}-{archive}", self.version, self.build)
    }

    pub fn release(&self, local_build: bool) -> Release {
        Release {
            name: self.name(),
            version: self.version.clone(),
            build: self.build,
            commit: self.commit.clone(),
            local_build,
        }
    }

    pub fn unpacked_bytes(&self) -> u64 {
        self.files
            .iter()
            .fold(self.manager.bytes, |total, file| total.saturating_add(file.bytes))
    }

    pub fn check_computer(&self) -> Result<(), Problem> {
        let (system, processor) = (std::env::consts::OS, std::env::consts::ARCH);
        if self.system == system && self.processor == processor {
            return Ok(());
        }
        Err(Problem::new(
            Code::BundleForAnotherComputer,
            format!(
                "The bundle is for {} on {}, and this computer has {system} on {processor}.",
                self.system, self.processor
            ),
        ))
    }

    pub fn opens(&self, database: Option<u64>) -> bool {
        self.database.opens(database)
    }

    pub(crate) fn listed(&self, path: &str) -> Option<&Listed> {
        self.files.iter().find(|file| file.path == path)
    }
}

pub(crate) fn is_news(lines: &[String]) -> bool {
    let sentence = |line: &String| {
        !line.trim().is_empty() && line.chars().count() <= LONGEST_NEWS && !line.chars().any(char::is_control)
    };
    lines.len() <= MOST_NEWS && lines.iter().all(sentence)
}

pub(crate) fn inside(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 1024
        && !path.contains(['\0', '\\'])
        && !path.ends_with('/')
        && !path.contains("//")
        && Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        && !path.split('/').any(|part| part == ".")
}

pub(crate) fn order(manifest: &Release, installed: &Release) -> std::cmp::Ordering {
    (numbers(&manifest.version), manifest.build).cmp(&(numbers(&installed.version), installed.build))
}

fn numbers(version: &str) -> (Vec<u64>, bool, String) {
    let (numbers, tag) = version.split_once('-').unwrap_or((version, ""));
    let numbers = numbers.split('.').map(|part| part.parse().unwrap_or(0)).collect();
    (numbers, tag.is_empty(), tag.to_owned())
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::*;

    fn release(version: &str, build: u32) -> Release {
        Release {
            name: "n".into(),
            version: version.into(),
            build,
            commit: "c".into(),
            local_build: true,
        }
    }

    #[test]
    fn versions_order_as_people_expect() {
        let at = |a: (&str, u32), b: (&str, u32)| order(&release(a.0, a.1), &release(b.0, b.1));
        assert_eq!(at(("0.10.0", 1), ("0.9.0", 900)), Ordering::Greater);
        assert_eq!(at(("0.1.0", 11), ("0.1.0", 9)), Ordering::Greater);
        assert_eq!(at(("0.1.0-beta", 11), ("0.1.0", 9)), Ordering::Less);
        assert_eq!(at(("0.1.0", 9), ("0.1.0", 9)), Ordering::Equal);
    }

    #[test]
    fn a_path_stays_inside_the_release() {
        assert!(inside("web/index.html"));
        for path in [
            "",
            "/etc/passwd",
            "../x",
            "a/../b",
            "a//b",
            "a/",
            "./a",
            "a/./b",
            "a\0b",
            "a\\b",
        ] {
            assert!(!inside(path), "{path:?}");
        }
    }
}
