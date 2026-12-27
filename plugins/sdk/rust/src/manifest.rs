use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::text::{blank, length};

mod backup;
pub mod declared;
mod facts;
mod harness;
mod music;
mod pages;
mod protocol;
mod supply;
mod terminal;
mod thinking;
mod video;
mod voice;

pub use backup::{BackupStorageSpec, FOLDER as BACKUP_FOLDER, StorageSigning, Turn};
pub use declared::{
    BACKGROUND_MUSIC, BACKUP_STORAGE, CONTRACTS, DRAFTS, DataUse, Declared, FACTS, FOLDERS, FoldersSpec, KeyHeader,
    KeyUse, Payer, Provided, READING_ALOUD, SERVICE, ServiceSpec, SignIn, VIDEO, VOICE_AGENT,
};

pub use music::{MusicCapability, MusicControl, MusicList, MusicPlays, MusicSpec};

pub use facts::{BOOK_FIELDS, FactsAbout, FactsKey, FactsSpec, PERSON_FIELDS, identifier_kind};
pub use harness::{Argument, HarnessSpec, Launch, ToolServer, Values};
pub use pages::{Checkbox, Page, VendorChoice, VendorLink, VendorQuestion};
pub use protocol::{Guard, Protocol};
pub use supply::{LibrarySource, ProgramSignIn, Source, Supply, SupplyLimits};
pub use terminal::{OwnerOnly, Phrases, StatusReport, Terminal};
pub use thinking::Thinking;
pub use video::{DRAFT, VideoPart, VideoSpec, VideoWay};
pub use voice::{ACTIONS, AgentName, MODEL_SETTING, VoiceName, VoiceSpec};

pub const API_MAJOR: i32 = 2;
pub const API_MINOR: i32 = 10;

pub const STORAGE: &str = "storage";
pub const LIBRARY_READ: &str = "library:read";
pub const TEXT_READ: &str = "text:read";
pub const NETWORK_PREFIX: &str = "network:";
pub const EVENTS_PREFIX: &str = "events:";
pub const EVENT_KINDS: [&str; 6] = [
    "book.finished",
    "chapter.completed",
    "highlight.created",
    "note.created",
    "quiz.completed",
    "book.added",
];

