mod scanning;
mod sharing;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use wordperch_content::audio::{AudioFormat, CoverIn, Tags};
use wordperch_music_api::contract::{PLAYLIST, SONGS, wav};
use wordperch_music_api::{Item, Overview, Page, Report, Source as _, View};
use wordperch_store::{Connection, DATABASE_FILE, Store, migrations};

use crate::reader::Reader;
use crate::source::OwnMusic;
use crate::{index, scan};

const JPEG: &[u8] = b"\xff\xd8\xff\xe0 a drawn cover";

#[derive(Default)]
struct TestReader {
    songs: AtomicUsize,
    missing: bool,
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

impl Reader for TestReader {
    fn tags(&self, songs: Vec<PathBuf>) -> Option<Vec<Option<Tags>>> {
        if self.missing {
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

struct Home {
    dir: tempfile::TempDir,
    store: Arc<Store>,
    reader: Arc<TestReader>,
}

fn home_with(reader: TestReader) -> Home {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    let db = Connection::open(&path).unwrap();
    db.pragma_update(None, "synchronous", false).unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    drop(db);
    fs::create_dir(dir.path().join("music")).unwrap();
    Home {
        store: Arc::new(Store::open(path).unwrap()),
        dir,
        reader: Arc::new(reader),
    }
}

fn home() -> Home {
    home_with(TestReader::default())
}

impl Home {
    fn root(&self) -> PathBuf {
        self.dir.path().join("music")
    }

    fn put(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn choose(&self, directory: &str) -> Result<String, String> {
        let chosen = self.store.write(|tx| index::choose(tx, &self.root(), directory, 1));
        chosen.map_err(|error: wordperch_store::Error| error.to_string())
    }

    fn scan(&self) -> Report {
        self.scan_for(Duration::from_secs(60))
    }

    fn scan_for(&self, budget: Duration) -> Report {
        scan::run(&self.store, self.reader.as_ref(), &self.root(), budget, 5).unwrap()
    }

    fn overview(&self) -> Overview {
        self.store.read(|db| index::overview(db, &self.root())).unwrap()
    }

    fn source(&self) -> OwnMusic {
        OwnMusic::new(
            Arc::clone(&self.store),
            self.root(),
            Arc::<TestReader>::clone(&self.reader),
        )
    }

    async fn page(&self, view: View) -> Page {
        self.source().browse(&view, None, 100).await.unwrap()
    }

    async fn items(&self, view: View) -> Vec<Item> {
        self.page(view).await.items
    }

    async fn titles(&self, view: View) -> Vec<String> {
        self.items(view).await.into_iter().map(|item| item.title).collect()
    }
}

fn shelf(home: &Home) {
    for song in &SONGS {
        home.put(&format!("Quiet/harbour/{}.wav", song.id), wav(song));
    }
    let songs = SONGS.iter().rev().map(|song| format!("harbour/{}.wav", song.id));
    home.put(&format!("Quiet/{PLAYLIST}.m3u8"), songs.collect::<Vec<_>>().join("\n"));
    home.put("Quiet/cover.jpg", JPEG);
    home.put("Quiet/harbour/Folder.JPG", JPEG);
}

fn open_inside(dir: &Path) -> usize {
    let open = fs::read_dir("/proc/self/fd").unwrap();
    open.filter(|entry| {
        let target = entry.as_ref().ok().and_then(|entry| fs::read_link(entry.path()).ok());
        target.is_some_and(|target| target.starts_with(dir))
    })
    .count()
}
