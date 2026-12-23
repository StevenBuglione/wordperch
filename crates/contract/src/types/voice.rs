pub(super) mod agents;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::wire::{Registry, Value, Wire, tagged};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
#[wire(description = "How the voice answers: aloud as well as in words, or in words only.")]
pub enum VoiceReplies {
    Spoken,
    Text,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "Opens the session on the reader's place: the server takes the passage from its own copy of the book, within what the reader has read. The first message, sent within 10 seconds of connecting."
)]
pub struct VoiceOpen {
    #[wire(constant = "open")]
    pub r#type: String,
    #[wire(min_length = 1, max_length = 128)]
    pub book_id: String,
    #[wire(description = "The chapter, as the book names it. Missing reads as an empty href.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    #[wire(description = "Where in the chapter the reader is. Missing reads as -1.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub offset: Option<i32>,
    #[wire(description = "Spoken unless `text`.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub replies: Option<VoiceReplies>,
    #[wire(description = "The agent to talk with. Missing means the reader's own.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub agent: Option<String>,
    #[wire(description = "The language the reader speaks, as a tag such as en-GB.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub language: Option<String>,
    #[wire(description = "The actions this app can carry out when the reader asks the voice for one.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub actions: Option<Vec<String>>,
    #[wire(
        description = "Asks the server to number answers, so the app can drop what is left of one it stopped. Then `connected` says `numbered`, `answer` has its number, `speaking` comes before an answer's sound and `stopped` answers each `cancel`."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub numbered: Option<bool>,
    #[wire(
        description = "Asks for one continuous conversation: the microphone stays open from `listen` until `mute`, and the reader interrupts by talking. Needs `numbered`. A server that can do it says `live` in `connected`."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub live: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "Passes the reader's speech on from now. In a `live` conversation that lasts until `mute`. Otherwise it is one listening window, which closes when their words are heard in full, on `cancel`, or after 30 seconds."
)]
pub struct VoiceListen {
    #[wire(constant = "listen")]
    pub r#type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "A typed question, at most 2000 characters. Missing or blank text is ignored.")]
pub struct VoiceText {
    #[wire(constant = "text")]
    pub r#type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "Silences the answer under way. It also closes the listening window, except in a `live` conversation."
)]
pub struct VoiceCancel {
    #[wire(constant = "cancel")]
    pub r#type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "Stops passing the reader's speech on in a `live` conversation, until the next `listen`. The answer under way goes on, and what the reader had already said is still answered."
)]
pub struct VoiceMute {
    #[wire(constant = "mute")]
    pub r#type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "Changes how the voice answers from now on: spoken unless `text`.")]
pub struct VoiceChooseReplies {
    #[wire(constant = "replies")]
    pub r#type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub mode: Option<VoiceReplies>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "Ends the session.")]
pub struct VoiceEnd {
    #[wire(constant = "end")]
    pub r#type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "The voice has started: the reader may speak or type.")]
pub struct VoiceConnected {
    #[wire(constant = "connected")]
    pub r#type: String,
    #[wire(description = "Present when the app asked for numbered answers.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub numbered: Option<bool>,
    #[wire(description = "The actions the reader can ask for in this session.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub actions: Option<Vec<String>>,
    #[wire(description = "Present when the app asked for a continuous conversation and this is one.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub live: Option<bool>,
}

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
    description = "The reader asked for this action in the turn. The server has checked that it was offered and asked for once; the app carries it out."
)]
pub struct VoiceAction {
    #[wire(constant = "action")]
    pub r#type: String,
    pub action: String,
    pub turn: i64,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The voice stopped on its own (such as `voice_dropped`) or lost its account (`signed_out`); `ended` follows."
)]
pub struct VoiceDropped {
    #[wire(constant = "dropped")]
    pub r#type: String,
    pub code: String,
    #[wire(description = "The words to show.")]
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The session can't start, as a safe code (such as `sign_in_required`, `voice_consent_required` or `passage_out_of_reach`) and the words to show. The socket closes after it."
)]
pub struct VoiceDenied {
    #[wire(constant = "denied")]
    pub r#type: String,
    pub code: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The session is over: `closed`, `ended`, `stopped`, `dropped`, `idle` or `time_limit`, after so many seconds. The socket closes after it."
)]
pub struct VoiceEnded {
    #[wire(constant = "ended")]
    pub r#type: String,
    pub reason: String,
    pub seconds: i64,
}

macro_rules! voice_union {
    ($description:literal $name:ident { $($tag:literal => $variant:ident($inner:ty)),* $(,)? }) => {
        #[derive(Debug, Clone, PartialEq, Serialize)]
        #[serde(untagged)]
        pub enum $name {
            $($variant($inner)),*
        }

        impl Wire for $name {
            fn reference(registry: &mut Registry) -> Value {
                registry.named(stringify!($name), |registry| {
                    tagged(registry, $description, "type", &[$(($tag, <$inner as Wire>::reference)),*])
                })
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = Value::deserialize(deserializer)?;
                match value.get("type").and_then(Value::as_str) {
                    $(Some($tag) => serde_json::from_value(value).map(Self::$variant).map_err(D::Error::custom),)*
                    other => Err(D::Error::custom(format!("unknown message type {other:?}"))),
                }
            }
        }
    };
}

voice_union! {
    "What the reader's device sends on the voice socket, told apart by type."
    VoiceClientMessage {
        "open" => Open(VoiceOpen),
        "listen" => Listen(VoiceListen),
        "text" => Text(VoiceText),
        "cancel" => Cancel(VoiceCancel),
        "mute" => Mute(VoiceMute),
        "replies" => Replies(VoiceChooseReplies),
        "end" => End(VoiceEnd),
    }
}

voice_union! {
    "What the server sends on the voice socket, told apart by type."
    VoiceServerMessage {
        "connected" => Connected(VoiceConnected),
        "heard" => Heard(VoiceHeard),
        "answer" => Answer(VoiceAnswer),
        "speaking" => Speaking(VoiceSpeaking),
        "stopped" => Stopped(VoiceStopped),
        "speech" => Speech(VoiceSpeech),
        "action" => Action(VoiceAction),
        "dropped" => Dropped(VoiceDropped),
        "denied" => Denied(VoiceDenied),
        "ended" => Ended(VoiceEnded),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_told_apart_by_type() -> Result<(), serde_json::Error> {
        let cancel: VoiceClientMessage = serde_json::from_str(r#"{"type":"cancel"}"#)?;
        assert_eq!(
            cancel,
            VoiceClientMessage::Cancel(VoiceCancel {
                r#type: "cancel".into()
            })
        );
        let ended: VoiceServerMessage = serde_json::from_str(r#"{"type":"ended","reason":"idle","seconds":4}"#)?;
        assert_eq!(
            serde_json::to_string(&ended)?,
            r#"{"type":"ended","reason":"idle","seconds":4}"#
        );
        assert!(serde_json::from_str::<VoiceServerMessage>(r#"{"type":"surprise"}"#).is_err());
        Ok(())
    }
}
