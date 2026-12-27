use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

#[path = "../../../plugins/sdk/rust/src/manifest/backup.rs"]
mod backup;
#[path = "../../../plugins/sdk/rust/src/manifest/declared.rs"]
pub mod declared;
#[path = "../../../plugins/sdk/rust/src/manifest/facts.rs"]
mod facts;
mod harness {
    pub(super) use wordperch_harness_api::HarnessSpec;
}
#[path = "../../../plugins/sdk/rust/src/manifest/music.rs"]
mod music;
#[path = "../../../plugins/sdk/rust/src/manifest/video.rs"]
mod video;
mod voice {
    pub(super) use wordperch_harness_api::{MODEL_SETTING, VoiceSpec};
}

pub use wordperch_harness_api::{HarnessSpec, MODEL_SETTING, VoiceSpec};

pub use backup::{BackupStorageSpec, FOLDER as BACKUP_FOLDER, StorageSigning, Turn};
pub use facts::{BOOK_FIELDS, FactsAbout, FactsKey, FactsSpec, PERSON_FIELDS, identifier_kind};
pub use music::{MusicCapability, MusicControl, MusicList, MusicPlays, MusicSpec};
pub use video::{DRAFT, VideoPart, VideoSpec, VideoWay};

pub use declared::{
    AGENT_HARNESS, BACKGROUND_MUSIC, BACKUP_STORAGE, CONTRACTS, DRAFTS, DataUse, Declared, FACTS, FOLDERS, FoldersSpec,
    KeyHeader, KeyUse, LIBRARY, Payer, Provided, READING_ALOUD, SERVICE, ServiceSpec, SignIn, VIDEO, VOICE_AGENT,
    network_host,
};

pub const API_MAJOR: i32 = 2;
pub const API_MINOR: i32 = 10;

pub const ID_PATTERN: &str = r"[a-z][a-z0-9-]{1,39}(\.[a-z][a-z0-9-]{0,39}){0,4}";
pub const VERSION_PATTERN: &str = r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z.-]+)?";
pub const HOST_PATTERN: &str = r"(\*\.)?[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+";
pub const SETTING_KEY_PATTERN: &str = "[a-z][a-zA-Z0-9_]{0,39}";

pub const STORAGE: &str = "storage";
pub use wordperch_plugins_api::manifest::LIBRARY_READ;
pub const TEXT_READ: &str = "text:read";
pub const NETWORK_PREFIX: &str = "network:";
pub const EVENTS_PREFIX: &str = "events:";
pub const PROVIDE: &str = "library:provide";
pub const MODIFY: &str = "library:write";
pub const KNOWN: &[&str] = &[STORAGE, LIBRARY_READ, TEXT_READ, PROVIDE, MODIFY, SERVICE, FOLDERS];

pub const EVENT_KINDS: &[&str] = &[
    "book.finished",
    "chapter.completed",
    "highlight.created",
    "note.created",
    "quiz.completed",
    "book.added",
];

fn whole(pattern: &str) -> Regex {
    Regex::new(&format!("^(?:{pattern})$")).unwrap_or_else(|_| unreachable!("the patterns are valid"))
}

static ID: LazyLock<Regex> = LazyLock::new(|| whole(ID_PATTERN));
static VERSION: LazyLock<Regex> = LazyLock::new(|| whole(VERSION_PATTERN));
static HOST: LazyLock<Regex> = LazyLock::new(|| whole(HOST_PATTERN));
static SETTING_KEY: LazyLock<Regex> = LazyLock::new(|| whole(SETTING_KEY_PATTERN));

