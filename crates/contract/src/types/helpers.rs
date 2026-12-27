use serde::{Deserialize, Serialize};

use super::books::CoverState;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "The reader's own helpers, newest first, and the ones WordPerch comes with.")]
#[serde(rename_all = "camelCase")]
pub struct Helpers {
    pub helpers: Vec<HelperRow>,
    pub examples: Vec<HelperExample>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum HelperState {
    #[serde(rename = "on")]
    On,
    #[serde(rename = "paused")]
    Paused,
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "stopped")]
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperRow {
    pub id: String,
    #[wire(description = "The one it was made from, such as `sunday-pick`. The app draws that one's picture.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub example: Option<String>,
    pub name: String,
    pub icon: String,
    #[wire(
        description = "`waiting`: something it uses isn't there any more. `stopped`: it failed three times in a row."
    )]
    pub state: HelperState,
    #[wire(description = "What it says about itself: its newest result, when it runs next, or the question it has.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub line: Option<String>,
    #[wire(description = "Books for its small picture, at most three.")]
    pub books: Vec<HelperBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub quote: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperExample {
    #[wire(description = "Such as `sunday-pick`. The app draws the picture that goes with it.")]
    pub id: String,
    pub name: String,
    pub icon: String,
    #[wire(description = "Books of the reader's own for its picture, at most five.")]
    pub books: Vec<HelperBook>,
    #[wire(description = "A short line the reader highlighted, for a helper that shows lines.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub quote: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "What a helper has to show: books, a line, or a sentence saying what will be here.")]
#[serde(rename_all = "camelCase")]
pub struct HelperCard {
    #[wire(description = "Newest first.")]
    pub books: Vec<HelperBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub quote: Option<HelperQuote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub empty: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub press: Option<HelperPress>,
    #[wire(description = "Only for a helper that writes on a page of its own in the reader's notes.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub diary: Option<HelperDiary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "The page a helper writes on, and what is on it.")]
#[serde(rename_all = "camelCase")]
pub struct HelperDiary {
    #[wire(description = "The notes page to open. Left out in a preview, before the first entry and once it is gone.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub page: Option<String>,
    pub title: String,
    #[wire(description = "Newest first. In a preview, what it would have written about the last few books.")]
    pub entries: Vec<HelperDiaryEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperDiaryEntry {
    #[wire(description = "Its `day` is when the reader finished it.")]
    pub book: HelperBook,
    #[wire(description = "Lines the reader highlighted, at most three.")]
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperBook {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub author: Option<String>,
    #[wire(
        description = "How long it takes this reader, in words: \"About 2 hours\". Left out for a book being read, which has what is left instead."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub length: Option<String>,
    #[wire(description = "When the helper chose it, in words: \"Yesterday\".")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub day: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0, maximum = 100)]
    pub progress_percent: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub words_left: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub minutes_left: Option<i64>,
    #[wire(description = "As for a book of the catalog: `none` and `replaced` ask for a drawn cover.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub cover_state: Option<CoverState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperQuote {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub book: Option<HelperBook>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperPress {
    pub rule: String,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperSentence {
    pub words: Vec<HelperWord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperWord {
    pub text: String,
    #[wire(description = "Only for a word the reader can change.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub turn: Option<HelperTurn>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum HelperTurnKind {
    #[serde(rename = "one")]
    One,
    #[serde(rename = "clock")]
    Clock,
    #[serde(rename = "collection")]
    Collection,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperTurn {
    #[wire(description = "Which word it is. Send it back with the new value.")]
    pub place: String,
    pub title: String,
    #[wire(description = "What it says now, as a value. Empty when nothing is chosen.")]
    pub now: String,
    pub kind: HelperTurnKind,
    #[wire(description = "Choosing nothing is fine too: send an empty value.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub optional: Option<bool>,
    #[wire(description = "What was chosen isn't there any more.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub lost: Option<bool>,
    #[wire(description = "Empty for a clock: send a time such as `16:00`.")]
    pub options: Vec<HelperOption>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperOption {
    pub value: String,
    pub words: String,
    #[wire(description = "For a collection: how many books it holds.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub count: Option<i64>,
    #[wire(description = "For a collection: up to three of its books, for their covers.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub books: Option<Vec<HelperBook>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HelperChange {
    #[wire(max_length = 200)]
    pub place: String,
    #[wire(max_length = 200)]
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HelperTry {
    #[wire(max_length = 40)]
    pub example: String,
    #[wire(description = "Every word changed so far, in order. At most 40.")]
    pub changes: Vec<HelperChange>,
    #[wire(max_length = 64, description = "The device's time zone, such as `Europe/Madrid`.")]
    pub zone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "What a helper would do with the reader's own books. Nothing is kept.")]
#[serde(rename_all = "camelCase")]
pub struct HelperPreview {
    pub example: String,
    pub name: String,
    pub icon: String,
    #[wire(description = "What it does.")]
    pub sentences: Vec<HelperSentence>,
    #[wire(description = "What you see of it, when that isn't already what it does.")]
    pub also: Vec<HelperSentence>,
    #[wire(description = "Such as \"Your first Sunday\".")]
    pub title: String,
    #[wire(description = "What it would show then. The books after the first are others that fit.")]
    pub card: HelperCard,
    #[wire(description = "How many fit what it looks for. Left out when it doesn't choose.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub fits: Option<i64>,
    #[wire(description = "The same in words: \"one of 14 that fit\". Only when more than one fits.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub fits_words: Option<String>,
    #[wire(description = "What it can see and change, in words.")]
    pub may: String,
    #[wire(description = "Send it back to keep exactly this.")]
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HelperKeep {
    #[wire(
        format = "uuid",
        description = "The same ID keeps one helper, however often it is sent."
    )]
    pub operation_id: String,
    #[wire(max_length = 40)]
    pub example: String,
    #[wire(description = "As in the preview. At most 40.")]
    pub changes: Vec<HelperChange>,
    pub fingerprint: String,
    #[wire(max_length = 64)]
    pub zone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Helper {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub example: Option<String>,
    pub name: String,
    pub icon: String,
    pub state: HelperState,
    pub on_tv: bool,
    #[wire(description = "How many messages it may send a day, one to three. Left out when it sends none.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub messages: Option<i64>,
    #[wire(description = "What it does.")]
    pub sentences: Vec<HelperSentence>,
    #[wire(description = "What you see of it, when that isn't already what it does.")]
    pub also: Vec<HelperSentence>,
    pub card: HelperCard,
    #[wire(description = "What to call the books after the first: \"Sundays before\".")]
    pub before: String,
    #[wire(description = "When it runs next, in words: \"Sunday at 4 pm\".")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub next: Option<String>,
    pub may: String,
    #[wire(description = "Why it stopped, in words.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub stopped: Option<String>,
    #[wire(description = "Exactly what it is made of now. Compare it with the ones on a suggestion from a chat.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub fingerprint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "One thing at a time: words, a version to go back to, on or off, the TV, or messages.")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HelperEdit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub changes: Option<Vec<HelperChange>>,
    #[wire(
        description = "Only with `changes`: what the helper was made of when they were shown. Anything else by now is `helper_changed`."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64)]
    pub from: Option<String>,
    #[wire(description = "Only with `changes`: what they were shown to make of it. Sending it again changes nothing.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64)]
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1)]
    pub back_to: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub on: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub on_tv: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 1, maximum = 3)]
    pub messages: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HelperPressed {
    #[wire(format = "uuid", description = "The same ID presses once.")]
    pub operation_id: String,
    #[wire(max_length = 40)]
    pub rule: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HelperClock {
    #[wire(max_length = 64, description = "The device's time zone, such as `Europe/Madrid`.")]
    pub zone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "What a helper did and how it was changed, newest first.")]
#[serde(rename_all = "camelCase")]
pub struct HelperHistory {
    pub runs: Vec<HelperRun>,
    pub versions: Vec<HelperVersion>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum HelperRunEnded {
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "nothing")]
    Nothing,
    #[serde(rename = "missed")]
    Missed,
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "failed")]
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum HelperRunUndo {
    #[serde(rename = "nothing")]
    Nothing,
    #[serde(rename = "possible")]
    Possible,
    #[serde(rename = "done")]
    Done,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperRun {
    pub id: String,
    #[wire(description = "In words: \"Sunday at 4 pm\".")]
    pub when: String,
    #[wire(description = "The reader asked for it, as against its own time.")]
    pub pressed: bool,
    #[wire(
        description = "`nothing`: nothing fitted. `missed`: the server was off that day. `waiting`: something it uses was gone."
    )]
    pub ended: HelperRunEnded,
    pub books: Vec<HelperBook>,
    #[wire(description = "The message it wrote.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub message: Option<String>,
    #[wire(description = "The message was sent. It can't be called back.")]
    pub told: bool,
    pub undo: HelperRunUndo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HelperVersion {
    #[wire(minimum = 1)]
    pub version: i64,
    pub when: String,
    pub sentence: String,
    #[wire(description = "The one in use.")]
    pub now: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "Helpers on Home. Left out when the reader has none to show and none to be offered.")]
