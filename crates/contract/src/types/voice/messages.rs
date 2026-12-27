use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use super::{
    VoiceAction, VoiceAnswer, VoiceAt, VoiceCancel, VoiceCard, VoiceChooseReplies, VoiceConfirm, VoiceConnected,
    VoiceDenied, VoiceDropped, VoiceEnd, VoiceEnded, VoiceHeard, VoiceListen, VoiceMissed, VoiceMute, VoiceOpen,
    VoiceOutcome, VoicePage, VoicePainted, VoicePerformed, VoicePlayed, VoiceQuestion, VoiceSaved, VoiceShow,
    VoiceSpeaking, VoiceSpeech, VoiceStep, VoiceStopped, VoiceText, VoiceThinking, VoiceTouch, VoiceUnclear,
    VoiceWorking, VoiceWrote,
};
use crate::wire::{Registry, Value, Wire, tagged};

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
        "place" => Place(VoiceAt),
        "performed" => Performed(VoicePerformed),
        "confirm" => Confirm(VoiceConfirm),
        "touch" => Touch(VoiceTouch),
        "played" => Played(VoicePlayed),
        "page" => Page(VoicePage),
        "painted" => Painted(VoicePainted),
    }
}

voice_union! {
    "What the server sends on the voice socket, told apart by type."
    VoiceServerMessage {
        "connected" => Connected(VoiceConnected),
        "heard" => Heard(VoiceHeard),
        "missed" => Missed(VoiceMissed),
        "answer" => Answer(VoiceAnswer),
        "speaking" => Speaking(VoiceSpeaking),
        "stopped" => Stopped(VoiceStopped),
        "speech" => Speech(VoiceSpeech),
        "action" => Action(VoiceAction),
        "question" => Question(VoiceQuestion),
        "unclear" => Unclear(VoiceUnclear),
        "outcome" => Outcome(VoiceOutcome),
        "show" => Show(VoiceShow),
        "working" => Working(VoiceWorking),
        "thinking" => Thinking(VoiceThinking),
        "step" => Step(VoiceStep),
        "card" => Card(VoiceCard),
        "saved" => Saved(VoiceSaved),
        "wrote" => Wrote(VoiceWrote),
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
