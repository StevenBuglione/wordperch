use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use wordperch_artifacts::signing::{self, Keys};
use wordperch_manager_api::{Release, Trust};

use crate::bundle::{Bundle, Database, Manifest, digest, is_news, order};

const FORMAT: u32 = 1;
const MOST: usize = 500;
const LONGEST_WHY: usize = 300;
const LONGEST_FILE: usize = 300;
pub(super) const LARGEST: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct List {
    pub format: u32,
    pub number: u64,
    pub releases: Vec<Published>,
    #[serde(default)]
    pub blocked: Vec<Blocked>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Published {
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
    pub name: String,
    pub version: String,
    pub build: u32,
    pub commit: String,
    pub system: String,
    pub processor: String,
    pub database: Database,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub whats_new: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Blocked {
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<u32>,
    pub why: String,
}

fn word(text: &str, most: usize) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_');
    (1..=most).contains(&text.len()) && text.bytes().all(plain) && !text.starts_with(['.', '-'])
}

impl Published {
    pub fn of(file: &str, bundle: &Path, keys: &Keys) -> io::Result<Self> {
        let refused = |why: String| io::Error::other(format!("{}: {why}", bundle.display()));
        let mut opened = Bundle::open(bundle, keys, Trust::Signed).map_err(|problem| refused(problem.message))?;
        opened.check_contents().map_err(|problem| refused(problem.message))?;
        let (sha256, bytes) = digest(std::fs::File::open(bundle)?)?;
        let manifest = opened.manifest;
        let published = Self {
            file: file.to_owned(),
            bytes,
            sha256,
            name: manifest.name(),
            version: manifest.version,
            build: manifest.build,
            commit: manifest.commit,
            system: manifest.system,
            processor: manifest.processor,
            database: manifest.database,
            whats_new: manifest.whats_new,
        };
        if published.is_sound() {
            Ok(published)
        } else {
            Err(refused("the list can't name it".to_owned()))
        }
    }

    fn is_sound(&self) -> bool {
        let part = |part: &str| part == ".." || word(part, 200);
        self.file.len() <= LONGEST_FILE
            && self.file.split('/').all(part)
            && !self.file.ends_with("..")
            && (1..=LARGEST).contains(&self.bytes)
            && self.sha256.len() == 64
            && self.sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            && word(&self.name, 80)
            && word(&self.version, 40)
            && word(&self.commit, 64)
            && self.database.oldest <= self.database.newest
            && is_news(&self.whats_new)
    }

    pub fn release(&self) -> Release {
        Release {
            name: self.name.clone(),
            version: self.version.clone(),
            build: self.build,
            commit: self.commit.clone(),
            local_build: false,
        }
    }

    pub(super) fn is_for_this_computer(&self) -> bool {
        self.system == std::env::consts::OS && self.processor == std::env::consts::ARCH
    }

    pub(super) fn is_in(&self, manifest: &Manifest) -> bool {
        self.release() == manifest.release(false)
    }
}

impl List {
    pub fn of(number: u64, releases: Vec<Published>, blocked: Vec<Blocked>) -> io::Result<Self> {
        let list = Self {
            format: FORMAT,
            number,
            releases,
            blocked,
        };
        list.is_sound()
            .then_some(list)
            .ok_or_else(|| io::Error::other("a list can't hold that"))
    }

    pub(super) fn read(text: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(text).ok().filter(Self::is_sound)
    }

    fn is_sound(&self) -> bool {
        let told = |blocked: &Blocked| {
            word(&blocked.version, 40)
                && !blocked.why.trim().is_empty()
                && blocked.why.chars().count() <= LONGEST_WHY
                && !blocked.why.chars().any(char::is_control)
        };
        self.format == FORMAT
            && self.releases.len() <= MOST
            && self.blocked.len() <= MOST
            && self.releases.iter().all(Published::is_sound)
            && self.blocked.iter().all(told)
    }

    pub(super) fn why_blocked(&self, release: &Release) -> Option<&str> {
        let named = |blocked: &&Blocked| {
            blocked.version == release.version && blocked.build.is_none_or(|build| build == release.build)
        };
        self.blocked.iter().find(named).map(|blocked| blocked.why.as_str())
    }

    pub(super) fn newest(&self, fits: impl Fn(&Published) -> bool) -> Option<&Published> {
        self.releases
            .iter()
            .filter(|published| published.is_for_this_computer() && self.why_blocked(&published.release()).is_none())
            .filter(|published| fits(published))
            .max_by(|a, b| order(&a.release(), &b.release()))
    }
}

fn json<T: DeserializeOwned>(file: &Path) -> io::Result<T> {
    serde_json::from_slice(&std::fs::read(file)?).map_err(io::Error::from)
}

pub fn make(
    bundles: &[PathBuf],
    folder: &str,
    key: &Path,
    before: Option<&Path>,
    blocked: Option<&Path>,
) -> io::Result<List> {
    let key = crate::read_key(key).map_err(|problem| io::Error::other(problem.message))?;
    let only = signing::decode_key(&key).map(|key| (signing::key_id(&key), key.to_vec()));
    let keys: Keys = only.into_iter().collect();
    let mut releases: Vec<Published> = Vec::new();
    for bundle in bundles {
        let name = bundle.file_name().unwrap_or_default().to_string_lossy();
        releases.push(Published::of(&format!("{folder}/{name}"), bundle, &keys)?);
    }
    let mut number = 1;
    let mut withdrawn = Vec::new();
    if let Some(before) = before.map(json::<List>).transpose()? {
        let again = |held: &Published| releases.iter().any(|new| new.name == held.name);
        let held: Vec<Published> = before.releases.into_iter().filter(|held| !again(held)).collect();
        releases.splice(..0, held);
        number = before.number.saturating_add(1);
        withdrawn = before.blocked;
    }
    if let Some(file) = blocked {
        withdrawn = json(file)?;
    }
    List::of(number, releases, withdrawn)
}

pub fn write(list: &List, output: &Path) -> io::Result<()> {
    let mut text = serde_json::to_vec_pretty(list)?;
    text.push(b'\n');
    std::fs::write(output, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn published(version: &str, build: u32) -> Published {
        Published {
            file: format!("../v{version}/wordperch-{build}.tar"),
            bytes: 10,
            sha256: "a".repeat(64),
            name: format!("{version}-{build}-aaaaaaaaaaaa"),
            version: version.to_owned(),
            build,
            commit: "abc".to_owned(),
            system: std::env::consts::OS.to_owned(),
            processor: std::env::consts::ARCH.to_owned(),
            database: Database { oldest: 1, newest: 2 },
            whats_new: Vec::new(),
        }
    }

    fn blocked(version: &str, build: Option<u32>) -> Blocked {
        Blocked {
            version: version.to_owned(),
            build,
            why: "It loses the place in long books.".to_owned(),
        }
    }

    #[test]
    fn the_newest_that_fits_and_is_not_blocked_is_chosen() {
        let mut elsewhere = published("0.9.0", 90);
        elsewhere.processor = "another".to_owned();
        let releases = vec![
            published("0.2.0", 20),
            published("0.10.0", 30),
            published("0.3.0", 25),
            elsewhere,
        ];
        let newest = |blocked| {
            let list = List::of(1, releases.clone(), blocked).unwrap();
            list.newest(|_| true).map(|found| found.build)
        };
        assert_eq!(newest(Vec::new()), Some(30));
        assert_eq!(newest(vec![blocked("0.10.0", None)]), Some(25));
        assert_eq!(
            newest(vec![blocked("0.10.0", Some(29))]),
            Some(30),
            "another build of it"
        );
        assert_eq!(
            newest(vec![blocked("0.10.0", Some(30)), blocked("0.3.0", None)]),
            Some(20)
        );
    }

    #[test]
    fn a_list_names_only_files_beside_or_above_it() {
        for file in ["wordperch.tar", "../v1/wordperch.tar", "v1/wordperch.tar"] {
            let release = Published {
                file: file.to_owned(),
                ..published("0.1.0", 1)
            };
            assert!(List::of(1, vec![release], Vec::new()).is_ok(), "{file}");
        }
        for file in [
            "",
            "/etc/passwd",
            "https://evil.example/x.tar",
            "//evil.example/x.tar",
            "a?b",
            "a/..",
            "%2e/x",
            "a//b",
        ] {
            let release = Published {
                file: file.to_owned(),
                ..published("0.1.0", 1)
            };
            assert!(List::of(1, vec![release], Vec::new()).is_err(), "{file}");
        }
    }
}
