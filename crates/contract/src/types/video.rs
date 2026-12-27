use serde::{Deserialize, Serialize};

use super::{PluginFolders, ScreenRelation};
use crate::wire::{Registry, Wire};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum VideoKind {
    Film,
    Series,
    Season,
    Episode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum VideoPictureKind {
    Poster,
    Backdrop,
    Still,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoPicture {
    pub kind: VideoPictureKind,
    #[wire(description = "Changes with the picture. Given back as v, the answer may be kept.")]
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoPlace {
    #[wire(minimum = 0)]
    pub position_ms: i64,
    #[wire(optional, minimum = 1)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
    #[wire(description = "The reader is somewhere in the middle, so playing goes on from here.")]
    pub going: bool,
    #[wire(description = "Watched to the end at least once.")]
    pub watched: bool,
    #[wire(description = "Seconds since 1970.")]
    pub changed_at: i64,
    #[wire(optional, description = "The device it was last watched on, by its name.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoWithin {
    #[wire(description = "The series, by its id.")]
    pub series: String,
    pub title: String,
    #[wire(optional, minimum = 0)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<i64>,
    #[wire(optional, minimum = 0)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoCard {
    pub work: String,
    pub kind: VideoKind,
    pub title: String,
    #[wire(optional, minimum = 1800, maximum = 9999)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i64>,
    #[wire(
        optional,
        minimum = 1,
        description = "As the server read it in the file. Absent until then, and for a series."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
    pub pictures: Vec<VideoPicture>,
    #[wire(optional, description = "Where this reader is. Absent when they never watched it.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<VideoPlace>,
    #[wire(optional, description = "The series an episode belongs to.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<VideoWithin>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoShelf {
    #[wire(description = "There is a film this reader may watch here. Without one, nothing about films is shown.")]
    pub films: bool,
    #[wire(description = "There is a series this reader may watch here.")]
    pub series: bool,
    pub works: Vec<VideoCard>,
    #[wire(optional, description = "Where the next page starts. Absent on the last one.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoCards {
    #[wire(
        description = "Newest first. A film the reader is in the middle of, and of a series the episode they are in or the next one."
    )]
    pub works: Vec<VideoCard>,
    #[wire(
        optional,
        format = "int64",
        description = "When the reader last watched, in seconds since 1970, if the first of works carries that on. Absent when the last thing they watched is finished and has no next episode."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_watched_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoMark {
    #[wire(minimum = 0)]
    pub start_ms: i64,
    #[wire(
        optional,
        description = "As it is in the file. It can give away what happens, so a scene the reader hasn't reached is shown by its number and time."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoFile {
    #[wire(description = "Such as video/mp4.")]
    pub media_type: String,
    #[wire(
        optional,
        description = "The codec of the picture as in RFC 6381, such as avc1.640028, so an app can tell before it starts whether the device plays it. Absent until the server has read the file."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    #[wire(minimum = 0)]
    pub width: i64,
    #[wire(minimum = 0)]
    pub height: i64,
    #[wire(description = "The codecs of its sound tracks, in the order of the file.")]
    pub sounds: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoBook {
    pub book: String,
    pub title: String,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    pub relation: ScreenRelation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoSeason {
    pub work: String,
    #[wire(optional, minimum = 0, description = "0 for extras outside every season.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<i64>,
    pub title: String,
    pub episodes: Vec<VideoCard>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoWork {
    pub card: VideoCard,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub genres: Vec<String>,
    #[wire(description = "There is a trailer this reader may watch here.")]
    pub trailer: bool,
    #[wire(optional, description = "What plays. Absent for a series.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<VideoFile>,
    pub marks: Vec<VideoMark>,
    #[wire(description = "The books it is linked to, of those this reader sees.")]
    pub books: Vec<VideoBook>,
    pub seasons: Vec<VideoSeason>,
    #[wire(
        optional,
        description = "The episode of a series to play now: the one the reader is in, the next one, or the first."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[wire(description = "This reader keeps it off every shared screen.")]
    pub off_tv: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoWatched {
    pub card: VideoCard,
    #[wire(description = "Seconds since 1970.")]
    pub started_at: i64,
    #[wire(description = "Seconds since 1970.")]
    pub ended_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoHistory {
    #[wire(description = "Newest first, and only what this reader may still watch.")]
    pub watched: Vec<VideoWatched>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoWatchedChange {
    #[wire(description = "Without it, the reader's place is taken away too.")]
    pub watched: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoOffTvChange {
    pub off_tv: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "snake_case")]
pub enum VideoPart {
    Main,
    Trailer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoPlayRequest {
    pub part: VideoPart,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoLine {
    #[wire(minimum = 0)]
    pub start_ms: i64,
    #[wire(minimum = 0)]
    pub end_ms: i64,
    #[wire(description = "Plain text. A new row starts at a line break.")]
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoSubtitleTrack {
    pub id: String,
    #[wire(
        optional,
        description = "The file's own code, usually three letters, or a tag such as pt-BR."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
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
    pub lines: Vec<VideoLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoSubtitleFile {
    #[wire(description = "The id of the same track among all subtitles.")]
    pub id: String,
    #[wire(description = "Where it is as WebVTT, below the server's address, with the ticket of what plays.")]
    pub address: String,
    #[wire(optional, description = "A tag such as en or pt-BR.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoSubtitles {
    pub tracks: Vec<VideoSubtitleTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoPlay {
    #[wire(description = "Names what plays when the app reports its place. It opens nothing by itself.")]
    pub play: String,
    #[wire(
        description = "Where the bytes are, below the server's address. It holds a ticket for this reader and video, so it needs no sign-in and must not be kept. It ends two minutes after the last request or report."
    )]
    pub address: String,
    #[wire(description = "Such as video/mp4.")]
    pub media_type: String,
    #[wire(
        minimum = 0,
        description = "Where this reader was. 0 at the start and for a trailer."
    )]
    pub start_ms: i64,
    #[wire(optional, minimum = 1)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
    #[wire(
        minimum = 1,
        description = "How often the app says where it is, also while it is paused. A trailer needs no reports."
    )]
    pub report_every_seconds: i64,
    pub marks: Vec<VideoMark>,
    #[wire(
        optional,
        description = "The files with subtitles beside the film, for a player that finds the ones inside it by itself."
    )]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtitles: Vec<VideoSubtitleFile>,
    #[wire(optional, description = "The episode after this one.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<VideoCard>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoReport {
    #[wire(minimum = 0, maximum = 604_800_000)]
    pub position_ms: i64,
    #[wire(
        optional,
        minimum = 1,
        maximum = 604_800_000,
        description = "As the player knows it."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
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
    #[wire(description = "Who may watch any of what it has. Only the admins until one of them says otherwise.")]
    pub readers: Vec<String>,
    #[wire(description = "The parts it says its videos are in, such as folders, and who may watch each.")]
    pub sections: Vec<AdminVideoSection>,
    #[wire(optional, description = "The folders it reads. Absent for a plugin that reads none.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folders: Option<PluginFolders>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminVideoSection {
    pub id: String,
    pub name: String,
    pub readers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VideoReaders {
    pub readers: Vec<String>,
    #[wire(
        optional,
        description = "Only for this part. Without it, for everything the plugin has."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
}

pub(super) fn register(registry: &mut Registry) {
    registry.include::<AdminVideo>();
    registry.include::<AdminVideoSection>();
    registry.include::<AdminVideoSource>();
    registry.include::<VideoBook>();
    registry.include::<VideoCard>();
    registry.include::<VideoCards>();
    registry.include::<VideoFile>();
    registry.include::<VideoHistory>();
    registry.include::<VideoKind>();
    registry.include::<VideoLine>();
    registry.include::<VideoMark>();
    registry.include::<VideoOffTvChange>();
    registry.include::<VideoPart>();
    registry.include::<VideoPicture>();
    registry.include::<VideoPictureKind>();
    registry.include::<VideoPlace>();
    registry.include::<VideoPlay>();
    registry.include::<VideoPlayRequest>();
    registry.include::<VideoReaders>();
    registry.include::<VideoReport>();
    registry.include::<VideoSeason>();
    registry.include::<VideoShelf>();
    registry.include::<VideoSubtitleTrack>();
    registry.include::<VideoSubtitleFile>();
    registry.include::<VideoSubtitles>();
    registry.include::<VideoWatched>();
    registry.include::<VideoWatchedChange>();
    registry.include::<VideoWithin>();
    registry.include::<VideoWork>();
}
