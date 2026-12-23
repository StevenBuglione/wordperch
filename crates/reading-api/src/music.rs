use serde::{Deserialize, Serialize};
use wordperch_core::db::Db;

pub const MOST_CHAPTERS: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Album,
    Playlist,
    Track,
    None,
}

impl Kind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Album => "album",
            Self::Playlist => "playlist",
            Self::Track => "track",
            Self::None => "none",
        }
    }

    pub const fn of(name: &str) -> Option<Self> {
        match name.as_bytes() {
            b"album" => Some(Self::Album),
            b"playlist" => Some(Self::Playlist),
            b"track" => Some(Self::Track),
            b"none" => Some(Self::None),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub kind: Kind,
    pub source: String,
    pub item: String,
    pub title: String,
}

impl Choice {
    #[must_use]
    pub const fn silence() -> Self {
        Self {
            kind: Kind::None,
            source: String::new(),
            item: String::new(),
            title: String::new(),
        }
    }

    pub fn valid(&self) -> bool {
        let sized = |text: &str, most: usize| !text.is_empty() && text.len() <= most;
        if self.kind == Kind::None {
            return *self == Self::silence();
        }
        sized(&self.source, 64) && sized(&self.item, 500) && sized(&self.title, 1_200)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    pub on: bool,
    pub book: Option<Choice>,
    pub chapters: Vec<(String, Choice)>,
}

impl Chosen {
    pub fn at(&self, href: &str) -> Option<&Choice> {
        let chapter = self.chapters.iter().find(|(at, _)| at == href);
        chapter.map(|(_, choice)| choice).or(self.book.as_ref())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Part<'a> {
    Book,
    Chapters { edition: &'a str, hrefs: &'a [String] },
}

pub trait BookMusic<D: Db> {
    fn chosen(db: &D::Conn, principal: &str, book: &str, edition: Option<&str>) -> Result<Chosen, D::Failure>;
    fn choose(
        db: &D::Conn,
        principal: &str,
        book: &str,
        part: Part<'_>,
        choice: Option<&Choice>,
        now: i64,
    ) -> Result<(), D::Failure>;
    fn switch(db: &D::Conn, principal: &str, book: &str, on: bool, now: i64) -> Result<(), D::Failure>;
}
