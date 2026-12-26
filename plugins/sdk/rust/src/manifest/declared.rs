use serde::{Deserialize, Serialize};

use super::backup::BackupStorageSpec;
use super::facts::FactsSpec;
use super::harness::HarnessSpec;
use super::music::MusicSpec;
use super::video::VideoSpec;
use super::voice::{MODEL_SETTING, VoiceSpec};

pub const SERVICE: &str = "network:service";
pub const FOLDERS: &str = "folders:read";
pub const MOST_FILES_OPEN: usize = 8;
const TEXT: &str = "text:read";
pub const SINCE_MINOR: i32 = 1;
const PROGRAM_FILES_SINCE: i32 = 2;
const MUSIC_THINKING_AND_BACKUPS_SINCE: i32 = 3;
const VOICE_IN_FILES_SINCE: i32 = 4;
const FOLDERS_SINCE: i32 = 4;
const ALLOWANCES_SINCE: i32 = 4;
const TOOL_RESULTS_SINCE: i32 = 6;
const OPENINGS_SINCE: i32 = 7;
const FACTS_SINCE: i32 = 8;

pub const LIBRARY: &str = "library";
pub const AGENT_HARNESS: &str = "agent-harness";
pub const READING_ALOUD: &str = "reading-aloud";
pub const VOICE_AGENT: &str = "voice-agent";
pub const BACKGROUND_MUSIC: &str = "background-music";
pub const BACKUP_STORAGE: &str = "backup-storage";
pub const FACTS: &str = "facts";
pub const CONTRACTS: [(&str, u32); 7] = [
    (LIBRARY, 1),
    (AGENT_HARNESS, 1),
    (READING_ALOUD, 1),
    (VOICE_AGENT, 1),
    (BACKGROUND_MUSIC, 1),
    (BACKUP_STORAGE, 1),
    (FACTS, 1),
];

