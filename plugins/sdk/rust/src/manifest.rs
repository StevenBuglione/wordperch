//! A plugin's manifest, `plugin.json`, which a package carries in its `wordperch-plugin` custom section. The server
//! reads it before running any code, so an owner sees what a plugin wants before it runs.
//!
//! [`Manifest::problems`] are the server's rules for plugin API 2 (Kotlin's `PluginManifest.problems()` with `api`
//! 2 and no `main`); [`check`] adds the plugin kit's: no unknown fields, and advice a reviewer would give.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::text::{blank, length};

/// The plugin API this SDK builds for: WIT package `wordperch:plugin@2.0.0`.
pub const API_MAJOR: i32 = 2;
/// The newest minor of [`API_MAJOR`] this SDK knows.
pub const API_MINOR: i32 = 0;

/// The permissions besides `network:<host>` and `events:<kind>`.
pub const STORAGE: &str = "storage";
pub const LIBRARY_READ: &str = "library:read";
pub const TEXT_READ: &str = "text:read";
pub const NETWORK_PREFIX: &str = "network:";
pub const EVENTS_PREFIX: &str = "events:";
/// The kinds of reader event a hook can take, each with its `events:<kind>` permission.
pub const EVENT_KINDS: [&str; 6] = [
    "book.finished",
    "chapter.completed",
    "highlight.created",
    "note.created",
    "quiz.completed",
    "book.added",
];

/// The fields a manifest may have, in the order `pack` writes them.
pub const FIELDS: [&str; 9] = [
    "id",
    "name",
    "version",
    "api",
    "apiMinor",
    "description",
    "author",
    "permissions",
    "settings",
];

/// `plugin.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    /// Lowercase words joined by dots or dashes, such as `anki-export`. Stable for the plugin's life.
    pub id: String,
    /// What owners see.
    pub name: String,
    /// A semantic version, such as `1.2.0`. An update must be higher.
    pub version: String,
    /// The plugin API major: 2.
    pub api: i32,
    /// The minor of plugin API 2 the plugin was built against. A server older than that refuses it plainly.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub api_minor: i32,
    /// What the plugin does and what it sends where. Owners read it before granting permissions.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// Everything the plugin may do beyond running. The owner approves exactly these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permissions: Vec<String>,
    /// Values the owner enters in Admin.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<SettingSpec>,
}

fn is_zero(value: &i32) -> bool {
    *value == 0
}

/// A value the owner enters in Admin. A `SECRET` is never shown again once entered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingSpec {
    pub key: String,
    pub label: String,
    #[serde(default, rename = "type", skip_serializing_if = "SettingType::is_text")]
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

impl SettingType {
    fn is_text(&self) -> bool {
        *self == Self::Text
    }
}

impl Manifest {
    /// Reads `plugin.json`, refusing unknown fields and wrong types with a plain reason.
    pub fn parse(json: &str) -> Result<Self, String> {
        let fields = match serde_json::from_str::<Value>(json) {
            Ok(Value::Object(fields)) => fields,
            _ => return Err("plugin.json is not a JSON object".into()),
        };
        serde_json::from_value(Value::Object(fields.clone())).map_err(|error| plain(&error, &fields))
    }

    /// Compact JSON with the fields in [`FIELDS`] order and those at their defaults left out: what `pack` writes into
    /// a package.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a manifest is JSON")
    }

    /// The reasons the server would refuse this manifest; empty when it is valid.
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
        problems
    }

    /// Whether the manifest asks for `permission`.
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

/// What the kit found in one manifest: `problems` stop the server loading the plugin and `pack` packing it; `advice`
/// is what a reviewer or registry would ask about and doesn't fail the check.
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

/// Checks `plugin.json` with the server's rules and the kit's (`tools/plugin-kit/check`'s for API 2).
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
    let mut report = Report {
        problems: manifest.problems(),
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

/// A parse failure in plain words: which field is unknown, missing or of the wrong type.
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

/// Whether `permission` is one the server knows: `storage`, `library:read`, `text:read`, `events:<kind>` or
/// `network:<host>` (`*.host` for its subdomains).
pub fn known_permission(permission: &str) -> bool {
    if [STORAGE, LIBRARY_READ, TEXT_READ].contains(&permission) {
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

/// `[a-z][a-z0-9-]{1,39}(\.[a-z][a-z0-9-]{0,39}){0,4}`.
pub fn id(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() <= 5
        && parts.iter().enumerate().all(|(index, part)| {
            let bytes = part.as_bytes();
            let shortest = if index == 0 { 2 } else { 1 };
            (shortest..=40).contains(&bytes.len())
                && bytes[0].is_ascii_lowercase()
                && bytes[1..].iter().all(|b| lower_digit_dash(*b))
        })
}

/// `(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-[0-9A-Za-z.-]+)?`.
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

/// `(\*\.)?[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+`.
pub fn host(text: &str) -> bool {
    let name = text.strip_prefix("*.").unwrap_or(text);
    let labels: Vec<&str> = name.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|label| {
            let bytes = label.as_bytes();
            (1..=63).contains(&bytes.len())
                && bytes.iter().all(|b| lower_digit_dash(*b))
                && bytes[0] != b'-'
                && bytes[bytes.len() - 1] != b'-'
        })
}

/// `[a-z][a-zA-Z0-9_]{0,39}`.
pub fn setting_key(text: &str) -> bool {
    let bytes = text.as_bytes();
    (1..=40).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes[1..].iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}
