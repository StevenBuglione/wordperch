use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use wordperch_music_api::contract::{Bench, Provider, Trouble};
use wordperch_music_api::{Failure, Source as _, View, music_contract};

use super::{Home, SONGS, home, open_inside, shelf, wav};

struct OwnFiles {
    home: Home,
    songs: PathBuf,
}

impl Provider for OwnFiles {
    fn suffers(&self, trouble: Trouble) -> bool {
        let root = self.home.root();
        match trouble {
            Trouble::SignedOut | Trouble::Busy => false,
            Trouble::Down => fs::rename(&root, root.with_extension("away")).is_ok(),
            Trouble::MusicGone => {
                let back = fs::rename(root.with_extension("away"), &root).is_ok();
                back && fs::remove_dir_all(root.join("Quiet/harbour")).is_ok()
            }
        }
    }

    fn listeners(&self) -> usize {
        open_inside(&self.songs)
    }
}

async fn bench() -> (Bench, ()) {
    let home = home();
    shelf(&home);
    home.choose("Quiet").unwrap();
    let home = tokio::task::spawn_blocking(move || (home.scan(), home)).await;
    let (report, home) = home.unwrap();
    assert_eq!((report.found, report.read, report.remaining), (3, 3, 0));
    let bench = Bench {
        source: Arc::new(home.source()),
        provider: Arc::new(OwnFiles {
            songs: fs::canonicalize(home.root()).unwrap(),
            home,
        }),
    };
    (bench, ())
}

music_contract!(bench);

#[tokio::test]
async fn a_file_swapped_since_the_scan_is_never_sent() {
    let home = home();
    shelf(&home);
    home.choose("Quiet").unwrap();
    home.scan();
    let source = home.source();
    let tracks = home.items(View::Tracks).await;
    let tide = tracks.iter().find(|item| item.title == "Tide").unwrap();
    let path = home.root().join("Quiet/harbour/tide.wav");
    let secret = home.dir.path().join("secret.wav");
    fs::write(&secret, "private").unwrap();

    fs::write(&path, "not a song").unwrap();
    assert_eq!(source.open(&tide.id, 0).await.err(), Some(Failure::Busy(Some(60))));
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&secret, &path).unwrap();
    assert_eq!(source.open(&tide.id, 0).await.err(), Some(Failure::NotFound));

    fs::rename(home.root().join("Quiet/harbour"), home.dir.path().join("moved")).unwrap();
    fs::remove_file(home.dir.path().join("moved/tide.wav")).unwrap();
    fs::write(home.dir.path().join("moved/tide.wav"), wav(&SONGS[0])).unwrap();
    std::os::unix::fs::symlink(home.dir.path().join("moved"), home.root().join("Quiet/harbour")).unwrap();
    for track in &tracks {
        assert_eq!(source.open(&track.id, 0).await.err(), Some(Failure::NotFound));
        assert_eq!(source.artwork(&track.id, 300).await.unwrap(), None);
    }
}

fn linked_shelf() -> Home {
    let home = home();
    let downloads = home.dir.path().join("downloads");
    fs::create_dir(&downloads).unwrap();
    fs::create_dir_all(home.root().join("Quiet/harbour")).unwrap();
    for song in &SONGS {
        let name = format!("{}.wav", song.id);
        fs::write(downloads.join(&name), wav(song)).unwrap();
        fs::hard_link(downloads.join(&name), home.root().join("Quiet/harbour").join(&name)).unwrap();
    }
    home.choose("Quiet").unwrap();
    home
}

async fn heard(home: &Home, id: &str) -> Vec<u8> {
    let mut audio = home.source().open(id, 0).await.unwrap();
    let mut bytes = Vec::new();
    while let Some(part) = audio.next().await.unwrap() {
        bytes.extend(part);
    }
    bytes
}

#[tokio::test]
async fn a_hard_link_to_a_song_plays() {
    let home = linked_shelf();
    let report = home.scan();
    assert_eq!((report.found, report.read, report.unplayable), (3, 3, 0));
    assert_eq!(home.overview().folders[0].skipped, 0);
    let tracks = home.items(View::Tracks).await;
    let tide = tracks.iter().find(|item| item.title == "Tide").unwrap();
    assert_eq!(heard(&home, &tide.id).await, wav(&SONGS[0]));

    let quiet = home.root().join("Quiet");
    fs::rename(quiet.join("harbour"), quiet.join("moved")).unwrap();
    home.scan();
    assert_eq!(home.items(View::Tracks).await, tracks);
    assert_eq!(heard(&home, &tide.id).await, wav(&SONGS[0]));
}

