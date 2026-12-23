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
    description = "Opens the session. With a book it opens on the reader's place: the server takes the passage from its own copy of the book, within what the reader has read. The first message, sent within 10 seconds of connecting."
)]
pub struct VoiceOpen {
    #[wire(constant = "open")]
    pub r#type: String,
    #[wire(
        description = "The book the reader talks about. Leave it out for a conversation about no book, which needs `numbered` and `live` and gets no passage, no pictures and no actions.",
        min_length = 1,
        max_length = 128
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book_id: Option<String>,
    #[wire(description = "The chapter, as the book names it. Missing reads as an empty href.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    #[wire(description = "Where in the chapter the reader is. Missing reads as -1.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub offset: Option<i32>,
    #[wire(
        description = "Where the words the reader selected end, when they talk about a selection. A note is linked to exactly those words."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub until: Option<i32>,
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
        description = "Says the app understands `question`, `unclear` and `outcome` and answers each `action` with `performed`. Without it only `bookmark` is offered, and the app saves it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub tracked: Option<bool>,
    #[wire(
        description = "Asks for one continuous conversation: the microphone stays open from `listen` until `mute`, and the reader interrupts by talking. Needs `numbered`. A server that can do it says `live` in `connected`."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub live: Option<bool>,
    #[wire(
        description = "Says the app can draw: it gets `show` and `working` and sends `touch`. Needs `live`. A server that shows things in this session says `shows` in `connected`."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shows: Option<bool>,
    #[wire(
        description = "Says the app has told the reader that their words and the answers are saved in their chat. Needs `live`. Audio is never saved. A server that saves them says `saves` in `connected`."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub saves: Option<bool>,
    #[wire(
        description = "The chat to go on with, about the same book. Used with `saves`. Without it the first saved words start a new chat, and `saved` names it.",
        min_length = 1,
        max_length = 64
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub thread: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "How much of an answer the reader heard, sent when it ends, is stopped or is talked over. Only that much is saved. Without it the server estimates."
)]
pub struct VoicePlayed {
    #[wire(constant = "played")]
    pub r#type: String,
    pub answer: i64,
    #[wire(description = "How much of its text, in UTF-16 units.", minimum = 0)]
    pub at: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The first words were saved, in this chat. The messages themselves arrive on the chat's own event stream, like typed ones."
)]
pub struct VoiceSaved {
    #[wire(constant = "saved")]
    pub r#type: String,
    pub thread: String,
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
    #[wire(description = "Present when the app can draw. False when this session has nothing to show.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shows: Option<bool>,
    #[wire(description = "Present when the words of this session are saved in the reader's chat.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub saves: Option<bool>,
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
    #[wire(description = "The finished turn that asked. Missing when the reader agreed to a `question` instead.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub turn: Option<i64>,
    #[wire(description = "Names this action, when actions are tracked. The app answers with `performed`.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub id: Option<String>,
    #[wire(description = "Where to go. The server has checked it against its own copy of the book.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub place: Option<VoicePlace>,
    #[wire(description = "Start reading aloud there. Only when the reader asked for that too.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub play: Option<bool>,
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
    description = "The session is over: `closed`, `ended`, `stopped`, `dropped`, `idle`, `time_limit` or `turn_limit` (the agent behind the voice worked too often), after so many seconds. The socket closes after it."
)]
pub struct VoiceEnded {
    #[wire(constant = "ended")]
    pub r#type: String,
    pub reason: String,
    pub seconds: i64,
    #[wire(description = "How many times the agent behind the voice worked. Sent to an app that asked for `shows`.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub turns: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[wire(description = "A place in the book.")]
pub struct VoicePlace {
    #[wire(description = "The chapter, as the book names it.")]
    pub href: String,
    #[wire(description = "Where in the chapter, in UTF-16 units.")]
    pub offset: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "What one voice action saved. An app that lost the answer reads this instead of asking for the action again."
)]
pub struct VoiceReceipt {
    pub id: String,
    #[wire(description = "`note` or `bookmark`.")]
    pub action: String,
    #[wire(description = "The note's or bookmark's id.")]
    pub target: String,
    pub undone: bool,
    #[wire(description = "False once it is undone, an hour old, or when the bookmark was already there.")]
    pub undoable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "Where the reader is now. Sent when they move during a talk, so the next action starts from there. Used only when actions are tracked."
)]
pub struct VoiceAt {
    #[wire(constant = "place")]
    pub r#type: String,
    pub href: String,
    pub offset: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "What the app did with a numbered `action`: whether it did it, where the reader is now and whether the book is being read aloud. The server answers with `outcome`."
)]
pub struct VoicePerformed {
    #[wire(constant = "performed")]
    pub r#type: String,
    pub id: String,
    pub done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub offset: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub playing: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "The reader tapped an answer to a `question`. Saying yes or no does the same.")]
