use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::types::ReaderPermissions;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct FontRename {
    #[wire(min_length = 1, max_length = 80)]
    pub family: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Owner {
    pub name: String,
    #[wire(constant = "instance_administrator")]
    pub role: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Reader {
    #[wire(format = "uuid")]
    pub id: String,
    pub name: String,
    #[wire(constant = "reader")]
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub permissions: Option<ReaderPermissions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "False if a reader has signed in without a usable library link"
    )]
    pub library_available: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub word_perch_account: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The name this reader signs in to WordPerch with")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "True until this reader has a WordPerch username and password of their own"
    )]
    pub finish_account: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "True where this reader can have helpers. Left out once an administrator turned them off"
    )]
    pub helpers: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderData {
    pub books: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub since: Option<i64>,
    pub notes: i64,
    pub highlights: i64,
    pub asks: i64,
    pub ask_keep_days: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderFont {
    pub id: String,
    pub family: String,
    pub style: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub weight: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub variable: Option<bool>,
    pub format: ReaderFontFormat,
    pub file_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub scripts: Option<Vec<String>>,
    pub size: i64,
    pub sha256: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum ReaderFontFormat {
    #[serde(rename = "ttf")]
    Ttf,
    #[serde(rename = "otf")]
    Otf,
    #[serde(rename = "woff")]
    Woff,
    #[serde(rename = "woff2")]
    Woff2,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderFonts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub fonts: Option<Vec<ReaderFont>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub max_file_bytes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub max_fonts: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub max_total_bytes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPlugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub publisher: String,
    pub permissions: Vec<String>,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPluginChange {
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPlugins {
    pub plugins: Vec<ReaderPlugin>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPreferences {
    #[wire(
        description = "Every setting the server keeps for the reader, defaults filled in. notify.newBooks, notify.xray, notify.admin and notify.helpers are every, phone, inbox or off; notify.quiet is off, 21-7, 22-7 or 23-8; notify.whileReading is hold or alert; notify.reminder is off or 19:00 to 22:00 on the hour; ask.keepDays is 7, 30, 90, 365 or 0; library.missingVolumes is show or hide (#136); voice.talk is on or off; ui.language is device, en, es or en-XA (the pseudo-locale)."
    )]
    pub values: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPreferencesChange {
    #[wire(schema = r#"{"type": "object", "additionalProperties": {"type": "string"}, "minProperties": 1}"#)]
    pub values: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceAvailability {
    pub available: bool,
    #[wire(description = "The voice's name, as the reader knows it; empty when the server has none.")]
    pub account: String,
    #[wire(description = "Why not, in words to show the reader.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["codex_operator_only", "codex_voice_off", "codex_voice_unavailable", "voice_unavailable", "voice_program_off", "voice_owner_only", "voice_consent_required", "signed_out", "voice_off", null]}"#
    )]
    pub code: Option<serde_json::Value>,
    #[wire(
        description = "The purposes this reader can start a conversation about `book` with, such as `catchUp`. Empty without a book, and when there is no voice, the book is private from AI, its text isn't ready or nothing of it has been read. Show a button for one only when it is listed. Ignore one you don't know. It doesn't say whether the reader still has to agree to the voice: that is in `code`."
    )]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[wire(optional)]
    pub purposes: Vec<String>,
    #[wire(
        description = "Present with `purposes`: whether the voice speaks first. When false, the reader begins: show them what to say, such as “Catch me up”."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub speaks_first: Option<bool>,
}
