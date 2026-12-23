use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use sha2::{Digest as _, Sha256};
use tokio::io::{AsyncReadExt as _, AsyncSeekExt as _};
use tokio::sync::Semaphore;
use wordperch_content::audio::CoverIn;
use wordperch_music_api::{
    Audio, Capabilities, Details, Extra, Failure, Info, Item, LARGEST_SIZE, LONGEST_ID, LONGEST_SEARCH, List,
    MOST_ITEMS, Page, Pending, Picture, PictureType, Plays, SMALLEST_SIZE, Source, View,
};
use wordperch_store::{Connection, Error, Result, Store};

use crate::reader::Reader;
use crate::{files, index};

const PART: usize = 64 << 10;
const DRAWN_AT_ONCE: usize = 2;
const SONGS_ASKED: u32 = 3;

pub(crate) struct OwnMusic {
    store: Arc<Store>,
    root: PathBuf,
    reader: Arc<dyn Reader>,
    drawing: Semaphore,
}

impl fmt::Debug for OwnMusic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnMusic")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
struct Playing {
    file: tokio::fs::File,
    info: Info,
}

fn told(error: &Error) -> Failure {
    if matches!(error, Error::Failure("music_not_found")) {
        Failure::NotFound
    } else {
        Failure::Failed("the server could not read its own music".to_owned())
    }
}

fn valid(id: &str) -> std::result::Result<(), Failure> {
    let plain = !id.is_empty() && id.len() <= LONGEST_ID && !id.chars().any(char::is_control);
    plain.then_some(()).ok_or(Failure::NotFound)
}

impl OwnMusic {
    pub(crate) fn new(store: Arc<Store>, root: PathBuf, reader: Arc<dyn Reader>) -> Self {
        Self {
            store,
            root,
            reader,
            drawing: Semaphore::new(DRAWN_AT_ONCE),
        }
    }

    async fn away<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Store, &std::path::Path) -> std::result::Result<T, Failure> + Send + 'static,
    ) -> std::result::Result<T, Failure> {
        let (store, root) = (Arc::clone(&self.store), self.root.clone());
        tokio::task::spawn_blocking(move || work(&store, &root))
            .await
            .map_err(|_| Failure::Failed("the music reader stopped".to_owned()))?
    }

    async fn ask<T: Send + 'static>(
        &self,
        read: impl FnOnce(&Connection) -> Result<T> + Send + 'static,
    ) -> std::result::Result<T, Failure> {
        self.away(move |store, _| store.read(read).map_err(|error| told(&error)))
            .await
    }

    async fn begin(&self, track: &str, offset: u64) -> std::result::Result<Playing, Failure> {
        valid(track)?;
        let id = track.to_owned();
        let (file, info) = self
            .away(move |store, root| {
                let known = store.read(|db| index::file(db, &id)).map_err(|error| told(&error))?;
                let known = known.ok_or(Failure::NotFound)?;
                let folder = files::folder(root, &known.directory).ok_or(Failure::Unreachable)?;
                let file = files::open(&folder, &known.path).ok_or(Failure::NotFound)?;
                if !as_read(&file, &known) {
                    return Err(Failure::Busy(Some(60)));
                }
                let length = file.metadata().map_err(|_| Failure::NotFound)?.len();
                let version = wordperch_content::blocks::hex(&Sha256::digest(known.stamp));
                let info = Info {
                    format: known.format.ok_or(Failure::CannotPlay)?,
                    length,
                    version: version.get(..32).map(str::to_owned),
                };
                Ok((file, info))
            })
            .await?;
        let mut file = tokio::fs::File::from_std(file);
        let start = std::io::SeekFrom::Start(offset.min(info.length));
        file.seek(start).await.map_err(|_| Failure::NotFound)?;
        Ok(Playing { file, info })
    }
}

fn as_read(file: &std::fs::File, known: &index::File) -> bool {
    files::stamp(file).is_some_and(|stamp| stamp == known.stamp)
}

