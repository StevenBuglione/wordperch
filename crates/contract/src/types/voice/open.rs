use serde::{Deserialize, Serialize};

use super::VoiceReplies;
use crate::wire::Wire;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[wire(
    description = "Why a conversation starts: `catchUp`, a short spoken recap up to the reader's place and an offer to go on, or `remember`, where the voice asks what the reader remembers and fills in the rest."
)]
pub enum VoicePurpose {
    CatchUp,
    Remember,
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
        description = "Says the app can show the work behind a spoken question while it runs: it gets `thinking` and `step`. Needs `live`. A server that can send them says `thinks` in `connected`."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub thinks: Option<bool>,
    #[wire(
        description = "Says the app can show a card that waits for the reader's own press, such as a change to one of their helpers: it gets `card`. Needs `live`. A server that can send one says `cards` in `connected`."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub cards: Option<bool>,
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
    #[wire(
        description = "Says the app can follow writing in the notebook: it gets `wrote`, answers each with `painted` and sends `page` as the reader opens and leaves pages. Needs `live`. A server that writes in this session says `pages` in `connected`."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub pages: Option<bool>,
    #[wire(
        description = "Why the reader starts this conversation. `speaksFirst` in `connected` says who begins: the voice, without `listen` and without being asked, or the reader, because not every voice can. Needs `live` and a book, with `href` and `offset` at the saved place, not at the first line in view. Left out or null, the voice waits for the reader. A server that opens it this way repeats it in `connected`; one that doesn't know the purpose answers `denied` with `voice_purpose_unknown`, and an older one leaves it out of `connected`."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, nullable)]
    pub purpose: Option<VoicePurpose>,
    #[wire(
        description = "The notebook page the reader has open. Used with `pages`.",
        min_length = 1,
        max_length = 64
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub page: Option<String>,
    #[wire(
        description = "The block they have chosen on it, which is what they mean by this or that line.",
        min_length = 1,
        max_length = 64
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub block: Option<String>,
}