#[serde(rename_all = "camelCase")]
pub struct HomeHelpers {
    #[wire(description = "Offer the reader a first helper. Never on a TV, and never again once it was closed.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub offer: Option<bool>,
    pub cards: Vec<HomeHelper>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct HomeHelper {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub example: Option<String>,
    pub name: String,
    pub icon: String,
    pub card: HelperCard,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "Whether readers can have helpers and what they cost the server. Never what a helper contains.")]
#[serde(rename_all = "camelCase")]
pub struct AdminHelpers {
    pub on: bool,
    pub helpers: i64,
    pub readers_with_helpers: i64,
    #[wire(description = "In the last seven days.")]
    pub runs: i64,
    #[wire(description = "How long those runs took the server, in milliseconds.")]
    pub took_ms: i64,
    pub readers: Vec<AdminHelpersReader>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminHelpersReader {
    pub id: String,
    pub name: String,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[wire(description = "Turns helpers on or off for one reader, or for everybody when no reader is named.")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminHelpersChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 64)]
    pub reader: Option<String>,
    pub on: bool,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<AdminHelpers>();
    registry.include::<AdminHelpersChange>();
    registry.include::<AdminHelpersReader>();
    registry.include::<Helper>();
    registry.include::<HelperBook>();
    registry.include::<HelperCard>();
    registry.include::<HelperChange>();
    registry.include::<HelperClock>();
    registry.include::<HelperDiary>();
    registry.include::<HelperDiaryEntry>();
    registry.include::<HelperEdit>();
    registry.include::<HelperExample>();
    registry.include::<HelperHistory>();
    registry.include::<HelperKeep>();
    registry.include::<HelperOption>();
    registry.include::<HelperPress>();
    registry.include::<HelperPressed>();
    registry.include::<HelperPreview>();
    registry.include::<HelperQuote>();
    registry.include::<HelperRow>();
    registry.include::<HelperRun>();
    registry.include::<HelperSentence>();
    registry.include::<HelperTry>();
    registry.include::<HelperTurn>();
    registry.include::<HelperVersion>();
    registry.include::<HelperWord>();
    registry.include::<Helpers>();
    registry.include::<HomeHelper>();
    registry.include::<HomeHelpers>();
}
