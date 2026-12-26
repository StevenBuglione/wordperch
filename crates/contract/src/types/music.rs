use serde::{Deserialize, Serialize};

use crate::types::{PluginFolders, PluginPayer};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MusicSources {
    pub sources: Vec<MusicSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MusicSource {
    #[wire(description = "The plugin's id")]
    pub id: String,
    pub name: String,
    #[wire(description = "The host names the source talks to, separated by commas; empty when it talks to none")]
    pub destination: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "What the source says happens to what it is asked; absent when it says nothing"
    )]
    pub kept: Option<String>,
    pub paid_by: PluginPayer,
    pub can: MusicCapabilities,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a yes or no on the wire, and a later capability adds one without breaking an older app"
)]
pub struct MusicCapabilities {
    #[wire(description = "Whether it sends audio for this device to play")]
    pub streams: bool,
    #[wire(description = "Whether it plays somewhere else and is told what to do")]
    pub controls: bool,
    #[wire(description = "What can be listed: albums, playlists or tracks. Ignore a name you don't know.")]
    pub lists: Vec<String>,
    pub searches: bool,
    #[wire(description = "Covers. Without them, draw a plain cover from the title.")]
    pub artwork: bool,
    #[wire(description = "Artist, album, length and the like. Without them, only titles are known.")]
    pub metadata: bool,
    #[wire(description = "Whether a place to play has to be chosen before anything plays")]
    pub destinations: bool,
    #[wire(
        description = "What a controlled player can be told, as in MusicAction; empty for a source that only streams. Ignore a name you don't know."
    )]
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "lowercase")]
pub enum MusicAction {
    Play,
    Pause,
    Next,
    Previous,
    Seek,
    Volume,
    Repeat,
    Shuffle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "lowercase")]
pub enum MusicItemKind {
    Album,
    Playlist,
    Track,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MusicItem {
    pub id: String,
    pub kind: MusicItemKind,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Absent when the source knows only titles, and in what a player says is playing"
    )]
    pub details: Option<MusicDetails>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MusicDetails {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub album: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub track: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub disc: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub year: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub genre: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MusicPage {
    pub items: Vec<MusicItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Send it back as cursor for the next page; absent on the last one"
    )]
    pub next: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "lowercase")]
pub enum MusicRepeat {
    Off,
    All,
    One,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MusicPlaying {
    pub playing: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The album, playlist or track that was asked for")]
    pub item: Option<MusicItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub track: Option<MusicItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub position_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "0 to 100")]
    pub volume: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub repeat: Option<MusicRepeat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub shuffle: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MusicCommand {
    pub action: MusicAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "With play: the album, playlist or track to start. Left out, what was paused carries on."
    )]
    pub item: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "With seek")]
    pub seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "With volume: 0 to 100")]
    pub volume: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "With repeat")]
    pub repeat: Option<MusicRepeat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "With shuffle")]
    pub shuffle: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MusicDestinations {
    pub destinations: Vec<MusicDestination>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The name of the place this reader chose, once it is gone. Nothing plays until they choose again or press play."
    )]
    pub lost: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MusicDestination {
    pub id: String,
    pub name: String,
    #[wire(description = "Whether this reader chose it")]
    pub chosen: bool,
    #[wire(description = "Whether another reader is using it, so it can't be chosen now")]
    pub busy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MusicDestinationChoice {
    pub destination: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "lowercase")]
pub enum MusicChoiceKind {
    Album,
    Playlist,
    Track,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MusicChoice {
    #[wire(description = "none is the reader's choice of silence, which is not the same as having chosen nothing")]
    pub kind: MusicChoiceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub item: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The title when it was chosen, to show even if the music is gone"
    )]
    pub title: Option<String>,
    #[wire(description = "Whether the reader can use its source now. The choice is kept either way.")]
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct BookMusic {
    #[wire(description = "Whether the reader switched music on for this book. It starts off.")]
    pub on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "For every chapter without its own choice")]
    pub book: Option<MusicChoice>,
    pub chapters: Vec<ChapterMusic>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct ChapterMusic {
    #[wire(description = "A chapter of the edition, or heard:0, heard:1 and so on in an audiobook")]
    pub href: String,
    pub music: MusicChoice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "lowercase")]
pub enum BookMusicSet {
    Music,
    None,
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BookMusicChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Switches music on or off for this book. Choosing music alone doesn't. A button that uses this music for the book sends true with the choice."
    )]
    pub on: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "music chooses source and item, none chooses silence, and nothing takes the choice back"
    )]
    pub set: Option<BookMusicSet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub item: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The edition being read. It says which chapters come back, and is needed to choose for chapters."
    )]
    pub edition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The chapters to choose for. Left out, the choice is for the whole book."
    )]
    pub chapters: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MusicChapterChange {
    pub edition: String,
    #[wire(description = "The chapter just left")]
    pub from: String,
    #[wire(description = "The chapter now being read")]
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct MusicFollowed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The music for the chapter; absent when nothing is chosen or music is off"
    )]
    pub music: Option<MusicChoice>,
    #[wire(description = "Whether the choice differs from the last chapter's. When it doesn't, the music carries on.")]
    pub changed: bool,
    #[wire(description = "Whether a player elsewhere was told to play it. False for music this device plays itself.")]
    pub started: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminMusic {
    #[wire(description = "The installed plugins that play music")]
    pub sources: Vec<AdminMusicSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminMusicSource {
    #[wire(description = "The plugin's id")]
    pub id: String,
    pub name: String,
    #[wire(description = "The readers who may use it. Nobody may until the owner says so.")]
    pub readers: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, description = "The folders it reads; absent for a plugin that reads none")]
    pub folders: Option<PluginFolders>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MusicReaders {
    pub readers: Vec<String>,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<AdminMusic>();
    registry.include::<AdminMusicSource>();
    registry.include::<BookMusic>();
    registry.include::<BookMusicChange>();
    registry.include::<BookMusicSet>();
    registry.include::<ChapterMusic>();
    registry.include::<MusicAction>();
    registry.include::<MusicCapabilities>();
    registry.include::<MusicChapterChange>();
    registry.include::<MusicChoice>();
    registry.include::<MusicChoiceKind>();
    registry.include::<MusicCommand>();
    registry.include::<MusicDestination>();
    registry.include::<MusicDestinationChoice>();
    registry.include::<MusicDestinations>();
    registry.include::<MusicDetails>();
    registry.include::<MusicFollowed>();
    registry.include::<MusicItem>();
    registry.include::<MusicItemKind>();
    registry.include::<MusicPage>();
    registry.include::<MusicPlaying>();
    registry.include::<MusicReaders>();
    registry.include::<MusicRepeat>();
    registry.include::<MusicSource>();
    registry.include::<MusicSources>();
}
