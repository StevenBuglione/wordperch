use serde::{Deserialize, Serialize};

use crate::wire::{Registry, Wire};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(transparent)]
#[wire(schema = r##"{"type": "array", "items": {"$ref": "#/components/schemas/DisplayDevice"}}"##)]
pub struct DisplayDevices(pub serde_json::Value);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RemoteCommandInput {
    #[wire(
        description = "pause, play, next or previous for a TV that is reading; open:<book id> asks a TV that is on to open that book at the reader's place (409 display_not_on when it is off). While a TV plays a film, pause and play act on the film. A TV that lists the skill in its state also takes open:<book id>:<pages, focus or listen>, back, forward, bookmark:<on or off>, settle (save the place now and pause), speed:<number>, mode:<pages, focus or listen>, chapter:<section, from 0>, place:<offset>:<href>, size:<up or down>, and text:<field id>:<all its text> or submit:<field id> for the text field it shows, show:<conversation id, or none> for the newest answer of a conversation, hear:<on or off> while the phone listens to the reader, key:<up, down, left, right, ok, hold, back or home> as its remote, card:<JSON with a title, a body and maybe a note> for a small card beside the words, uncard to take it away while it stands there, watch:<work id> to play that film or episode from the reader's place, seek:<seconds> to go to a place in the film, sound:<track id> and subtitles:<track id, or off> to choose from what the film has, and took:<handoff id> once the phone has opened what the TV handed over (409 display_cannot or display_field_closed otherwise). A page turn or key waits 3 seconds at most, a book or film 30 and the rest 10."
    )]
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RemoteNow {
    pub device_id: String,
    pub device: String,
    pub live: bool,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub mode: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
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
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passage: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passage_start: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passage_end: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub updated_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteField {
    #[wire(description = "Names the field while it is open: letters, digits and hyphens, 40 at most.")]
    pub id: String,
    pub label: String,
    #[wire(description = "What the field holds now.")]
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteHandoff {
    #[wire(description = "Names the request while it is open: letters, digits and hyphens, 40 at most.")]
    pub id: String,
    #[wire(description = "note, draft, chat, list, source or problem.")]
    pub kind: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub book_id: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "What to open: the notebook page of a note, the conversation of a chat or the unfinished note of a draft. A note or chat without it starts a new one, about bookId when given. For a chat the phone is the input only: what is asked there is shown on the TV."
    )]
    pub target: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "What the phone names it by: the book or the web page."
    )]
    pub title: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, description = "The web page of a source, always https.")]
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RemoteTrack {
    #[wire(description = "Names the track while the film is open: letters, digits and hyphens, 40 at most.")]
    pub id: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub name: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub language: Option<String>,
    #[wire(
        optional,
        description = "Only what is said or written in another language than the film's."
    )]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub forced: bool,
    #[wire(
        optional,
        description = "The sounds are written out too, for people who can't hear them."
    )]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sounds: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RemoteFilm {
    #[wire(description = "The film or episode, as VideoCard names it.")]
    pub work: String,
    pub title: String,
    #[serde(default)]
    #[wire(optional, nullable, description = "The series an episode belongs to.")]
    pub series: Option<String>,
    #[serde(default)]
    #[wire(optional, description = "Whether it is the trailer.")]
    pub trailer: bool,
    #[wire(description = "The place on screen when the TV said it. It moves on while playing is true.")]
    pub position_ms: i64,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub duration_ms: Option<i64>,
    #[serde(default)]
    #[wire(optional, description = "The sound to choose from, 24 at most.")]
    pub sounds: Vec<RemoteTrack>,
    #[serde(default)]
    #[wire(optional, description = "The subtitles to choose from, 24 at most.")]
    pub subtitles: Vec<RemoteTrack>,
    #[serde(default)]
    #[wire(optional, nullable, description = "The sound that plays.")]
    pub sound: Option<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "The subtitles on screen. Absent when they are off."
    )]
    pub subtitle: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RemoteScreen {
    pub device_id: String,
    pub device: String,
    pub live: bool,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub mode: Option<String>,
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
    #[wire(description = "The skills this TV takes requests for. Empty for a TV app from before them.")]
    pub can: Vec<String>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "The text field the TV shows, which the phone can type in."
    )]
    pub field: Option<RemoteField>,
    #[serde(default)]
    #[wire(
        optional,
        nullable,
        description = "The conversation whose newest answer the TV shows."
    )]
    pub showing: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable, description = "What the TV asks the phone to open.")]
    pub handoff: Option<RemoteHandoff>,
    #[serde(default)]
    #[wire(optional, nullable, description = "The film the TV plays, while mode is film.")]
    pub film: Option<RemoteFilm>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passage: Option<String>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passage_start: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub passage_end: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub updated_at: Option<i64>,
    #[wire(description = "Somebody at this TV says they are this reader. The phone asks and answers with turn.")]
    pub asks: bool,
    #[wire(description = "The reader wants to be asked on their phone before this TV shows their things again.")]
    pub ask_first: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Whether the reader lets this TV use their own AI account. Change it with setDisplayAi."
    )]
    pub ai: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Only for a reader with an AI account that is paid by use: whether this TV may use that one too. Change it with setDisplayAi."
    )]
    pub ai_by_use: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct RemoteScreens {
    #[wire(description = "Send it back as after to wait for the next change.")]
    pub version: String,
    pub devices: Vec<RemoteScreen>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Where this reader's changes stand. Read an open page again when it differs from the last one. Send it back as known to be answered as soon as it changes."
    )]
    pub changed: Option<String>,
}

pub(super) fn register(registry: &mut Registry) {
    registry.include::<RemoteCommandInput>();
    registry.include::<RemoteField>();
    registry.include::<RemoteTrack>();
    registry.include::<RemoteFilm>();
    registry.include::<RemoteHandoff>();
    registry.include::<RemoteNow>();
    registry.include::<RemoteScreen>();
    registry.include::<RemoteScreens>();
}