#[tokio::test]
async fn a_hard_link_to_anything_else_is_never_listed_or_read() {
    let home = linked_shelf();
    let secret = home.dir.path().join("secret");
    fs::write(&secret, "#PLAYLIST:my private words\nnot a song").unwrap();
    for name in ["letter.mp3", "letter.wav", "letter.m3u", "notes.txt"] {
        fs::hard_link(&secret, home.root().join("Quiet").join(name)).unwrap();
    }
    assert_eq!(home.scan().unplayable, 2);
    assert_eq!(home.titles(View::Tracks).await, ["Fog", "Lamp", "Tide"]);
    assert_eq!(home.items(View::Playlists).await, []);
    for words in ["letter", "private", "notes"] {
        assert_eq!(home.items(View::Search(words.to_owned())).await, []);
    }
    let hidden: Vec<String> = home
        .store
        .read(|db| -> wordperch_store::Result<_> {
            let mut query =
                db.prepare("SELECT id FROM music_track WHERE path LIKE 'letter%' UNION SELECT id FROM music_playlist")?;
            let ids = query.query_map([], |row| row.get(0))?;
            Ok(ids.collect::<Result<_, _>>()?)
        })
        .unwrap();
    assert_eq!(hidden.len(), 3);
    let source = home.source();
    for id in &hidden {
        assert_eq!(source.open(id, 0).await.err(), Some(Failure::NotFound));
        assert_eq!(source.find(id).await.err(), Some(Failure::NotFound));
        assert_eq!(source.describe(std::slice::from_ref(id)).await.unwrap(), []);
        assert_eq!(source.artwork(id, 300).await.err(), Some(Failure::NotFound));
    }
}

#[tokio::test]
async fn a_hard_link_swapped_in_after_the_scan_is_never_read() {
    let home = linked_shelf();
    home.scan();
    let tracks = home.items(View::Tracks).await;
    let tide = tracks.iter().find(|item| item.title == "Tide").unwrap();
    let path = home.root().join("Quiet/harbour/tide.wav");
    let before = fs::metadata(&path).unwrap();
    let secret = home.dir.path().join("secret");
    fs::write(&secret, vec![b'x'; usize::try_from(before.len()).unwrap()]).unwrap();
    let dated = fs::File::options().write(true).open(&secret).unwrap();
    dated.set_modified(before.modified().unwrap()).unwrap();
    drop(dated);
    fs::remove_file(&path).unwrap();
    fs::hard_link(&secret, &path).unwrap();

    let source = home.source();
    let waits = Some(Failure::Busy(Some(60)));
    assert_eq!(source.open(&tide.id, 0).await.err(), waits);
    home.scan_for(Duration::ZERO);
    assert_eq!(
        source.open(&tide.id, 0).await.err(),
        waits,
        "listed again but not read yet"
    );
    assert_eq!(home.scan().unplayable, 1);
    assert_eq!(source.open(&tide.id, 0).await.err(), Some(Failure::NotFound));
    assert_eq!(home.titles(View::Tracks).await, ["Fog", "Lamp"]);
}

#[tokio::test]
async fn a_song_rewritten_with_its_old_size_and_date_is_read_again_first() {
    let home = linked_shelf();
    home.scan();
    let tracks = home.items(View::Tracks).await;
    let tide = tracks.iter().find(|item| item.title == "Tide").unwrap();
    let path = home.dir.path().join("downloads/tide.wav");
    let before = fs::metadata(&path).unwrap();
    let file = fs::File::options().write(true).open(&path).unwrap();
    std::os::unix::fs::FileExt::write_all_at(&file, b"no song", 0).unwrap();
    file.set_modified(before.modified().unwrap()).unwrap();
    assert_eq!(
        home.source().open(&tide.id, 0).await.err(),
        Some(Failure::Busy(Some(60)))
    );
    assert_eq!(home.scan().unplayable, 1);
    assert_eq!(home.source().open(&tide.id, 0).await.err(), Some(Failure::NotFound));
}

#[tokio::test]
async fn a_folder_taken_away_takes_its_songs_along() {
    let home = home();
    shelf(&home);
    let id = home.choose("Quiet").unwrap();
    home.scan();
    let track = home.items(View::Tracks).await.remove(0);
    assert!(home.store.write(|tx| crate::index::remove(tx, &id)).unwrap());
    assert_eq!(home.source().open(&track.id, 0).await.err(), Some(Failure::NotFound));
    for view in [View::Tracks, View::Albums, View::Playlists] {
        assert_eq!(home.items(view).await, []);
    }
    assert!(home.root().join("Quiet/harbour/tide.wav").exists());
}
