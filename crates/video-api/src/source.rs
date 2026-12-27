use std::fmt::Debug;
use std::future::Future;
use std::pin::Pin;

pub type Pending<'a, T> = Pin<Box<dyn Future<Output = Result<T, Failure>> + Send + 'a>>;

pub const MOST_LISTED: usize = 1_000;
pub const MOST_ITEMS: usize = 100;
pub const MOST_OF_A_SOURCE: usize = 250_000;
pub const LONGEST_ID: usize = 500;
pub const LONGEST_TITLE: usize = 500;
pub const LONGEST_SUMMARY: usize = 10_000;
pub const MOST_GENRES: usize = 10;
pub const MOST_BESIDE: usize = 40;
pub const NAME: &str = "name";
pub const IDENTIFIERS: [&str; 4] = ["imdb", "tmdb", "tvdb", "wikidata"];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    #[error("sign in to the video service first")]
    NotSignedIn,
    #[error("the video isn't there any more")]
    NotFound,
    #[error("this account may not see it")]
    NotAllowed,
    #[error("this video can't be played: {0}")]
    CannotPlay(String),
    #[error("the video source is busy")]
    Busy(Option<u32>),
    #[error("the video source can't be reached")]
    Unreachable,
    #[error("{0}")]
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Film,
    Series,
    Season,
    Episode,
    Collection,
    Clip,
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::Film,
        Self::Series,
        Self::Season,
        Self::Episode,
        Self::Collection,
        Self::Clip,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Film => "FILM",
            Self::Series => "SERIES",
            Self::Season => "SEASON",
            Self::Episode => "EPISODE",
            Self::Collection => "COLLECTION",
            Self::Clip => "CLIP",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClipKind {
    Trailer,
    Teaser,
    Featurette,
    Interview,
    BehindTheScenes,
    DeletedScene,
    Other,
}

impl ClipKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Trailer => "TRAILER",
            Self::Teaser => "TEASER",
            Self::Featurette => "FEATURETTE",
            Self::Interview => "INTERVIEW",
            Self::BehindTheScenes => "BEHIND_THE_SCENES",
            Self::DeletedScene => "DELETED_SCENE",
            Self::Other => "OTHER",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Identifier {
    pub kind: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub id: String,
    pub file: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub revision: String,
    pub kind: Kind,
    pub title: String,
    pub parent: Option<String>,
    pub number: Option<u32>,
    pub clip: Option<ClipKind>,
    pub year: Option<u16>,
    pub section: Option<String>,
    pub identifiers: Vec<Identifier>,
    pub minimum_age: Option<u8>,
    pub versions: Vec<Version>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub revision: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    pub rows: Vec<Listed>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePlace {
    pub folder: String,
    pub path: String,
    pub stamp: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub version: String,
    pub place: FilePlace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    pub id: String,
    pub summary: Option<String>,
    pub genres: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PictureKind {
    Poster,
    Backdrop,
    Still,
}

impl PictureKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Poster => "POSTER",
            Self::Backdrop => "BACKDROP",
            Self::Still => "STILL",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub kind: PictureKind,
    pub place: FilePlace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    pub id: String,
    pub pictures: Vec<Picture>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtitles {
    pub version: String,
    pub place: FilePlace,
    pub language: Option<String>,
    pub name: Option<String>,
    pub forced: bool,
    pub sounds: bool,
}

impl Subtitles {
    pub fn readable(path: &str) -> bool {
        let ending = path.rsplit_once('.').map(|(_, ending)| ending);
        ending.is_some_and(|ending| ["srt", "vtt"].iter().any(|known| ending.eq_ignore_ascii_case(known)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtitled {
    pub id: String,
    pub files: Vec<Subtitles>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Mp4,
    QuickTime,
    WebM,
    Matroska,
}

impl Format {
    pub fn of(path: &str) -> Option<Self> {
        let (_, ending) = path.rsplit_once('.')?;
        Some(match ending.to_ascii_lowercase().as_str() {
            "mp4" | "m4v" => Self::Mp4,
            "mov" => Self::QuickTime,
            "webm" => Self::WebM,
            "mkv" => Self::Matroska,
            _ => return None,
        })
    }

    pub const fn content_type(self) -> &'static str {
        match self {
            Self::Mp4 => "video/mp4",
            Self::QuickTime => "video/quicktime",
            Self::WebM => "video/webm",
            Self::Matroska => "video/x-matroska",
        }
    }
}

#[derive(Debug)]
pub struct Opened {
    pub file: std::fs::File,
    pub size: u64,
}

pub trait Source: Debug + Send + Sync {
    fn sections(&self) -> Pending<'_, Vec<Section>>;
    fn catalogue<'a>(&'a self, after: Option<&'a str>) -> Pending<'a, Listing>;
    fn items<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Item>>;
    fn file<'a>(&'a self, item: &'a str, version: &'a str) -> Pending<'a, FilePlace>;
    fn details<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Description>>;
    fn artwork<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Drawn>>;
    fn subtitles<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Subtitled>>;
    fn open(&self, place: &FilePlace) -> Result<Opened, Failure>;
}
