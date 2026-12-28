use serde::{Deserialize, Serialize};

use super::{Checkpoint, RemoteField, RemoteFilm, RemoteHandoff};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayBookOpen {
    pub edition_id: String,
    pub title: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub author: Option<String>,
    pub href: String,
    pub offset: i64,
    pub sections: Vec<DisplaySectionInfo>,
    pub text: String,
    pub sha256: String,
    #[wire(description = "The saved place's revision, which the TV saves against.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["pdf", "pdf-scan", "comic", null], "description": "As for ReadingCopy."}"#
    )]
    pub layout: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        schema = r#"{"type": ["string", "null"], "enum": ["another_edition", null], "description": "As for ReadingCopy."}"#
    )]
    pub place_notice: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "As for ReadingCopy.")]
    pub place_elsewhere: Option<super::PlaceElsewhere>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayNowInput {
    pub mode: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub edition_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub title: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub offset: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub playing: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayNowReply {
    pub commands: Vec<RemoteCommand>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayProgressSave {
    pub href: String,
    pub offset: i64,
    #[wire(
        description = "The revision this TV last saw. When another device has saved since, nothing is written and the reply carries that place."
    )]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub expected_revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayReading {
    pub title: String,
    pub word: String,
    pub revision: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySaveReply {
    pub saved: bool,
    pub checkpoint: Checkpoint,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySectionContent {
    pub href: String,
    pub text: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySectionInfo {
    pub href: String,
    pub index: i64,
    pub length: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub minutes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub notes: Option<i64>,
    #[wire(description = "Words in the section, for time at the reader's Reading speed")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub words: Option<i64>,
    #[wire(description = "Completed with Complete chapter, at its end in playback, or read through")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub completed: Option<bool>,
    #[wire(
        description = "The section's name in the book's own table of contents. Absent when the book doesn't name it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 200)]
    pub title: Option<String>,
    #[wire(description = "How deep the name is in the book's table of contents, 0 at the top.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0, maximum = 2)]
    pub depth: Option<i64>,
    #[wire(
        description = "The first words of a section that the book gives neither a name nor a printed number, shortened at a word. They are the book's own text, not a title. Absent for every other section."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, max_length = 60)]
    pub opening: Option<String>,
    #[wire(description = "True for a section without a name that holds a picture and no words. Absent otherwise.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub picture: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct NoteDraft {
    pub id: String,
    pub book_id: String,
    pub href: String,
    pub start: i64,
    pub end: i64,
    pub quote: String,
    pub body: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub from_device: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RemoteCommand {
    pub id: String,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StudyOperation {
    pub operation: String,
    pub status: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DisplayStateInput {
    #[wire(
        description = "home, pages, focus, listen or film. Send film only when DisplayWaiting.takes lists it, and film with it."
    )]
    pub mode: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub edition_id: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub title: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, description = "The chapter's name.")]
    pub chapter: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, description = "The section on screen, from 0.")]
    pub section: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub href: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub offset: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub percent: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub playing: Option<bool>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "Words a minute in Focus, percent of the voice's own speed while listening."
    )]
    pub speed: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub slowest: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub fastest: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable, description = "Whether the place on screen is the saved one.")]
    pub saved: Option<bool>,
    #[serde(default)]
    #[wire(optional, nullable, description = "Whether the place on screen is bookmarked.")]
    pub bookmarked: Option<bool>,
    #[serde(default)]
    #[wire(
        optional,
        description = "The skills this TV takes requests for, as RemoteCommandInput names them."
    )]
    pub can: Vec<String>,
    #[serde(default)]
    #[wire(optional, nullable, description = "The text field on screen. Never a password.")]
    pub field: Option<RemoteField>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "The conversation whose newest answer is on screen, because the reader's phone asked for it."
    )]
    pub showing: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "What the reader chose on the TV to go on with on the phone. Send it only when DisplayWaiting.takes lists handoff."
    )]
    pub handoff: Option<RemoteHandoff>,
    #[serde(default)]
    #[wire(optional, nullable, description = "The film on screen, while mode is film.")]
    pub film: Option<RemoteFilm>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayPhone {
    #[wire(description = "Whether a phone of this reader is open now, so it can be asked to be the TV's input.")]
    pub near: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayWaiting {
    pub commands: Vec<RemoteCommand>,
    #[wire(description = "Changes when the server starts again. The TV then sends its state again.")]
    pub server: String,
    #[serde(default)]
    #[wire(
        optional,
        description = "What this server takes in DisplayStateInput beyond the first version: showing, handoff and film."
    )]
    pub takes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Where this reader's changes stand. Read an open page again when it differs from the last one. Send it back as known to be answered as soon as it changes."
    )]
    pub changed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Whether this reader lets this TV use their own AI account. While it is false, everything that would ask it answers 403 tv_ai_off."
    )]
    pub ai: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Whether that includes what the reader pays for by use. While it is false, a model that costs them money answers 403 tv_ai_by_use_off."
    )]
    pub ai_by_use: Option<bool>,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<DisplayBookOpen>();
    registry.include::<DisplayNowInput>();
    registry.include::<DisplayNowReply>();
    registry.include::<DisplayPhone>();
    registry.include::<DisplayProgressSave>();
    registry.include::<DisplayReading>();
    registry.include::<DisplaySaveReply>();
    registry.include::<DisplaySectionContent>();
    registry.include::<DisplaySectionInfo>();
    registry.include::<DisplayStateInput>();
    registry.include::<DisplayWaiting>();
}
