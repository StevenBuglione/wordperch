//! The text messages of the live voice session, the WebSocket at `/api/v2/me/voice/live`
//! (`x-wordperch-websockets`). Each is a JSON object told apart by its `type`; speech travels both ways
//! as binary frames beside them.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::wire::{Registry, Value, Wire, tagged};

/// How the voice answers: aloud as well as in words, or in words only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum VoiceReplies {
    Spoken,
    Text,
}

/// Opens the session on the reader's place: the server takes the passage from its own copy of the book,
/// within what the reader has read. The first message, sent within 10 seconds of connecting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct VoiceOpen {
    #[wire(constant = "open")]
    pub r#type: String,
    #[wire(min_length = 1, max_length = 128)]
    pub book_id: String,
    /// The chapter, as the book names it. Missing reads as an empty href.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    /// Where in the chapter the reader is. Missing reads as -1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub offset: Option<i32>,
    /// Spoken unless `text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub replies: Option<VoiceReplies>,
}

/// Opens one listening window: only then is the reader's speech passed on. It closes when their words are
/// heard in full, on `cancel`, or after 30 seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
pub struct VoiceListen {
    #[wire(constant = "listen")]
    pub r#type: String,
}

/// A typed question, at most 2000 characters. Missing or blank text is ignored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
pub struct VoiceText {
    #[wire(constant = "text")]
    pub r#type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub text: Option<String>,
}

/// Closes the listening window and silences the answer under way.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
pub struct VoiceCancel {
    #[wire(constant = "cancel")]
    pub r#type: String,
}

/// Changes how the voice answers from now on: spoken unless `text`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
pub struct VoiceChooseReplies {
    #[wire(constant = "replies")]
    pub r#type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub mode: Option<VoiceReplies>,
}

/// Ends the session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
pub struct VoiceEnd {
    #[wire(constant = "end")]
    pub r#type: String,
}

/// The voice has started: the reader may speak or type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
pub struct VoiceConnected {
    #[wire(constant = "connected")]
    pub r#type: String,
}

/// The reader's words as the voice hears them: pieces as they come, then the whole line with `final`. A
/// listening window that closes unheard sends an empty final line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
pub struct VoiceHeard {
    #[wire(constant = "heard")]
    pub r#type: String,
    pub text: String,
    pub r#final: bool,
}

/// The voice's answer in words: pieces as they come, then the whole line with `final`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
pub struct VoiceAnswer {
    #[wire(constant = "answer")]
    pub r#type: String,
    pub text: String,
    pub r#final: bool,
}

/// The voice stopped on its own (`codex_voice_dropped`) or lost its account (`signed_out`); `ended` follows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
pub struct VoiceDropped {
    #[wire(constant = "dropped")]
    pub r#type: String,
    pub code: String,
    /// The words to show.
    pub reason: String,
}

/// The session can't start, as a safe code (such as `sign_in_required`, `codex_voice_off` or
/// `passage_out_of_reach`) and the words to show. The socket closes after it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
pub struct VoiceDenied {
    #[wire(constant = "denied")]
    pub r#type: String,
    pub code: String,
    pub reason: String,
}

/// The session is over: `closed`, `ended`, `stopped`, `dropped`, `idle` or `time_limit`, after so many
/// seconds. The socket closes after it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
pub struct VoiceEnded {
    #[wire(constant = "ended")]
    pub r#type: String,
    pub reason: String,
    pub seconds: i64,
}

/// One text message of a tagged union: the variant its `type` names, written as that variant alone.
macro_rules! voice_union {
    ($description:literal $name:ident { $($tag:literal => $variant:ident($inner:ty)),* $(,)? }) => {
        #[doc = $description]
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