fn draw(
    store: &Store,
    root: &std::path::Path,
    reader: &dyn Reader,
    id: &str,
    size: u32,
) -> std::result::Result<Option<Picture>, Failure> {
    let read = |db: &Connection| -> Result<_> {
        let item = index::find(db, id)?.ok_or(Error::Failure("music_not_found"))?;
        index::files(db, &item, SONGS_ASKED)
    };
    let songs = store.read(read).map_err(|error| told(&error))?;
    let bytes = songs.iter().find_map(|song| {
        let folder = files::folder(root, &song.directory)?;
        let inside = files::open(&folder, &song.path)
            .filter(|file| as_read(file, song))
            .and_then(|file| reader.cover(CoverIn::Song(files::shared(&file)), size));
        inside.or_else(|| {
            let beside = files::picture_beside(&folder, &song.path)?;
            reader.cover(CoverIn::Picture(files::shared(&beside)), size)
        })
    });
    Ok(bytes.and_then(|bytes| {
        let kind = PictureType::of(&bytes)?;
        Some(Picture { kind, bytes })
    }))
}

impl Source for OwnMusic {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            plays: vec![Plays::Streams],
            lists: vec![List::Albums, List::Playlists, List::Tracks],
            searches: true,
            controls: Vec::new(),
            extras: vec![Extra::Artwork, Extra::Metadata],
        }
    }

    fn browse<'a>(&'a self, view: &'a View, cursor: Option<&'a str>, limit: u32) -> Pending<'a, Page> {
        Box::pin(async move {
            match view {
                View::Inside(id) => valid(id)?,
                View::Search(words) if words.trim().is_empty() || words.chars().count() > LONGEST_SEARCH => {
                    return Err(Failure::NotFound);
                }
                View::Search(_) | View::Albums | View::Playlists | View::Tracks => {}
            }
            let (view, cursor) = (view.clone(), cursor.map(str::to_owned));
            let limit = limit.clamp(1, MOST_ITEMS);
            let (items, next) = self
                .ask(move |db| index::browse(db, &view, cursor.as_deref(), limit))
                .await?;
            Ok(Page { items, next })
        })
    }

    fn find<'a>(&'a self, id: &'a str) -> Pending<'a, Item> {
        Box::pin(async move {
            valid(id)?;
            let id = id.to_owned();
            self.ask(move |db| index::find(db, &id)).await?.ok_or(Failure::NotFound)
        })
    }

    fn open<'a>(&'a self, track: &'a str, offset: u64) -> Pending<'a, Box<dyn Audio>> {
        Box::pin(async move {
            let playing: Box<dyn Audio> = Box::new(self.begin(track, offset).await?);
            Ok(playing)
        })
    }

    fn artwork<'a>(&'a self, id: &'a str, size: u32) -> Pending<'a, Option<Picture>> {
        Box::pin(async move {
            valid(id)?;
            let _turn = self.drawing.acquire().await.map_err(|_| Failure::Busy(None))?;
            let (id, size) = (id.to_owned(), size.clamp(SMALLEST_SIZE, LARGEST_SIZE));
            let reader = Arc::clone(&self.reader);
            self.away(move |store, root| draw(store, root, reader.as_ref(), &id, size))
                .await
        })
    }

    fn describe<'a>(&'a self, ids: &'a [String]) -> Pending<'a, Vec<Details>> {
        Box::pin(async move {
            let most = usize::try_from(MOST_ITEMS).unwrap_or(usize::MAX);
            let ids: Vec<String> = ids.iter().filter(|id| valid(id).is_ok()).take(most).cloned().collect();
            self.ask(move |db| index::describe(db, &ids)).await
        })
    }
}

impl Audio for Playing {
    fn info(&self) -> &Info {
        &self.info
    }

    fn next(&mut self) -> Pending<'_, Option<Vec<u8>>> {
        Box::pin(async move {
            let mut part = vec![0; PART];
            let read = self.file.read(&mut part).await.map_err(|_| Failure::Unreachable)?;
            part.truncate(read);
            Ok((read > 0).then_some(part))
        })
    }
}
