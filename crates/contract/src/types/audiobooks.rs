use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "lowercase")]
pub enum AudiobookState {
    Ready,
    Protected,
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AudiobookPlace {
    #[wire(description = "The part being played, counted from 0")]
    pub part: u32,
    #[wire(description = "Milliseconds from the start of that part")]
    pub at_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Milliseconds from the start of the audiobook. Left out while the length of an earlier part isn't known."
    )]
    pub heard_ms: Option<i64>,
    pub revision: i32,
    pub saved_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The device that saved it")]
    pub saved_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct Audiobook {
    pub id: String,
    #[wire(description = "The library whose folder holds it")]
    pub library: String,
    pub title: String,
    pub authors: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub series: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub narrator: Option<String>,
    #[wire(
        description = "protected says that the files are copy-protected and can't be played here, unreadable that no file of it could be read"
    )]
    pub state: AudiobookState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Left out while the length of a part isn't known")]
    pub length_ms: Option<i64>,
    #[wire(description = "Whether it has a cover to ask for")]
    pub cover: bool,
    pub added_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Where this reader is. Left out before they begin.")]
    pub place: Option<AudiobookPlace>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AudiobookList {
    pub audiobooks: Vec<Audiobook>,
    #[wire(description = "How many there are in all")]
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AudiobookPart {
    #[wire(description = "Such as audio/mp4. A device may have no decoder for it.")]
    pub media_type: String,
    pub bytes: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub length_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AudiobookChapter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Left out when the files give it no name")]
    pub title: Option<String>,
    #[wire(description = "The part it begins and ends in, counted from 0")]
    pub part: u32,
    #[wire(description = "Milliseconds from the start of that part")]
    pub start_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Left out for the last chapter of a part whose length isn't known"
    )]
    pub end_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AudiobookDetails {
    pub audiobook: Audiobook,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub about: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub year: Option<u32>,
    #[wire(description = "Files of it that couldn't be read and are left out")]
    pub left_out: u32,
    #[wire(description = "Names the parts and their order. Send it back with a place.")]
    pub version: String,
    #[wire(description = "In the order they are played")]
    pub parts: Vec<AudiobookPart>,
    #[wire(description = "In order, and without gaps inside a part")]
    pub chapters: Vec<AudiobookChapter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AudiobookPlaceSave {
    #[wire(description = "The version of the audiobook being played")]
    pub version: String,
    pub part: u32,
    pub at_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub device: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DisplayAudiobookPlaceSave {
    #[wire(description = "The version of the audiobook being played")]
    pub version: String,
    pub part: u32,
    pub at_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The revision this place follows. Another device's newer place is then kept."
    )]
    pub expected_revision: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayAudiobookPlaceSaved {
    #[wire(description = "False when another device saved a place since, which is the one given")]
    pub saved: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub place: Option<AudiobookPlace>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct StaleAudiobookPlace {
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub current: Option<AudiobookPlace>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct CorrectedChapters {
    #[wire(description = "The files these chapters belong to, as in the audiobook")]
    pub version: String,
    #[wire(description = "How many corrections there are. 0 means that the chapters are the ones in the files.")]
    pub revision: u32,
    pub chapters: Vec<AudiobookChapter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub enum ChapterCorrectionKind {
    Title,
    Start,
    Remove,
    Undo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChapterCorrection {
    #[wire(description = "The version and revision that were shown. Another one is refused with audiobook_changed.")]
    pub version: String,
    pub revision: u32,
    pub kind: ChapterCorrectionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Its position in the chapters shown, from 0. Not for undo.")]
    pub chapter: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, min_length = 1, max_length = 300)]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        minimum = 1,
        description = "Milliseconds from the start of the chapter's part, after the start of the chapter before it and before its own end"
    )]
    pub start_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookRecording {
    #[wire(description = "The audiobook to ask for and to play")]
    pub id: String,
    #[wire(description = "True when the library has no text of the book, so that it can only be listened to")]
    pub alone: bool,
    #[wire(description = "False when its files are copy-protected or can't be read")]
    pub playable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "What all its files are: `mp3`, `m4a`, `flac`, `wav`, `ogg` or `opus`. Missing when they differ. Not every device plays `ogg` and `opus`."
    )]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub narrator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "Left out while the length of a part isn't known")]
    pub length_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "What this reader has yet to hear")]
    pub left_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        minimum = 0,
        maximum = 100,
        description = "How much this reader has heard. Left out before they begin."
    )]
    pub percent: Option<i64>,
    #[wire(description = "True when the reader last used the recording rather than the text")]
    pub latest: bool,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<Audiobook>();
    registry.include::<AudiobookChapter>();
    registry.include::<AudiobookDetails>();
    registry.include::<AudiobookList>();
    registry.include::<AudiobookPart>();
    registry.include::<AudiobookPlace>();
    registry.include::<AudiobookPlaceSave>();
    registry.include::<AudiobookState>();
    registry.include::<BookRecording>();
    registry.include::<ChapterCorrection>();
    registry.include::<ChapterCorrectionKind>();
    registry.include::<CorrectedChapters>();
    registry.include::<DisplayAudiobookPlaceSave>();
    registry.include::<DisplayAudiobookPlaceSaved>();
    registry.include::<StaleAudiobookPlace>();
}
