use serde::{Deserialize, Serialize};

use crate::types::PluginPayer;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SpeechService {
    #[wire(description = "Such as http://192.0.2.10:8880; empty when no service is connected")]
    pub address: String,
    #[wire(description = "Whether a key is saved. The key itself is never returned.")]
    pub has_key: bool,
    #[wire(description = "Whether a certificate authority is saved for this address")]
    pub has_certificate: bool,
    pub model: String,
    #[wire(description = "Voice names to offer when the service can't list its own")]
    pub voices: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpeechServiceChange {
    pub address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Left out keeps the saved key, and an empty one removes it. A new address needs the key again."
    )]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "A PEM certificate authority for this address only. Left out keeps the saved one, and an empty one removes it."
    )]
    pub certificate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub voices: Option<Vec<String>>,
}

impl std::fmt::Debug for SpeechServiceChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpeechServiceChange").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SpeechSpeakers {
    pub speakers: Vec<SpeechSpeaker>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SpeechSpeaker {
    pub id: String,
    pub name: String,
    #[wire(description = "The host names the text goes to, separated by commas")]
    pub destination: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "What the speaker says happens to the text; absent when it says nothing"
    )]
    pub kept: Option<String>,
    pub paid_by: PluginPayer,
    #[wire(description = "Whether this reader agreed to send text to this destination")]
    pub allowed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "True for a TV that may not use this reader's own accounts, when they pay for this speaker. It isn't allowed there then."
    )]
    pub not_on_this_tv: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Whether some of its voices say when each word is spoken; absent from an older server"
    )]
    pub word_times: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpeechConsent {
    pub allowed: bool,
    #[wire(description = "The destination the reader was shown. Refused if it has changed since.")]
    pub destination: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SpeechVoices {
    pub voices: Vec<SpeechVoice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SpeechVoice {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "What the voice sounds like, in a few words")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpeechPassage {
    pub edition: String,
    pub href: String,
    #[wire(description = "Where the passage starts in the section's text, in UTF-16 code units")]
    pub start: u32,
    #[wire(description = "Where it ends; at most 4000 characters later")]
    pub end: u32,
    pub voice: String,
    #[wire(description = "100 is the voice's own speed; 50 to 200")]
    pub speed_percent: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SpeechTimedStart {
    #[wire(description = "The media type of the audio parts, such as audio/mpeg")]
    pub audio: String,
    #[wire(description = "Whether this reading will say when its words are spoken. Mark the sentence when it won't.")]
    pub word_times: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SpeechTimedWords {
    #[wire(description = "In order, and only words the server could check. A word can be missing.")]
    pub words: Vec<SpeechWord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct SpeechWord {
    #[wire(description = "Where the word starts in the section's text, in UTF-16 code units as in SpeechPassage")]
    pub start: u32,
    pub end: u32,
    #[wire(description = "Milliseconds from the start of this reading's audio, at the speed it was asked for")]
    pub from_ms: u32,
    pub to_ms: u32,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<SpeechConsent>();
    registry.include::<SpeechPassage>();
    registry.include::<SpeechService>();
    registry.include::<SpeechServiceChange>();
    registry.include::<SpeechSpeaker>();
    registry.include::<SpeechSpeakers>();
    registry.include::<SpeechTimedStart>();
    registry.include::<SpeechTimedWords>();
    registry.include::<SpeechVoice>();
    registry.include::<SpeechVoices>();
    registry.include::<SpeechWord>();
}