pub const FIELDS: [&str; 20] = [
    "id",
    "name",
    "version",
    "api",
    "apiMinor",
    "description",
    "author",
    "permissions",
    "settings",
    "provides",
    "service",
    "data",
    "reads",
    "harness",
    "voice",
    "music",
    "folders",
    "backupStorage",
    "facts",
    "video",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: i32,
    #[serde(default, skip_serializing_if = "is_default")]
    pub api_minor: i32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permissions: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<SettingSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provides: Vec<Provided>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<ServiceSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<DataUse>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<HarnessSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<VoiceSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music: Option<MusicSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folders: Option<FoldersSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_storage: Option<BackupStorageSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facts: Option<FactsSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<VideoSpec>,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingSpec {
    pub key: String,
    pub label: String,
    #[serde(default, rename = "type", skip_serializing_if = "is_default")]
    pub kind: SettingType,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub help: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SettingType {
    #[default]
    Text,
    Secret,
    Boolean,
}

impl Manifest {
    pub fn parse(json: &str) -> Result<Self, String> {
        let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(json) else {
            return Err("plugin.json is not a JSON object".into());
        };
        serde_json::from_value(Value::Object(fields.clone())).map_err(|error| plain(&error, &fields))
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if !id(&self.id) {
            problems.push("id must be lowercase words separated by dots or dashes".into());
        }
        if blank(&self.name) || length(&self.name) > 60 {
            problems.push("name must be 1 to 60 characters".into());
        }
        if !version(&self.version) {
            problems.push("version must be semantic, such as 1.2.0".into());
        }
        if self.api != API_MAJOR {
            problems.push(format!(
                "built for plugin API {}; this server provides {API_MAJOR}",
                self.api
            ));
        } else if !(0..=API_MINOR).contains(&self.api_minor) {
            problems.push(format!(
                "built for plugin API {}.{}; this server provides {API_MAJOR}.{API_MINOR}",
                self.api, self.api_minor
            ));
        }
        if length(&self.description) > 400 {
            problems.push("description is limited to 400 characters".into());
        }
        for permission in &self.permissions {
            if !known_permission(permission) {
                problems.push(format!("unknown permission '{permission}'"));
            }
        }
        if repeats(self.permissions.iter().map(String::as_str)) {
            problems.push("permissions repeat".into());
        }
        for setting in &self.settings {
            problems.extend(setting.problems());
        }
        if repeats(self.settings.iter().map(|s| s.key.as_str())) {
            problems.push("setting keys repeat".into());
        }
        let settings: Vec<&str> = self.settings.iter().map(|setting| setting.key.as_str()).collect();
        let declared = Declared {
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
            settings: &settings,
        };
        problems.extend(declared.problems());
        let key = self.facts.as_ref().and_then(|facts| facts.key.as_ref());
        let kept = |key: &FactsKey| self.settings.iter().find(|setting| setting.key == key.setting);
        if key
            .and_then(kept)
            .is_some_and(|setting| setting.kind != SettingType::Secret)
        {
            problems.push("the setting facts.key names must have type SECRET".into());
        }
        problems
    }

    pub fn asks(&self, permission: &str) -> bool {
        self.permissions.iter().any(|p| p == permission)
    }
}

impl SettingSpec {
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if !setting_key(&self.key) {
            problems.push(format!("setting key '{}' is invalid", self.key));
        }
        if blank(&self.label) || length(&self.label) > 60 {
            problems.push(format!("setting '{}' needs a label of 1 to 60 characters", self.key));
        }
        problems
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub problems: Vec<String>,
    pub advice: Vec<String>,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.problems.is_empty()
    }
}

pub fn check(json: &str) -> (Option<Manifest>, Report) {
    let manifest = match Manifest::parse(json) {
        Ok(manifest) => manifest,
        Err(problem) => {
            return (
                None,
                Report {
                    problems: vec![problem],
                    advice: Vec::new(),
                },
            );
        }
    };
    let mut problems = manifest.problems();
    problems.extend(manifest.music.iter().flat_map(MusicSpec::unknown));
    problems.extend(manifest.video.iter().flat_map(VideoSpec::unknown));
    let mut report = Report {
        problems,
        advice: Vec::new(),
    };
    if blank(&manifest.description) {
        report.advice.push(
            "describe what the plugin does and what it sends where; owners read it before granting permissions".into(),
        );
    }
    if blank(&manifest.author) {
        report
            .advice
            .push("name the author; owners see it next to the permissions".into());
    }
    for permission in &manifest.permissions {
        if permission.starts_with("network:*.") {
            report.advice.push(format!(
                "'{permission}' allows every subdomain; name the exact hosts if you can"
            ));
        }
    }
    let networked = manifest.permissions.iter().any(|p| p.starts_with(NETWORK_PREFIX));
    if !networked && manifest.description.to_lowercase().contains("sends") {
        report
            .advice
            .push("the description says the plugin sends something, but it asks for no network: permission".into());
    }
    (Some(manifest), report)
}

fn plain(error: &serde_json::Error, fields: &Map<String, Value>) -> String {
    if fields.contains_key("main") {
        return "'main' names a Java class; a WebAssembly plugin has none, so remove it".into();
    }
    let mut unknown: Vec<&str> = fields
        .keys()
        .map(String::as_str)
        .filter(|k| !FIELDS.contains(k))
        .collect();
    if !unknown.is_empty() {
        unknown.sort_unstable();
        let list = unknown.iter().map(|k| format!("'{k}'")).collect::<Vec<_>>().join(", ");
        let plural = if unknown.len() > 1 { "s" } else { "" };
        return format!("unknown field{plural} {list}; the fields are {}", FIELDS.join(", "));
    }
    let missing: Vec<String> = ["id", "name", "version", "api"]
        .iter()
        .filter(|k| !fields.contains_key(**k))
        .map(|k| format!("'{k}'"))
        .collect();
    if !missing.is_empty() {
        return format!("missing {}", missing.join(", "));
    }
    let message = error.to_string();
    format!("a field has the wrong type: {}", crate::text::take(&message, 160))
}

fn repeats<'a>(values: impl Iterator<Item = &'a str>) -> bool {
    let mut seen: Vec<&str> = values.collect();
    let all = seen.len();
    seen.sort_unstable();
    seen.dedup();
    seen.len() != all
}

pub fn known_permission(permission: &str) -> bool {
    if [
        STORAGE,
        LIBRARY_READ,
        TEXT_READ,
        "library:provide",
        "library:write",
        SERVICE,
        FOLDERS,
    ]
    .contains(&permission)
    {
        return true;
    }
    if let Some(kind) = permission.strip_prefix(EVENTS_PREFIX) {
        return EVENT_KINDS.contains(&kind);
    }
    permission.strip_prefix(NETWORK_PREFIX).is_some_and(host)
}

fn lower_digit_dash(b: u8) -> bool {
    b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'
}

pub fn id(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() <= 5
        && parts.iter().enumerate().all(|(index, part)| {
            let bytes = part.as_bytes();
            let shortest = if index == 0 { 2 } else { 1 };
            (shortest..=40).contains(&bytes.len())
                && bytes.split_first().is_some_and(|(first, rest)| {
                    first.is_ascii_lowercase() && rest.iter().all(|b| lower_digit_dash(*b))
                })
        })
}

pub fn version(text: &str) -> bool {
    let (core, pre) = match text.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (text, None),
    };
    let numbers: Vec<&str> = core.split('.').collect();
    let number =
        |n: &&str| n == &"0" || (!n.is_empty() && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit()));
    numbers.len() == 3
        && numbers.iter().all(number)
        && pre.is_none_or(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-'))
}

pub fn host(text: &str) -> bool {
    let name = text.strip_prefix("*.").unwrap_or(text);
    let labels: Vec<&str> = name.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|label| {
            let bytes = label.as_bytes();
            (1..=63).contains(&bytes.len())
                && bytes.iter().all(|b| lower_digit_dash(*b))
                && bytes.first() != Some(&b'-')
                && bytes.last() != Some(&b'-')
        })
}

pub fn setting_key(text: &str) -> bool {
    let bytes = text.as_bytes();
    (1..=40).contains(&bytes.len())
        && bytes.split_first().is_some_and(|(first, rest)| {
            first.is_ascii_lowercase() && rest.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
        })
}