pub(crate) fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: i32,
    #[serde(default)]
    pub api_minor: i32,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub settings: Vec<SettingSpec>,
    #[serde(default)]
    pub provides: Vec<Provided>,
    #[serde(default)]
    pub service: Option<ServiceSpec>,
    #[serde(default)]
    pub data: Option<DataUse>,
    #[serde(default)]
    pub reads: Vec<String>,
    #[serde(default)]
    pub harness: Option<HarnessSpec>,
    #[serde(default)]
    pub voice: Option<VoiceSpec>,
    #[serde(default)]
    pub music: Option<MusicSpec>,
    #[serde(default)]
    pub folders: Option<FoldersSpec>,
    #[serde(default)]
    pub backup_storage: Option<BackupStorageSpec>,
    #[serde(default)]
    pub facts: Option<FactsSpec>,
    #[serde(default)]
    pub video: Option<VideoSpec>,
    #[serde(default)]
    pub main: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SettingSpec {
    pub key: String,
    pub label: String,
    #[serde(default, rename = "type")]
    pub kind: SettingType,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub help: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum SettingType {
    #[default]
    #[serde(rename = "TEXT")]
    Text,
    #[serde(rename = "SECRET")]
    Secret,
    #[serde(rename = "BOOLEAN")]
    Boolean,
}

pub fn known_permission(permission: &str) -> bool {
    if KNOWN.contains(&permission) {
        return true;
    }
    if let Some(kind) = permission.strip_prefix(EVENTS_PREFIX) {
        return EVENT_KINDS.contains(&kind);
    }
    permission
        .strip_prefix(NETWORK_PREFIX)
        .is_some_and(|host| HOST.is_match(host))
}

impl Manifest {
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !ID.is_match(&self.id) {
            out.push("id must be lowercase words separated by dots or dashes".to_owned());
        }
        if self.name.trim().is_empty() || length(&self.name) > 60 {
            out.push("name must be 1 to 60 characters".to_owned());
        }
        if !VERSION.is_match(&self.version) {
            out.push("version must be semantic, such as 1.2.0".to_owned());
        }
        if self.api != API_MAJOR {
            out.push(format!(
                "built for plugin API {}; this server provides {API_MAJOR}",
                self.api
            ));
        } else if !(0..=API_MINOR).contains(&self.api_minor) {
            out.push(format!(
                "built for plugin API {}.{}; this server provides {API_MAJOR}.{API_MINOR}",
                self.api, self.api_minor
            ));
        }
        if self.main.is_some() {
            out.push("main names a Java class; a WebAssembly plugin has none".to_owned());
        }
        if length(&self.description) > 400 {
            out.push("description is limited to 400 characters".to_owned());
        }
        for permission in &self.permissions {
            if !known_permission(permission) {
                out.push(format!("unknown permission '{permission}'"));
            }
        }
        if !distinct(self.permissions.iter()) {
            out.push("permissions repeat".to_owned());
        }
        for setting in &self.settings {
            if !SETTING_KEY.is_match(&setting.key) {
                out.push(format!("setting key '{}' is invalid", setting.key));
            }
            if setting.label.trim().is_empty() || length(&setting.label) > 60 {
                out.push(format!("setting '{}' needs a label of 1 to 60 characters", setting.key));
            }
        }
        if !distinct(self.settings.iter().map(|setting| &setting.key)) {
            out.push("setting keys repeat".to_owned());
        }
        let settings: Vec<&str> = self.settings.iter().map(|setting| setting.key.as_str()).collect();
        out.extend(self.declared(&settings).problems());
        let key = self.facts.as_ref().and_then(|facts| facts.key.as_ref());
        let kept = key.and_then(|key| self.setting(&key.setting));
        if kept.is_some_and(|setting| setting.kind != SettingType::Secret) {
            out.push("the setting facts.key names must have type SECRET".to_owned());
        }
        out
    }

    fn declared<'a>(&'a self, settings: &'a [&'a str]) -> Declared<'a> {
        Declared {
            api_minor: self.api_minor,
            permissions: &self.permissions,
            provides: &self.provides,
            service: self.service.as_ref(),
            data: self.data.as_ref(),
            reads: &self.reads,
            harness: self.harness.as_ref(),
            voice: self.voice.as_ref(),
            music: self.music.as_ref(),
            folders: self.folders.as_ref(),
            backup_storage: self.backup_storage.as_ref(),
            facts: self.facts.as_ref(),
            video: self.video.as_ref(),
            settings,
        }
    }

    pub fn provides(&self, contract: &str) -> bool {
        self.provides.iter().any(|one| one.contract == contract)
    }

    pub fn setting(&self, key: &str) -> Option<&SettingSpec> {
        self.settings.iter().find(|setting| setting.key == key)
    }
}

fn distinct<'a>(items: impl Iterator<Item = &'a String>) -> bool {
    let mut seen = std::collections::HashSet::new();
    items.into_iter().all(|item| seen.insert(item))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(json: &str) -> Manifest {
        serde_json::from_str(json).unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn a_valid_manifest_has_no_problems() {
        let valid = manifest(
            r#"{"id":"fixture.greeter","name":"Greeter","version":"1.0.0-beta.1","api":2,"unknown":1,
                "permissions":["storage","network:*.example.org","events:book.finished"],
                "settings":[{"key":"token","label":"Token","type":"SECRET","required":true}]}"#,
        );
        assert_eq!(valid.problems(), Vec::<String>::new());
        assert_eq!(valid.settings[0].kind, SettingType::Secret);
    }

    #[test]
    fn problems_have_the_api_texts() {
        let bad = manifest(
            r#"{"id":"X","name":" ","version":"01.0.0","api":1,"main":"a.B","description":"",
                "permissions":["network:-bad","events:book.burned","storage","storage"],
                "settings":[{"key":"Bad","label":""},{"key":"Bad","label":"ok"}]}"#,
        );
        assert_eq!(
            bad.problems(),
            [
                "id must be lowercase words separated by dots or dashes",
                "name must be 1 to 60 characters",
                "version must be semantic, such as 1.2.0",
                "built for plugin API 1; this server provides 2",
                "main names a Java class; a WebAssembly plugin has none",
                "unknown permission 'network:-bad'",
                "unknown permission 'events:book.burned'",
                "permissions repeat",
                "setting key 'Bad' is invalid",
                "setting 'Bad' needs a label of 1 to 60 characters",
                "setting key 'Bad' is invalid",
                "setting keys repeat",
            ]
        );
        let minor = manifest(r#"{"id":"ab","name":"n","version":"1.0.0","api":2,"apiMinor":11}"#);
        assert_eq!(
            minor.problems(),
            ["built for plugin API 2.11; this server provides 2.10"]
        );
    }

    #[test]
    fn digits_are_ascii_and_matches_are_whole() {
        assert!(!VERSION.is_match("1.0.٣"));
        assert!(!ID.is_match("ab\n"));
        assert!(HOST.is_match("*.example.org") && !HOST.is_match("example"));
    }
}
