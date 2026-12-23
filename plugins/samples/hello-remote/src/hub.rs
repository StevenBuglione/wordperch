use serde::Deserialize;
use serde::de::DeserializeOwned;
use wordperch_plugin::music::{
    Destination, Details, Item, Kind, LARGEST_PICTURE, MusicFailure, Page, Picture, PictureType,
};
use wordperch_plugin::service::{self, Incoming};

const LONGEST_ANSWER: usize = 1024 * 1024;

#[derive(Deserialize)]
struct Listed {
    playlists: Vec<Playlist>,
    next: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct Playlist {
    id: String,
    title: String,
}

#[derive(Deserialize)]
struct Described {
    details: Vec<Known>,
}

#[derive(Deserialize)]
struct Known {
    id: String,
    artist: Option<String>,
    seconds: Option<u32>,
    year: Option<u32>,
    genre: Option<String>,
}

#[derive(Deserialize)]
struct Speakers {
    speakers: Vec<Speaker>,
}

#[derive(Deserialize)]
struct Speaker {
    id: String,
    name: String,
    playing: bool,
}

impl From<Playlist> for Item {
    fn from(playlist: Playlist) -> Self {
        Self {
            id: playlist.id,
            kind: Kind::Playlist,
            title: playlist.title,
        }
    }
}

impl From<Known> for Details {
    fn from(known: Known) -> Self {
        Self {
            id: known.id,
            artist: known.artist,
            album: None,
            track: None,
            disc: None,
            seconds: known.seconds,
            year: known.year,
            genre: known.genre,
        }
    }
}

pub(crate) fn accepted(incoming: Incoming) -> Result<Incoming, MusicFailure> {
    let answer = incoming.answer();
    match MusicFailure::from_status(answer.status, answer.retry_after) {
        None => Ok(incoming),
        Some(MusicFailure::Failed(_)) => Err(MusicFailure::Failed(format!(
            "The hub answered with status {}.",
            answer.status
        ))),
        Some(failure) => Err(failure),
    }
}

pub(crate) fn asked<T: DeserializeOwned>(path: &str) -> Result<T, MusicFailure> {
    Ok(accepted(service::get(path)?)?.json(LONGEST_ANSWER)?)
}

pub(crate) fn named(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn valid(id: &str) -> Result<&str, MusicFailure> {
    named(id).then_some(id).ok_or(MusicFailure::NotFound)
}

pub(crate) fn playlists(cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure> {
    let after = match cursor {
        Some(cursor) => format!("&after={}", valid(cursor)?),
        None => String::new(),
    };
    let listed: Listed = asked(&format!("v1/playlists?limit={limit}{after}"))?;
    Ok(Page {
        items: listed.playlists.into_iter().map(Item::from).collect(),
        next: listed.next,
    })
}

pub(crate) fn find(id: &str) -> Result<Item, MusicFailure> {
    asked::<Playlist>(&format!("v1/playlists/{}", valid(id)?)).map(Item::from)
}

pub(crate) fn describe(ids: &[String]) -> Result<Vec<Details>, MusicFailure> {
    let ids: Vec<&str> = ids.iter().map(String::as_str).filter(|id| named(id)).collect();
    let described: Described = asked(&format!("v1/details?ids={}", ids.join(",")))?;
    Ok(described.details.into_iter().map(Details::from).collect())
}

pub(crate) fn artwork(id: &str, size: u32) -> Result<Option<Picture>, MusicFailure> {
    let mut incoming = accepted(service::get(&format!("v1/art/{}?size={size}", valid(id)?))?)?;
    let answer = incoming.answer();
    let Some(type_) = answer.content_type.as_deref().and_then(PictureType::from_content_type) else {
        return Ok(None);
    };
    let bytes = incoming.all(LARGEST_PICTURE)?;
    Ok(Some(Picture { type_, bytes }))
}

pub(crate) fn speakers() -> Result<Vec<Destination>, MusicFailure> {
    let listed: Speakers = asked("v1/speakers")?;
    Ok(listed
        .speakers
        .into_iter()
        .map(|speaker| Destination {
            id: speaker.id,
            name: speaker.name,
            in_use: speaker.playing,
        })
        .collect())
}
