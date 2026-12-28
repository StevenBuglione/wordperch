#![allow(dead_code, reason = "each test file uses part of it")]

use std::fmt;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::time::Duration;

use wordperch_content::audio::{AudioFormat, CoverIn, Tags};
use wordperch_core::language::Language;
use wordperch_music_api::contract::{PLAYLIST, SONGS, wav};
use wordperch_music_api::{Item, Source, View};
use wordperch_plugins::Options;
use wordperch_plugins::folders::Shared;
use wordperch_plugins::folders::reader::AudioReader;
use wordperch_plugins_api::folders::{Folder, Overview};

use super::common::Lab;

pub(crate) const MUSIC: &str = "wordperch-music-files";
pub(crate) const JPEG: &[u8] = b"\xff\xd8\xff\xe0 a drawn cover";
const STARTED: i64 = 1_766_000_000;
const LATER: i64 = 100;

#[derive(Default)]
pub(crate) struct TestReader {
    pub(crate) songs: AtomicUsize,
    pub(crate) missing: AtomicBool,
}

impl fmt::Debug for TestReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TestReader")
    }
}

fn info(bytes: &[u8], name: &[u8]) -> Option<String> {
    let at = bytes.windows(4).position(|window| window == name)?;
    let length = bytes.get(at + 4..at + 8)?.try_into().ok()?;
    let length = usize::try_from(u32::from_le_bytes(length)).ok()?;
    let text = String::from_utf8(bytes.get(at + 8..at + 8 + length)?.to_vec()).ok()?;
    Some(text.trim_end_matches('\0').to_owned())
}

fn tags(bytes: &[u8]) -> Option<Tags> {
    bytes.starts_with(b"RIFF").then(|| Tags {
        format: AudioFormat::Wav,
        seconds: Some(3),
        title: info(bytes, b"INAM"),
        artist: info(bytes, b"IART"),
        album: info(bytes, b"IPRD"),
        album_artist: None,
        disc: None,
        number: info(bytes, b"IPRT").and_then(|number| number.parse().ok()),
        year: info(bytes, b"ICRD").and_then(|year| year.parse().ok()),
        genre: info(bytes, b"IGNR"),
    })
}

impl AudioReader for TestReader {
    fn tags(&self, songs: Vec<PathBuf>) -> Option<Vec<Option<Tags>>> {
        if self.missing.load(Ordering::SeqCst) {
            return None;
        }
        self.songs.fetch_add(songs.len(), Ordering::SeqCst);
        Some(songs.iter().map(|path| tags(&fs::read(path).ok()?)).collect())
    }

    fn cover(&self, from: CoverIn, _: u32) -> Option<Vec<u8>> {
        match from {
            CoverIn::Song(_) => None,
            CoverIn::Picture(path) => fs::read(path).ok(),
        }
    }
}

pub(crate) struct Home {
    pub(crate) lab: Lab,
    pub(crate) reader: Arc<TestReader>,
    now: Arc<AtomicI64>,
}

pub(crate) fn home() -> Home {
    home_with(|_| {})
}

pub(crate) fn home_with(configure: impl FnOnce(&mut Options)) -> Home {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("music");
    fs::create_dir(&root).unwrap();
    let (reader, now) = (Arc::new(TestReader::default()), Arc::new(AtomicI64::new(STARTED)));
    let shared = Shared::reading_with(root, Arc::<TestReader>::clone(&reader));
    let clock = Arc::clone(&now);
    let clock = Arc::new(move || clock.load(Ordering::SeqCst));
    Home {
        lab: Lab::sharing(dir, Arc::new(shared), clock, configure),
        reader,
        now,
    }
}

pub(crate) fn music_files() -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/shelf/wordperch-music-files.wasm"
    );
    fs::read(path).unwrap()
}

impl Home {
    pub(crate) async fn with_music_files(self) -> Self {
        self.install(MUSIC, music_files()).await;
        self
    }

    pub(crate) async fn install(&self, id: &str, package: Vec<u8>) {
        self.lab.host.install(package.into()).await.unwrap();
        let asked = ["folders:read".to_owned(), "storage".to_owned()];
        self.lab.host.approve(id, &asked).await.unwrap();
    }

    pub(crate) fn root(&self) -> PathBuf {
        self.lab.dir.path().join("music")
    }

    pub(crate) fn put(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    pub(crate) fn shelf(&self) {
        for song in &SONGS {
            self.put(&format!("Quiet/harbour/{}.wav", song.id), wav(song));
        }
        let songs = SONGS.iter().rev().map(|song| format!("harbour/{}.wav", song.id));
        self.put(&format!("Quiet/{PLAYLIST}.m3u8"), songs.collect::<Vec<_>>().join("\n"));
        self.put("Quiet/cover.jpg", JPEG);
        self.put("Quiet/harbour/Folder.JPG", JPEG);
    }

    pub(crate) fn choose(&self, directory: &str) -> Result<(), String> {
        self.now.fetch_add(LATER, Ordering::SeqCst);
        let chosen = self.lab.host.choose_folder(MUSIC, directory);
        chosen.map_err(|error| error.to_string())
    }

    pub(crate) fn overview(&self) -> Overview {
        self.lab.host.folders(MUSIC, Language::English).unwrap().unwrap()
    }

    pub(crate) fn folder(&self) -> Folder {
        self.overview().folders.remove(0)
    }

    pub(crate) async fn finished(&self) {
        let now = self.now.load(Ordering::SeqCst);
        let done = async {
            while !self
                .overview()
                .folders
                .iter()
                .all(|folder| folder.looked_at == Some(now) && (folder.waiting == 0 || folder.problem.is_some()))
            {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let finished = tokio::time::timeout(Duration::from_secs(60), done).await;
        assert!(finished.is_ok(), "{:?} {:?}", self.overview(), self.lab.logged());
    }

    pub(crate) async fn looked(&self) {
        self.now.fetch_add(LATER, Ordering::SeqCst);
        self.lab.host.look_again(MUSIC).unwrap();
        self.finished().await;
    }

    pub(crate) async fn chose(&self, directory: &str) {
        self.choose(directory).unwrap();
        self.finished().await;
    }

    pub(crate) fn source(&self) -> Arc<dyn Source> {
        Arc::new(self.lab.host.plugin(MUSIC).unwrap().music("mara").unwrap())
    }

    pub(crate) async fn items(&self, view: View) -> Vec<Item> {
        self.source().browse(&view, None, 100).await.unwrap().items
    }

    pub(crate) async fn titles(&self, view: View) -> Vec<String> {
        self.items(view).await.into_iter().map(|item| item.title).collect()
    }

    pub(crate) async fn named(&self, title: &str) -> Item {
        let mut tracks = self.items(View::Tracks).await.into_iter();
        tracks.find(|item| item.title == title).unwrap()
    }

    pub(crate) fn read(&self) -> usize {
        self.reader.songs.load(Ordering::SeqCst)
    }
}
