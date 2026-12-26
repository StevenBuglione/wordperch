use serde::{Deserialize, Serialize};

use super::PluginFolders;
use crate::wire::{Registry, Wire};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum ScreenKind {
    Film,
    Series,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum ScreenRelation {
    Adaptation,
    LooselyBased,
    Novelisation,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum ScreenIdentifierKind {
    Imdb,
    Tmdb,
    Tvdb,
    Wikidata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum ScreenLinkAbout {
    Book,
    Series,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenIdentifier {
    pub kind: ScreenIdentifierKind,
    #[wire(min_length = 1, max_length = 40)]
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenFilm {
    pub id: String,
    pub kind: ScreenKind,
    pub title: String,
    #[wire(optional, minimum = 1800, maximum = 9999)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i64>,
    pub identifiers: Vec<ScreenIdentifier>,
    #[wire(
        minimum = 0,
        description = "How many copies the video plugins have. 0 for a film nobody has."
    )]
    pub copies: i64,
    #[wire(minimum = 0, description = "How many trailers the video plugins have.")]
    pub trailers: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenLink {
    pub id: String,
    #[wire(description = "Whether it is about this one book or every book in its series.")]
    pub about: ScreenLinkAbout,
    pub relation: ScreenRelation,
    pub film: ScreenFilm,
    #[wire(
        description = "Films the plugins have under the same title and year, when the linked film has no copy. An equal name alone never joins them, so the admin says whether one of them is it."
    )]
    pub suggestions: Vec<ScreenFilm>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenLinks {
    pub links: Vec<ScreenLink>,
    #[wire(
        optional,
        description = "The name of the series the book is in. Absent when it isn't in one."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenFilms {
    #[wire(description = "By title, and at most 50.")]
    pub films: Vec<ScreenFilm>,
    #[wire(description = "There are more, so more words help.")]
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenFilmNamed {
    pub kind: ScreenKind,
    #[wire(min_length = 1, max_length = 500)]
    pub title: String,
    #[wire(optional, minimum = 1800, maximum = 9999)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i64>,
    #[wire(max_items = 4)]
    pub identifiers: Vec<ScreenIdentifier>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenLinkChange {
    pub relation: ScreenRelation,
    #[wire(optional, description = "A film that was found, by its id. Give this or named.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub film: Option<String>,
    #[wire(
        optional,
        description = "A film typed in, whether a plugin has it or not. Give this or film."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named: Option<ScreenFilmNamed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenLinkNew {
    pub book: String,
    pub about: ScreenLinkAbout,
    pub film: ScreenLinkChange,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookScreen {
    pub films: Vec<BookFilm>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookFilm {
    pub work: String,
    pub kind: ScreenKind,
    pub title: String,
    #[wire(optional, minimum = 1800, maximum = 9999)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i64>,
    pub relation: ScreenRelation,
    #[wire(description = "There is a trailer this reader may watch here.")]
    pub trailer: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookTrailer {
    pub book: String,
    #[wire(description = "The film to play the trailer of.")]
    pub work: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookTrailers {
    #[wire(description = "Every book this reader sees whose film has a trailer they may watch here.")]
    pub books: Vec<BookTrailer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum VideoPart {
    Trailer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoPlayRequest {
    pub part: VideoPart,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoPlay {
    #[wire(
        description = "Where the bytes are, below the server's address. It holds a ticket for this reader and video, so it needs no sign-in and must not be kept. It ends two minutes after the last request."
    )]
    pub address: String,
    #[wire(description = "Such as video/mp4.")]
    pub media_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminVideo {
    #[wire(description = "The installed plugins that have videos.")]
    pub sources: Vec<AdminVideoSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminVideoSource {
    #[wire(description = "The plugin's id.")]
    pub id: String,
    pub name: String,
    #[wire(description = "Who may watch what it has. Only the admins until one of them says otherwise.")]
    pub readers: Vec<String>,
    #[wire(optional, description = "The folders it reads. Absent for a plugin that reads none.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folders: Option<PluginFolders>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoReaders {
    pub readers: Vec<String>,
}

pub(super) fn register(registry: &mut Registry) {
    registry.include::<AdminVideo>();
    registry.include::<AdminVideoSource>();
    registry.include::<BookFilm>();
    registry.include::<BookScreen>();
    registry.include::<BookTrailer>();
    registry.include::<BookTrailers>();
    registry.include::<ScreenFilm>();
    registry.include::<ScreenFilmNamed>();
    registry.include::<ScreenFilms>();
    registry.include::<ScreenIdentifier>();
    registry.include::<ScreenIdentifierKind>();
    registry.include::<ScreenKind>();
    registry.include::<ScreenLink>();
    registry.include::<ScreenLinkAbout>();
    registry.include::<ScreenLinkChange>();
    registry.include::<ScreenLinkNew>();
    registry.include::<ScreenLinks>();
    registry.include::<ScreenRelation>();
    registry.include::<VideoPart>();
    registry.include::<VideoPlay>();
    registry.include::<VideoPlayRequest>();
    registry.include::<VideoReaders>();
}
