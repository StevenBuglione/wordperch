use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The reader started to talk. Nothing more comes of `answer` or any before it, so the app silences it at once and drops what it hasn't played. `answer` is 0 before the first one. Sent only in a `live` conversation, once for each turn."
)]
pub struct VoiceSpeech {
    #[wire(constant = "speech")]
    pub r#type: String,
    pub turn: i64,
    pub answer: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The reader said something, and the voice never took it as a turn, so no answer is coming. They can say it again. Sent only in a `live` conversation, once for each time."
)]
pub struct VoiceMissed {
    #[wire(constant = "missed")]
    pub r#type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The binary frames that follow are the sound of this answer. Sent only when answers are numbered."
)]
pub struct VoiceSpeaking {
    #[wire(constant = "speaking")]
    pub r#type: String,
    pub answer: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "Nothing more comes of this answer or any before it. Answers each `cancel` when answers are numbered."
)]
pub struct VoiceStopped {
    #[wire(constant = "stopped")]
    pub r#type: String,
    pub answer: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The reader's words as the voice hears them: pieces as they come, then the whole line with `final`. A listening window that closes unheard sends an empty final line."
)]
pub struct VoiceHeard {
    #[wire(constant = "heard")]
    pub r#type: String,
    pub text: String,
    pub r#final: bool,
    #[wire(
        description = "The turn these words belong to, in a `live` conversation. The words of one turn can arrive after the reader has started the next."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub turn: Option<i64>,
    #[wire(
        description = "The words may be only the start of what the reader said. An app shows that they were heard, not the words."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub cut: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "The voice's answer in words: pieces as they come, then the whole line with `final`.")]
pub struct VoiceAnswer {
    #[wire(constant = "answer")]
    pub r#type: String,
    pub text: String,
    pub r#final: bool,
    #[wire(description = "The answer's number, when answers are numbered.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub answer: Option<i64>,
}
