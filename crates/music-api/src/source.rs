use std::fmt::Debug;
use std::future::Future;
use std::pin::Pin;

pub type Pending<'a, T> = Pin<Box<dyn Future<Output = Result<T, Failure>> + Send + 'a>>;

pub const MOST_ITEMS: u32 = 100;
pub const LONGEST_ID: usize = 500;
pub const LONGEST_SEARCH: usize = 200;
pub const LARGEST_PICTURE: usize = 1024 * 1024;
pub const SMALLEST_SIZE: u32 = 64;
pub const LARGEST_SIZE: u32 = 1024;
pub const MOST_DESTINATIONS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    #[error("sign in to the music service first")]
    NotSignedIn,
    #[error("the music isn't there any more")]
    NotFound,
    #[error("this music can't be played")]
    CannotPlay,
    #[error("the music source can't do that")]
    NotSupported,
    #[error("the place it was playing is gone")]
    DestinationGone,
    #[error("the music service is busy")]
    Busy(Option<u32>),
    #[error("the music service can't be reached")]
    Unreachable,
    #[error("{0}")]
    Failed(String),
}

impl Failure {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::NotSignedIn => "music_not_signed_in",
            Self::NotFound => "music_not_found",
            Self::CannotPlay => "music_cannot_play",
            Self::NotSupported => "music_not_supported",
            Self::DestinationGone => "music_destination_gone",
            Self::Busy(_) => "music_busy",
            Self::Unreachable => "music_unreachable",
            Self::Failed(_) => "music_failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Album,
    Playlist,
    Track,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    pub title: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Details {
    pub id: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub seconds: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Albums,
    Playlists,
    Tracks,
    Search(String),
    Inside(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    pub items: Vec<Item>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Mp3,
    M4a,
    Flac,
    Wav,
    Ogg,
    Opus,
}

impl Format {
    pub const ALL: [Self; 6] = [Self::Mp3, Self::M4a, Self::Flac, Self::Wav, Self::Ogg, Self::Opus];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Flac => "flac",
            Self::Wav => "wav",
            Self::Ogg => "ogg",
            Self::Opus => "opus",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.code() == code)
    }

    pub const fn content_type(self) -> &'static str {
        match self {
            Self::Mp3 => "audio/mpeg",
            Self::M4a => "audio/mp4",
            Self::Flac => "audio/flac",
            Self::Wav => "audio/wav",
            Self::Ogg => "audio/ogg",
            Self::Opus => "audio/ogg; codecs=opus",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub format: Format,
    pub length: u64,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureType {
    Jpeg,
    Png,
    Webp,
}

impl PictureType {
    pub const fn content_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }

    pub fn of(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            Some(Self::Jpeg)
        } else if bytes.starts_with(b"\x89PNG") {
            Some(Self::Png)
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            Some(Self::Webp)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub kind: PictureType,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Off,
    All,
    One,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Play(String),
    Resume,
    Pause,
    Next,
    Previous,
    Seek(u32),
    Volume(u32),
    Repeat(Repeat),
    Shuffle(bool),
}

impl Command {
    pub const fn needs(&self) -> Control {
        match self {
            Self::Play(_) | Self::Resume => Control::Play,
            Self::Pause => Control::Pause,
            Self::Next => Control::Next,
            Self::Previous => Control::Previous,
            Self::Seek(_) => Control::Seek,
            Self::Volume(_) => Control::Volume,
            Self::Repeat(_) => Control::Repeat,
            Self::Shuffle(_) => Control::Shuffle,
        }
    }

    pub const fn starts(&self) -> bool {
        matches!(self, Self::Play(_) | Self::Resume | Self::Next | Self::Previous)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Now {
    pub playing: bool,
    pub item: Option<Item>,
    pub track: Option<Item>,
    pub position_seconds: Option<u32>,
    pub volume: Option<u32>,
    pub repeat: Option<Repeat>,
    pub shuffle: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub id: String,
    pub name: String,
    pub in_use: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plays {
    Streams,
    Controls,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Albums,
    Playlists,
    Tracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Play,
    Pause,
    Next,
    Previous,
    Seek,
    Volume,
    Repeat,
    Shuffle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extra {
    Artwork,
    Metadata,
    Destinations,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub plays: Vec<Plays>,
    pub lists: Vec<List>,
    pub searches: bool,
    pub controls: Vec<Control>,
    pub extras: Vec<Extra>,
}

impl Capabilities {
    pub fn streams(&self) -> bool {
        self.plays.contains(&Plays::Streams)
    }

    pub fn has(&self, extra: Extra) -> bool {
        self.extras.contains(&extra)
    }

    pub fn offers(&self, view: &View) -> bool {
        match view {
            View::Albums => self.lists.contains(&List::Albums),
            View::Playlists => self.lists.contains(&List::Playlists),
            View::Tracks => self.lists.contains(&List::Tracks),
            View::Search(_) => self.searches,
            View::Inside(_) => self.lists.iter().any(|list| *list != List::Tracks),
        }
    }

    pub fn does(&self, control: Control) -> bool {
        self.plays.contains(&Plays::Controls) && self.controls.contains(&control)
    }
}

pub trait Audio: Send + Debug {
    fn info(&self) -> &Info;
    fn next(&mut self) -> Pending<'_, Option<Vec<u8>>>;
}

fn unsupported<'a, T: Send + 'a>() -> Pending<'a, T> {
    Box::pin(std::future::ready(Err(Failure::NotSupported)))
}

pub trait Source: Send + Sync + Debug {
    fn capabilities(&self) -> Capabilities;
    fn browse<'a>(&'a self, view: &'a View, cursor: Option<&'a str>, limit: u32) -> Pending<'a, Page>;
    fn find<'a>(&'a self, id: &'a str) -> Pending<'a, Item>;

    fn open<'a>(&'a self, _track: &'a str, _offset: u64) -> Pending<'a, Box<dyn Audio>> {
        unsupported()
    }

    fn artwork<'a>(&'a self, _id: &'a str, _size: u32) -> Pending<'a, Option<Picture>> {
        unsupported()
    }

    fn describe<'a>(&'a self, _ids: &'a [String]) -> Pending<'a, Vec<Details>> {
        unsupported()
    }

    fn control<'a>(&'a self, _command: &'a Command, _destination: Option<&'a str>) -> Pending<'a, ()> {
        unsupported()
    }

    fn now<'a>(&'a self, _destination: Option<&'a str>) -> Pending<'a, Now> {
        unsupported()
    }

    fn destinations(&self) -> Pending<'_, Vec<Destination>> {
        unsupported()
    }

    fn choose<'a>(&'a self, _destination: &'a str) -> Pending<'a, ()> {
        unsupported()
    }
}