pub struct VoiceConfirm {
    #[wire(constant = "confirm")]
    pub r#type: String,
    pub id: String,
    pub yes: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "Nothing has happened yet: the reader must agree first. For `note` it shows the words, the passage and the place that would be saved. For anything else, the reader's words didn't name it exactly, or the place is past what they have read. A yes by voice counts only in what they say next."
)]
pub struct VoiceQuestion {
    #[wire(constant = "question")]
    pub r#type: String,
    pub id: String,
    pub action: String,
    pub place: VoicePlace,
    #[wire(description = "True when `place` is past what the reader has read.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub ahead: Option<bool>,
    #[wire(description = "The reader's own words, for a note.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub words: Option<String>,
    #[wire(description = "The passage the note would be linked to.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub quote: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The reader seemed to ask for something, but it isn't clear what, so nothing happened. `reason` is `action`, `back` (a paragraph, or to where they were), `chapter`, `passage` or `words` (an empty note)."
)]
pub struct VoiceUnclear {
    #[wire(constant = "unclear")]
    pub r#type: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "What became of an action. `done`: the reader app moved, paused or started. `saved`: stored and read back. `already`: that bookmark was there. `undone`, `dismissed`: nothing is kept. `edge`: already at the `first` or `last` passage or chapter. `failed`: nothing happened, with a safe code as the reason."
)]
pub struct VoiceOutcome {
    #[wire(constant = "outcome")]
    pub r#type: String,
    pub id: String,
    pub action: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub place: Option<VoicePlace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub playing: Option<bool>,
    #[wire(
        description = "The reader can take it back: `DELETE /api/v2/me/voice/actions/{id}` for a note or bookmark, or the place they came from after a move."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub undo: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[wire(description = "Exact words in the book, for a link that opens it there.")]
pub struct VoiceSpan {
    #[wire(description = "The chapter, as the book names it.")]
    pub href: String,
    #[wire(description = "Where the words start, in UTF-16 units.")]
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[wire(description = "What the agent is reading.")]
pub struct VoiceLooking {
    pub chapter: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "A picture to draw while an answer is heard. The server has checked it against what the reader has read. The app waits until the reader has heard `at` characters and `sound` milliseconds of the answer, and drops it when the answer is stopped first. Every event holds the whole picture, so one that was missed changes nothing."
)]
pub struct VoiceShow {
    #[wire(constant = "show")]
    pub r#type: String,
    #[wire(description = "The answer it belongs to.")]
    pub answer: i64,
    #[wire(description = "Where in the answer's words it belongs, in UTF-16 units.")]
    pub at: i64,
    #[wire(description = "Milliseconds of the answer's sound that had arrived with that word.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sound: Option<i64>,
    #[wire(description = "Names the picture. The same name again changes it in place.")]
    pub surface: String,
    #[wire(
        description = "`quoted`: the book's own words. `known`: what WordPerch's index of the book says. `reading`: the agent's reading of it. `whatif`: not in the book."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub source: Option<String>,
    #[wire(description = "The picture in words, for a screen reader and for an app that can't draw it.")]
    pub plain: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapter: Option<i64>,
    #[wire(description = "The first words of the passage it comes from.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub quote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub place: Option<VoiceSpan>,
    #[wire(description = "The part of the picture before that this one grows out of.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub from: Option<String>,
    #[wire(
        description = "The chapter the agent has opened, or null once it is done. An event with it draws nothing else."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub looking: Option<VoiceLooking>,
    #[wire(description = "A2UI messages that draw the picture.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub messages: Option<Vec<Value>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[wire(
    description = "Whether the agent behind the voice is working on what the reader asked, and the chapter it has open when it reads one. Sent to an app that asked for `shows`."
)]
pub struct VoiceWorking {
    #[wire(constant = "working")]
    pub r#type: String,
    pub on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(
    description = "The reader touched a picture. A control keeps the value they gave it in every later picture. Anything else is asked as their next question, in the app's own words. The server ignores a picture that isn't up."
)]
pub struct VoiceTouch {
    #[wire(constant = "touch")]
    pub r#type: String,
    pub surface: String,
    #[wire(description = "The part they touched: its id, `answer`, `chapter:` with a number or `word:` with a word.")]
    pub thing: String,
    #[wire(description = "Where they set a control, or the id of the answer they chose.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub value: Option<Value>,
    #[wire(
        description = "The question it stands for, at most 200 characters.",
        max_length = 200
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub words: Option<String>,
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
        "place" => Place(VoiceAt),
        "performed" => Performed(VoicePerformed),
        "confirm" => Confirm(VoiceConfirm),
        "touch" => Touch(VoiceTouch),
        "played" => Played(VoicePlayed),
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
        "question" => Question(VoiceQuestion),
        "unclear" => Unclear(VoiceUnclear),
        "outcome" => Outcome(VoiceOutcome),
        "show" => Show(VoiceShow),
        "working" => Working(VoiceWorking),
        "saved" => Saved(VoiceSaved),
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
