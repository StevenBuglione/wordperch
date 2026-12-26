use serde::{Deserialize, Serialize};

use crate::types::PluginNeed;
use crate::types::{PluginPayer, SpeechVoice};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct VoiceAgents {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The agent Talk uses for this reader: their own choice, or the server's. Absent when there is none."
    )]
    pub chosen: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[wire(
        optional,
        description = "The reader turned Talk off with the voice.talk setting. The agents are still listed so it can be set up."
    )]
    pub off: bool,
    pub agents: Vec<VoiceAgentInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
#[wire(description = "Why an agent can't be used now.")]
pub enum VoiceProblem {
    Off,
    NotForYou,
    SignedOut,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(description = "One live voice and what it can do. An app offers only what is listed here.")]
#[expect(clippy::struct_excessive_bools, reason = "the wire format's own fields")]
pub struct VoiceAgentInfo {
    pub id: String,
    pub name: String,
    #[wire(description = "Where the reader's voice and the passage go")]
    pub destination: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Who provides the agent. One provider may offer several. Absent for a service the owner connected and for a plugin that names none."
    )]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The AI account it uses. A signed_out agent works once the reader connects this account."
    )]
    pub account: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "What the agent says happens to the voice and the passage; absent when it says nothing"
    )]
    pub kept: Option<String>,
    pub paid_by: PluginPayer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Absent when it can be used now")]
    pub problem: Option<VoiceProblem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Why not, in words to show the reader")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Only for the server's owner, for a voice that is off and whose account they have connected: what to read and agree to. setAdminOwnerVoice then turns it on."
    )]
    pub turn_on: Option<OwnerVoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The AI account that answers questions about books in a call with this voice, by name, for a voice that leaves them to it. Absent when the voice answers them itself."
    )]
    pub answered_by: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[wire(
        optional,
        description = "The account is connected, but its provider asks something first. The reader answers it with answerAiQuestion."
    )]
    pub question: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Whether this reader agreed to send their voice to this destination. Absent when their own sign-in already covers it."
    )]
    pub allowed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Whether this reader agreed after being told that the words of a live talk are saved in their chat. A talk that opens with `saves` needs it. Absent when `allowed` is."
    )]
    pub saves: Option<bool>,
    #[wire(description = "Language tags it speaks; empty when it speaks any")]
    pub languages: Vec<String>,
    pub voices: Vec<SpeechVoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The voice it talks in: the one this reader picked, or else its first. Absent when it lists none."
    )]
    pub voice: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[wire(
        optional,
        description = "Whether the reader can hear a sample of each voice before picking one"
    )]
    pub samples: bool,
    #[wire(description = "Whether it answers typed questions")]
    pub typed: bool,
    #[wire(
        description = "Whether the reader can talk over an answer: it listens while it speaks. WordPerch stops playback either way."
    )]
    pub interrupts: bool,
    #[wire(description = "What the reader can ask it to do. WordPerch checks and carries out each one.")]
    pub actions: Vec<String>,
    #[wire(description = "The purposes a conversation with it can start with, for `purpose` in `open`.")]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[wire(optional)]
    pub purposes: Vec<String>,
    #[wire(
        description = "Whether it speaks first in a conversation with a purpose. When it can't, the call still starts, and the reader begins it: show them what to say, such as “Catch me up”. Present with `purposes`."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub speaks_first: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceAgentChange {
    #[wire(description = "Whether the reader agrees to send their voice to the destination")]
    pub allowed: bool,
    #[wire(description = "The destination the reader was shown. Refused if it has changed since.")]
    pub destination: String,
    #[serde(default)]
    #[wire(
        optional,
        description = "Whether the reader was told that the words of a live talk are saved in their chat"
    )]
    pub saves: bool,
    #[serde(default)]
    #[wire(optional, description = "Makes this the agent Talk uses for the reader")]
    pub chosen: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "One of the agent's voices, with `chosen`")]
    pub voice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceSampleRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "One of the agent's voices. Left out for its first, or for its own when it lists none."
    )]
    pub voice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The language to hear it in, as a language tag such as en-GB"
    )]
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct VoiceService {
    #[wire(description = "Such as https://voice.example.com/v1; empty when no service is connected")]
    pub address: String,
    #[wire(description = "Whether a key is saved. The key itself is never returned.")]
    pub has_key: bool,
    #[wire(description = "Whether a certificate authority is saved for this address")]
    pub has_certificate: bool,
    pub model: String,
    #[wire(description = "Voice names to offer readers")]
    pub voices: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The agent readers start with; absent when the server picks the first one that works"
    )]
    pub agent: Option<String>,
    pub agents: Vec<VoiceAgentName>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[wire(
        optional,
        description = "Voices that only the person who runs this server may use, with their own account. Each is off until they read its points and agree."
    )]
    pub owner_voices: Vec<OwnerVoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The plugin the voice service needs, while it isn't running. The service's details are kept."
    )]
    pub plugin: Option<PluginNeed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct OwnerVoice {
    pub id: String,
    pub name: String,
    #[wire(description = "Who provides it")]
    pub provider: String,
    #[wire(description = "Why nobody else can use it, in words to show")]
    pub reason: String,
    #[wire(description = "What to read and agree to before it is turned on, one sentence each")]
    pub points: Vec<String>,
    #[wire(description = "Names these points. It changes when they do, and the voice is then off until agreed again.")]
    pub version: String,
    pub on: bool,
    #[wire(description = "Whether it is on for the reader signed in here")]
    pub yours: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[wire(
    description = "Turns an owner-only voice on for the reader signed in here, or off. Off ends a conversation that is running."
)]
pub struct OwnerVoiceChange {
    pub on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The version of the points that were read and agreed to. Needed to turn it on."
    )]
    pub agreed: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct VoiceAgentName {
    pub id: String,
    pub name: String,
    pub destination: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Who provides the agent")]
    pub provider: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceServiceChange {
    #[wire(description = "The address before realtime. https and wss, or http and ws on the home network.")]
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

impl std::fmt::Debug for VoiceServiceChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceServiceChange").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceFirstAgent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        nullable,
        description = "The agent readers start with. Left out or null lets the server pick."
    )]
    pub agent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct VoiceTest {
    #[wire(description = "What the voice answered to a made-up question about a made-up passage")]
    pub answer: String,
    #[wire(description = "Whether it also answered aloud")]
    pub spoken: bool,
    #[wire(description = "How long the answer took, in milliseconds")]
    pub millis: u64,
}

pub(in crate::types) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<VoiceAgentChange>();
    registry.include::<VoiceAgentInfo>();
    registry.include::<OwnerVoice>();
    registry.include::<OwnerVoiceChange>();
    registry.include::<VoiceAgentName>();
    registry.include::<VoiceAgents>();
    registry.include::<VoiceFirstAgent>();
    registry.include::<VoiceProblem>();
    registry.include::<VoiceSampleRequest>();
    registry.include::<VoiceService>();
    registry.include::<VoiceServiceChange>();
    registry.include::<VoiceTest>();
}