pub const VIDEO: &str = "video";
pub const DRAFTS: [(&str, u32); 1] = [(VIDEO, 1)];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provided {
    pub contract: String,
    pub version: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum KeyUse {
    #[default]
    Optional,
    Required,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum KeyHeader {
    #[default]
    Bearer,
    ApiKey,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServiceSpec {
    pub label: String,
    #[serde(default)]
    pub help: String,
    #[serde(default)]
    pub key: KeyUse,
    #[serde(default)]
    pub key_header: KeyHeader,
    pub paths: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldersSpec {
    pub label: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub help: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Payer {
    Nobody,
    Owner,
    Reader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SignIn {
    None,
    OwnerKey,
    Reader,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataUse {
    pub sends: String,
    pub to: String,
    pub kept: String,
    pub paid_by: Payer,
    pub sign_in: SignIn,
}

#[derive(Clone, Copy, Debug)]
pub struct Declared<'a> {
    pub api_minor: i32,
    pub permissions: &'a [String],
    pub provides: &'a [Provided],
    pub service: Option<&'a ServiceSpec>,
    pub data: Option<&'a DataUse>,
    pub reads: &'a [String],
    pub harness: Option<&'a HarnessSpec>,
    pub voice: Option<&'a VoiceSpec>,
    pub music: Option<&'a MusicSpec>,
    pub folders: Option<&'a FoldersSpec>,
    pub backup_storage: Option<&'a BackupStorageSpec>,
    pub facts: Option<&'a FactsSpec>,
    pub video: Option<&'a VideoSpec>,
    pub settings: &'a [&'a str],
}

pub fn network_host(permission: &str) -> Option<&str> {
    permission.strip_prefix("network:").filter(|_| permission != SERVICE)
}

fn sized(text: &str, most: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= most
}

pub fn path(text: &str) -> bool {
    text.len() <= 200
        && text.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'~' | b'/' | b'-'))
        && !text.split('/').any(|part| matches!(part, "." | ".."))
}

impl ServiceSpec {
    pub fn allows(&self, asked: &str) -> bool {
        let route = asked.split('?').next().unwrap_or_default();
        self.paths.iter().any(|allowed| {
            if allowed.ends_with('/') {
                route.starts_with(allowed.as_str())
            } else {
                route == allowed
            }
        })
    }

    fn problems(&self, out: &mut Vec<String>) {
        if !sized(&self.label, 60) {
            out.push("service.label must be 1 to 60 characters, such as Speech service".into());
        }
        if self.help.chars().count() > 400 {
            out.push("service.help is limited to 400 characters".into());
        }
        if self.paths.is_empty() || self.paths.len() > 20 {
            out.push("service.paths must list 1 to 20 paths the plugin calls, such as v1/audio/speech".into());
        }
        for wrong in self.paths.iter().filter(|text| !path(text)) {
            out.push(format!(
                "service path '{wrong}' is invalid; write it without a leading slash, such as v1/audio/"
            ));
        }
    }
}

impl DataUse {
    fn problems(&self, out: &mut Vec<String>) {
        for (field, text, example) in [
            ("sends", &self.sends, "The text of the page being read"),
            ("to", &self.to, "The speech service the owner chose"),
            ("kept", &self.kept, "Not kept by the plugin"),
        ] {
            if !sized(text, 200) {
                out.push(format!("data.{field} must be 1 to 200 characters, such as {example}"));
            }
        }
    }
}

impl Declared<'_> {
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let used = !self.provides.is_empty()
            || self.service.is_some()
            || self.data.is_some()
            || !self.reads.is_empty()
            || self.harness.is_some()
            || self.voice.is_some();
        if used && self.api_minor < SINCE_MINOR {
            out.push("provides, service, data, reads, harness and voice need \"apiMinor\": 1".into());
        }
        if self.api_minor < PROGRAM_FILES_SINCE && self.harness.is_some_and(HarnessSpec::is_newer) {
            out.push("harness.models, terminal and ownerOnly, and sha512, files and disclosure in harness.supply, need \"apiMinor\": 2".into());
        }
        if self.api_minor < VOICE_IN_FILES_SINCE && self.harness.is_some_and(HarnessSpec::places_voice) {
            out.push("$voice in harness.terminal.files needs \"apiMinor\": 4".into());
        }
        let thinks = self.harness.is_some_and(HarnessSpec::names_thinking)
            || self.voice.is_some_and(|voice| voice.thinking.is_some());
        if self.api_minor < MUSIC_THINKING_AND_BACKUPS_SINCE && thinks {
            out.push("thinking in harness.task, harness.conversation and voice needs \"apiMinor\": 3".into());
        }
        if self.api_minor < ALLOWANCES_SINCE && self.harness.is_some_and(HarnessSpec::allows_tools) {
            out.push("$allowance in a harness protocol needs \"apiMinor\": 4".into());
        }
        let limits = self.harness.is_some_and(|harness| harness.tool_result_bytes.is_some());
        if self.api_minor < TOOL_RESULTS_SINCE && limits {
            out.push("harness.toolResultBytes needs \"apiMinor\": 6".into());
        }
        let opens = self.harness.is_some_and(|harness| harness.opens) || self.voice.is_some_and(|voice| voice.opens);
        if self.api_minor < OPENINGS_SINCE && opens {
            out.push("opens in harness and voice needs \"apiMinor\": 7".into());
        }
        self.provided(&mut out);
        let asks = self.permissions.iter().any(|permission| permission == SERVICE);
        match (self.service, asks) {
            (Some(service), true) => service.problems(&mut out),
            (Some(_), false) => out.push(format!("service needs the '{SERVICE}' permission")),
            (None, true) if self.backup_storage.is_some() => {}
            (None, true) => out.push(format!("'{SERVICE}' needs a service section that names the service")),
            (None, false) => {}
        }
        match self.data {
            Some(data) => data.problems(&mut out),
            None if self.service.is_some() || self.provides.iter().any(|p| p.contract != LIBRARY) => {
                out.push("data must say what the plugin sends, where, what is kept and who pays".into());
            }
            None => {}
        }
        if !self.reads.is_empty() && !self.permissions.iter().any(|p| p == "library:provide") {
            out.push("reads is only for library plugins".into());
        }
        for wrong in self.reads.iter().filter(|text| !path(text)) {
            out.push(format!("reads path '{wrong}' is invalid"));
        }
        self.harnessed(&mut out);
        self.voiced(&mut out);
        self.musical(&mut out);
        self.foldered(&mut out);
        self.stored(&mut out);
        self.sourced(&mut out);
        self.filmed(&mut out);
        out
    }

    fn foldered(&self, out: &mut Vec<String>) {
        let asks = self.permissions.iter().any(|permission| permission == FOLDERS);
        if self.api_minor < FOLDERS_SINCE && (asks || self.folders.is_some()) {
            out.push(format!("folders and '{FOLDERS}' need \"apiMinor\": 4"));
        }
        match self.folders {
            Some(_) if !asks => out.push(format!("folders needs the '{FOLDERS}' permission")),
            Some(folders) => {
                if !sized(&folders.label, 60) {
                    out.push("folders.label must be 1 to 60 characters, such as Music folders".into());
                }
                if folders.help.chars().count() > 400 {
                    out.push("folders.help is limited to 400 characters".into());
                }
            }
            None if asks => out.push(format!(
                "'{FOLDERS}' needs a folders section that says what they are for"
            )),
            None => {}
        }
    }

    fn stored(&self, out: &mut Vec<String>) {
        let provides = self.provides.iter().any(|one| one.contract == BACKUP_STORAGE);
        if self.api_minor < MUSIC_THINKING_AND_BACKUPS_SINCE && (provides || self.backup_storage.is_some()) {
            out.push("backupStorage and 'backup-storage' need \"apiMinor\": 3".into());
        }
        match (provides, self.backup_storage) {
            (true, None) => {
                out.push("backup-storage needs a backupStorage section that says how requests are signed".into());
            }
            (false, Some(_)) => out.push("backupStorage needs 'backup-storage' in provides".into()),
            (true, Some(_)) | (false, None) => {}
        }
        let alone = self.provides.len() == 1 && self.permissions == [SERVICE] && self.service.is_none();
        if provides && !(alone && self.settings.is_empty()) {
            out.push(format!(
                "a storage plugin asks for '{SERVICE}' only, has no service section or settings and provides nothing else, because the owner enters the storage's address and key with the backups"
            ));
        }
    }

    fn sourced(&self, out: &mut Vec<String>) {
        let provides = self.provides.iter().any(|one| one.contract == FACTS);
        if self.api_minor < FACTS_SINCE && (provides || self.facts.is_some()) {
            out.push("facts needs \"apiMinor\": 8".into());
        }
        let hosts: Vec<&str> = self
            .permissions
            .iter()
            .filter_map(|asked| network_host(asked))
            .collect();
        match self.facts {
            Some(_) if !provides => out.push("facts needs 'facts' in provides".into()),
            Some(facts) => out.extend(facts.problems(&hosts, self.settings)),
            None if provides => {
                out.push("'facts' in provides needs a facts section that says what it can look up and supply".into());
            }
            None => {}
        }
    }

    fn musical(&self, out: &mut Vec<String>) {
        let provides = self.provides.iter().any(|one| one.contract == BACKGROUND_MUSIC);
        if self.api_minor < MUSIC_THINKING_AND_BACKUPS_SINCE && (provides || self.music.is_some()) {
            out.push("music and 'background-music' need \"apiMinor\": 3".into());
        }
        let alone = self
            .provides
            .iter()
            .all(|one| [BACKGROUND_MUSIC, VIDEO].contains(&one.contract.as_str()));
        if provides && !(alone && self.apart_from_the_book()) {
            out.push("a music plugin asks for 'storage', 'folders:read' and 'network:' permissions only, and provides nothing else, because it never learns what is read".into());
        }
        match self.music {
            Some(_) if !provides => out.push("music needs 'background-music' in provides".into()),
            Some(music) => out.extend(music.problems()),
            None if provides => {
                out.push("background-music needs a music section that says how it plays and what it lists".into());
            }
            None => {}
        }
    }

    fn apart_from_the_book(&self) -> bool {
        self.permissions
            .iter()
            .all(|permission| permission == "storage" || permission == FOLDERS || permission.starts_with("network:"))
    }

    fn filmed(&self, out: &mut Vec<String>) {
        let provides = self.provides.iter().any(|one| one.contract == VIDEO);
        let alone = self
            .provides
            .iter()
            .all(|one| [BACKGROUND_MUSIC, VIDEO].contains(&one.contract.as_str()));
        if provides && !(alone && self.apart_from_the_book()) {
            out.push("a video plugin asks for 'storage', 'folders:read' and 'network:' permissions only, and provides nothing else but music, because it never learns what is read".into());
        }
        match self.video {
            Some(_) if !provides => out.push("video needs 'video' in provides".into()),
            Some(video) => out.extend(video.problems()),
            None if provides => out.push("'video' in provides needs a video section that says how it plays".into()),
            None => {}
        }
    }

    fn voiced(&self, out: &mut Vec<String>) {
        let provides = self.provides.iter().any(|one| one.contract == VOICE_AGENT);
        let Some(voice) = self.voice else {
            if provides {
                out.push("voice-agent needs a voice section that names its path and messages".into());
            }
            return;
        };
        if !provides {
            out.push("voice needs 'voice-agent' in provides".into());
        }
        let asked: Vec<&str> = self.permissions.iter().map(String::as_str).collect();
        if asked.len() != 2 || !asked.contains(&SERVICE) || !asked.contains(&TEXT) || self.provides.len() > 1 {
            out.push(format!(
                "a voice plugin asks for '{SERVICE}' and '{TEXT}' only, and provides nothing else"
            ));
        }
        if self.service.is_some_and(|service| !service.allows(&voice.path)) || !path(&voice.path) {
            out.push(format!("voice.path '{}' must be one of service.paths", voice.path));
        }
        let takes = voice.model_query.is_some() && voice.agents.is_empty();
        if self.settings.iter().any(|key| !takes || *key != MODEL_SETTING) {
            out.push(format!(
                "a voice plugin's only setting is '{MODEL_SETTING}', used with voice.modelQuery and without voice.agents"
            ));
        }
        out.extend(voice.problems());
    }

    fn harnessed(&self, out: &mut Vec<String>) {
        let provides = self.provides.iter().any(|one| one.contract == AGENT_HARNESS);
        match self.harness {
            Some(harness) => {
                if !provides {
                    out.push("harness needs 'agent-harness' in provides".into());
                }
                if !self.permissions.is_empty() || self.service.is_some() || self.provides.len() > 1 {
                    out.push("a harness plugin asks for no permissions or service and provides nothing else".into());
                }
                out.extend(harness.problems());
            }
            None if provides => {
                out.push("agent-harness needs a harness section that names its program and messages".into());
            }
            None => {}
        }
    }

    fn provided(&self, out: &mut Vec<String>) {
        for (index, one) in self.provides.iter().enumerate() {
            match CONTRACTS.iter().chain(&DRAFTS).find(|(name, _)| *name == one.contract) {
                None => {
                    let known = CONTRACTS.map(|(name, _)| name).join(", ");
                    out.push(format!(
                        "unknown contract '{}'; the contracts are {known}",
                        one.contract
                    ));
                }
                Some((_, newest)) if !(1..=*newest).contains(&one.version) => out.push(format!(
                    "'{}' version {} isn't known; this WordPerch has version {newest}",
                    one.contract, one.version
                )),
                Some(_) => {}
            }
            if self
                .provides
                .iter()
                .take(index)
                .any(|other| other.contract == one.contract)
            {
                out.push(format!("'{}' is listed twice in provides", one.contract));
            }
        }
        let provides = |contract: &str| self.provides.iter().any(|one| one.contract == contract);
        if provides(READING_ALOUD) && !self.permissions.iter().any(|p| p == TEXT) {
            out.push("reading-aloud needs the 'text:read' permission".into());
        }
    }
}
