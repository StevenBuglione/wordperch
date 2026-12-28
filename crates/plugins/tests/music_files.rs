#![expect(clippy::unwrap_used, reason = "tests and their bench fail by panicking")]

mod common;
#[path = "common/songs.rs"]
mod songs;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use songs::{Home, JPEG, MUSIC, home};
use wordperch_core::language::Language;
use wordperch_music_api::contract::{ALBUM, Bench, PLAYLIST, Provider, SONGS, Trouble, wav};
use wordperch_music_api::{Failure, View, music_contract};

const WAITS: Option<Failure> = Some(Failure::Busy(Some(60)));
const REBUILDS: Option<Failure> = Some(Failure::Busy(Some(5)));

fn open_inside(dir: &Path) -> usize {
    let open = fs::read_dir("/proc/self/fd").unwrap();
    open.filter(|entry| {
        let target = entry.as_ref().ok().and_then(|entry| fs::read_link(entry.path()).ok());
        target.is_some_and(|target| target.starts_with(dir))
    })
    .count()
}

struct Files {
    home: Home,
    songs: PathBuf,
}

impl Provider for Files {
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

async fn shelf() -> Home {
    let home = home().with_music_files().await;
    home.shelf();
    home.chose("Quiet").await;
    home
}

async fn bench() -> (Bench, ()) {
    let home = shelf().await;
    let bench = Bench {
        source: home.source(),
        provider: Arc::new(Files {
            songs: fs::canonicalize(home.root()).unwrap(),
            home,
        }),
    };
    (bench, ())
}

music_contract!(bench);

async fn heard(home: &Home, id: &str) -> Vec<u8> {
    let mut audio = home.source().open(id, 0).await.unwrap();
    let mut bytes = Vec::new();
    while let Some(part) = audio.next().await.unwrap() {
        bytes.extend(part);
    }
    bytes
}

async fn refused(home: &Home, id: &str) -> Option<Failure> {
    home.source().open(id, 0).await.err()
}

#[tokio::test]
async fn songs_keep_their_id_while_files_move_change_and_come_back() {
    let home = shelf().await;
    let before = home.items(View::Tracks).await;
    assert_eq!(home.read(), 3);
    home.looked().await;
    assert_eq!(home.read(), 3, "nothing changed");

    let quiet = home.root().join("Quiet");
    fs::rename(quiet.join("harbour/fog.wav"), quiet.join("Fog again.wav")).unwrap();
    home.looked().await;
    assert_eq!(home.read(), 4);
    assert_eq!(home.items(View::Tracks).await, before);

    let mut retagged = wav(&SONGS[0]);
    let at = retagged.windows(4).position(|bytes| bytes == b"Tide").unwrap();
    retagged.splice(at..at + 4, *b"Wave");
    home.put("Quiet/harbour/tide.wav", retagged);
    home.looked().await;
    let tide = before.iter().find(|item| item.title == "Tide").unwrap();
    assert_eq!(home.source().find(&tide.id).await.unwrap().title, "Wave");

    let away = home.lab.dir.path().join("lamp.wav");
    fs::rename(quiet.join("harbour/lamp.wav"), &away).unwrap();
    home.looked().await;
    assert_eq!(home.titles(View::Tracks).await, ["Fog", "Wave"]);
    fs::rename(&away, quiet.join("harbour/lamp.wav")).unwrap();
    home.looked().await;
    let lamp = before.iter().find(|item| item.title == "Lamp").unwrap();
    assert_eq!(home.source().find(&lamp.id).await.unwrap(), *lamp);
}

#[tokio::test]
async fn damaged_files_odd_names_and_copies_are_all_accounted_for() {
    let home = home().with_music_files().await;
    home.shelf();
    let mut untagged = wav(&SONGS[0]);
    let at = untagged.windows(4).position(|bytes| bytes == b"INAM").unwrap();
    untagged.splice(at..at + 4, *b"XXXX");
    for name in [
        "Quiet/ leading space.wav",
        "Quiet/caf\u{e9} \u{1f41f}'\"%_;--.wav",
        "Quiet/\u{202e}gnp.wav",
        "Quiet/back\\slash.wav",
    ] {
        home.put(name, &untagged);
    }
    home.put("Quiet/copy/tide.wav", wav(&SONGS[0]));
    home.put("Quiet/empty.mp3", "");
    home.put("Quiet/broken.flac", "fLaC and then nothing");
    home.put("Quiet/notes.txt", "not music");
    home.put("Quiet/.hidden.wav", wav(&SONGS[0]));
    home.put("Quiet/new\nline.wav", wav(&SONGS[0]));
    let odd = [&b"latin-"[..], b"\xe9.wav"].concat();
    let odd: &std::ffi::OsStr = std::os::unix::ffi::OsStrExt::from_bytes(&odd);
    fs::write(home.root().join("Quiet").join(odd), wav(&SONGS[0])).unwrap();
    home.chose("Quiet").await;
    let folder = home.folder();
    assert_eq!((folder.ready, folder.unreadable), (8, 2));
    assert_eq!((folder.waiting, folder.problem), (0, None));
    let titles = home.titles(View::Tracks).await;
    assert_eq!(titles.iter().filter(|title| *title == "Tide").count(), 2);
    assert!(titles.contains(&"leading space".to_owned()), "{titles:?}");
    let found = home.titles(View::Search("CAF\u{c9} \u{1f41f}".to_owned())).await;
    assert_eq!(found.len(), 1);
    home.looked().await;
    assert_eq!(home.read(), 10, "a damaged file is not read again until it changes");
}

#[tokio::test]
async fn a_large_folder_is_read_once_and_in_full() {
    let home = home().with_music_files().await;
    let song = wav(&SONGS[0]);
    for number in 0..700 {
        home.put(&format!("Large/{}/{number:03}.wav", number / 50), &song);
    }
    home.chose("Large").await;
    let folder = home.folder();
    assert_eq!((folder.ready, folder.waiting, folder.unreadable), (700, 0, 0));
    assert_eq!(home.read(), 700);
    home.looked().await;
    assert_eq!(home.read(), 700);
    let mut songs = 0;
    for album in home.items(View::Albums).await {
        songs += home.items(View::Inside(album.id)).await.len();
    }
    assert_eq!(songs, 700);
}

#[tokio::test]
async fn a_playlist_follows_its_file_and_never_leaves_the_folder() {
    let home = home().with_music_files().await;
    home.shelf();
    home.put("private/secret.wav", wav(&SONGS[0]));
    home.put(
        "Quiet/lists/Night.m3u",
        "#PLAYLIST:Night walk\n../harbour/fog.wav\n../../private/secret.wav\n/etc/passwd\n../harbour/later.wav\n",
    );
    home.chose("Quiet").await;
    let playlists = home.items(View::Playlists).await;
    let night = playlists.iter().find(|item| item.title == "Night walk").unwrap();
    assert_eq!(playlists.len(), 2);
    let inside = View::Inside(night.id.clone());
    assert_eq!(home.titles(inside.clone()).await, ["Fog"]);
    home.put("Quiet/harbour/later.wav", wav(&SONGS[2]));
    home.looked().await;
    assert_eq!(home.titles(inside.clone()).await, ["Fog", "Lamp"]);
    home.put("Quiet/lists/Night.m3u", "../harbour/tide.wav\n");
    home.looked().await;
    assert_eq!(home.titles(inside).await, ["Tide"]);
    assert_eq!(home.source().find(&night.id).await.unwrap().title, "Night");
    fs::remove_file(home.root().join("Quiet/lists/Night.m3u")).unwrap();
    home.looked().await;
    assert_eq!(home.titles(View::Playlists).await, [PLAYLIST]);
}

#[tokio::test]
async fn a_folder_that_is_away_or_empty_keeps_what_was_found() {
    let home = shelf().await;
    let (quiet, away) = (home.root().join("Quiet"), home.lab.dir.path().join("unplugged"));
    fs::rename(&quiet, &away).unwrap();
    home.looked().await;
    assert_eq!(home.folder().problem.as_deref(), Some("folder_unavailable"));
    fs::create_dir(&quiet).unwrap();
    home.looked().await;
    assert_eq!(home.folder().problem.as_deref(), Some("folder_empty"));
    assert_eq!(home.items(View::Tracks).await.len(), 3);
    fs::remove_dir(&quiet).unwrap();
    fs::rename(&away, &quiet).unwrap();
    home.looked().await;
    assert_eq!(home.folder().problem, None);
    assert_eq!(home.read(), 3);
}

#[tokio::test]
async fn a_missing_reader_is_told_and_nothing_is_called_damaged() {
    let home = home().with_music_files().await;
    home.reader.missing.store(true, Ordering::SeqCst);
    home.shelf();
    home.chose("Quiet").await;
    let folder = home.folder();
    assert_eq!(folder.problem.as_deref(), Some("reader_unavailable"));
    assert_eq!((folder.ready, folder.unreadable), (0, 0));
    assert!(folder.waiting > 0);
    home.reader.missing.store(false, Ordering::SeqCst);
    home.looked().await;
    assert_eq!((home.folder().ready, home.folder().problem), (3, None));
}

#[tokio::test]
async fn a_file_swapped_since_it_was_read_is_never_sent() {
    let home = shelf().await;
    let tracks = home.items(View::Tracks).await;
    let tide = home.named("Tide").await;
    let path = home.root().join("Quiet/harbour/tide.wav");
    let secret = home.lab.dir.path().join("secret.wav");
    fs::write(&secret, "private").unwrap();

    fs::write(&path, "not a song").unwrap();
    assert_eq!(refused(&home, &tide.id).await, WAITS);
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&secret, &path).unwrap();
    assert_eq!(refused(&home, &tide.id).await, Some(Failure::NotFound));

    let moved = home.lab.dir.path().join("moved");
    fs::rename(home.root().join("Quiet/harbour"), &moved).unwrap();
    fs::remove_file(moved.join("tide.wav")).unwrap();
    fs::write(moved.join("tide.wav"), wav(&SONGS[0])).unwrap();
    std::os::unix::fs::symlink(&moved, home.root().join("Quiet/harbour")).unwrap();
    for track in &tracks {
        assert_eq!(refused(&home, &track.id).await, Some(Failure::NotFound));
        assert_eq!(home.source().artwork(&track.id, 300).await.unwrap(), None);
    }
}

async fn linked_shelf() -> Home {
    let home = home().with_music_files().await;
    let downloads = home.lab.dir.path().join("downloads");
    fs::create_dir(&downloads).unwrap();
    fs::create_dir_all(home.root().join("Quiet/harbour")).unwrap();
    for song in &SONGS {
        let name = format!("{}.wav", song.id);
        fs::write(downloads.join(&name), wav(song)).unwrap();
        fs::hard_link(downloads.join(&name), home.root().join("Quiet/harbour").join(&name)).unwrap();
    }
    home
}

#[tokio::test]
async fn a_hard_link_to_a_song_plays() {
    let home = linked_shelf().await;
    home.chose("Quiet").await;
    assert_eq!((home.folder().ready, home.folder().unreadable), (3, 0));
    let tracks = home.items(View::Tracks).await;
    let tide = home.named("Tide").await;
    assert_eq!(heard(&home, &tide.id).await, wav(&SONGS[0]));

    let quiet = home.root().join("Quiet");
    fs::rename(quiet.join("harbour"), quiet.join("moved")).unwrap();
    home.looked().await;
    assert_eq!(home.items(View::Tracks).await, tracks);
    assert_eq!(heard(&home, &tide.id).await, wav(&SONGS[0]));
}

#[tokio::test]
async fn a_hard_link_to_anything_else_is_never_listed() {
    let home = linked_shelf().await;
    let secret = home.lab.dir.path().join("secret");
    fs::write(&secret, "#PLAYLIST:my private words\nnot a song").unwrap();
    for name in ["letter.mp3", "letter.wav", "letter.m3u", "notes.txt"] {
        fs::hard_link(&secret, home.root().join("Quiet").join(name)).unwrap();
    }
    home.chose("Quiet").await;
    assert_eq!(home.folder().unreadable, 2);
    assert_eq!(home.titles(View::Tracks).await, ["Fog", "Lamp", "Tide"]);
    assert_eq!(home.items(View::Playlists).await, []);
    for words in ["letter", "private", "notes"] {
        assert_eq!(home.items(View::Search(words.to_owned())).await, []);
    }
    let hidden: Vec<String> = home
        .lab
        .store
        .read(|db| -> wordperch_store::Result<_> {
            let mut query =
                db.prepare("SELECT id FROM plugin_record WHERE list='files' AND position LIKE '%/letter%'")?;
            let ids = query.query_map([], |row| row.get(0))?;
            Ok(ids.collect::<Result<_, _>>()?)
        })
        .unwrap();
    assert_eq!(hidden.len(), 3);
    let source = home.source();
    for id in &hidden {
        assert_eq!(refused(&home, id).await, Some(Failure::NotFound));
        assert_eq!(source.find(id).await.err(), Some(Failure::NotFound));
        assert_eq!(source.describe(std::slice::from_ref(id)).await.unwrap(), []);
        assert_eq!(source.artwork(id, 300).await.err(), Some(Failure::NotFound));
    }
}

#[tokio::test]
async fn a_hard_link_swapped_in_after_the_look_is_never_sent() {
    let home = linked_shelf().await;
    home.chose("Quiet").await;
    let tide = home.named("Tide").await;
    let path = home.root().join("Quiet/harbour/tide.wav");
    let before = fs::metadata(&path).unwrap();
    let secret = home.lab.dir.path().join("secret");
    fs::write(&secret, vec![b'x'; usize::try_from(before.len()).unwrap()]).unwrap();
    let dated = fs::File::options().write(true).open(&secret).unwrap();
    dated.set_modified(before.modified().unwrap()).unwrap();
    drop(dated);
    fs::remove_file(&path).unwrap();
    fs::hard_link(&secret, &path).unwrap();

    assert_eq!(refused(&home, &tide.id).await, WAITS);
    home.looked().await;
    assert_eq!(home.folder().unreadable, 1);
    assert_eq!(refused(&home, &tide.id).await, Some(Failure::NotFound));
    assert_eq!(home.titles(View::Tracks).await, ["Fog", "Lamp"]);
}

#[tokio::test]
async fn a_song_rewritten_with_its_old_size_and_date_is_read_again_first() {
    let home = linked_shelf().await;
    home.chose("Quiet").await;
    let tide = home.named("Tide").await;
    let path = home.lab.dir.path().join("downloads/tide.wav");
    let before = fs::metadata(&path).unwrap();
    let file = fs::File::options().write(true).open(&path).unwrap();
    std::os::unix::fs::FileExt::write_all_at(&file, b"no song", 0).unwrap();
    file.set_modified(before.modified().unwrap()).unwrap();
    drop(file);
    assert_eq!(refused(&home, &tide.id).await, WAITS);
    home.looked().await;
    assert_eq!(home.folder().unreadable, 1);
    assert_eq!(refused(&home, &tide.id).await, Some(Failure::NotFound));
}

#[tokio::test]
async fn a_cover_beside_the_songs_is_shown() {
    let home = shelf().await;
    let album = home.items(View::Albums).await.remove(0);
    assert_eq!(album.title, ALBUM);
    let cover = home.source().artwork(&album.id, 300).await.unwrap().unwrap();
    assert_eq!(cover.bytes, JPEG);
}

async fn emptied(home: &Home, view: View) {
    let end = tokio::time::Instant::now() + Duration::from_secs(10);
    while !home.items(view.clone()).await.is_empty() {
        assert!(tokio::time::Instant::now() < end, "{view:?} still has songs");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn gone(home: &Home, id: &str) {
    let end = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let answer = refused(home, id).await;
        if answer == Some(Failure::NotFound) {
            return;
        }
        assert_eq!(answer, REBUILDS, "the albums are being put in order");
        assert!(tokio::time::Instant::now() < end, "{id} is still busy");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn a_folder_taken_away_takes_its_songs_along() {
    let home = shelf().await;
    let track = home.named("Tide").await;
    home.lab.host.remove_folder(MUSIC, &home.folder().id).unwrap();
    gone(&home, &track.id).await;
    for view in [View::Tracks, View::Albums, View::Playlists] {
        emptied(&home, view).await;
    }
    gone(&home, &track.id).await;
    assert!(home.root().join("Quiet/harbour/tide.wav").exists());
}

#[tokio::test]
async fn the_folders_are_named_in_the_owners_language() {
    let home = shelf().await;
    let told = |language| home.lab.host.folders(MUSIC, language).unwrap().unwrap().label;
    assert_eq!(told(Language::English), "Music folders");
    assert_eq!(told(Language::Spanish), "Carpetas de música");
}

#[tokio::test]
async fn turned_off_or_removed_there_is_no_music_from_files() {
    let home = shelf().await;
    let before = home.items(View::Tracks).await;
    home.lab.host.set_enabled(MUSIC, false).await.unwrap();
    assert!(home.lab.host.plugin(MUSIC).is_none());
    home.lab.host.set_enabled(MUSIC, true).await.unwrap();
    assert_eq!(home.items(View::Tracks).await, before);
    assert_eq!(home.folder().directory, "Quiet");

    home.lab.host.uninstall(MUSIC, false).await.unwrap();
    assert!(home.lab.host.plugin(MUSIC).is_none());
    assert!(home.lab.host.folders(MUSIC, Language::English).unwrap().is_none());
    let left: i64 = home
        .lab
        .store
        .read(|db| -> wordperch_store::Result<_> {
            Ok(db.query_row(
                "SELECT (SELECT count(*) FROM plugin_record) + (SELECT count(*) FROM plugin_folder)",
                [],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn another_version_keeps_the_folder_and_every_song_without_reading_them_again() {
    let home = shelf().await;
    let (before, folder) = (home.items(View::Tracks).await, home.folder().id);
    let playlists = home.items(View::Playlists).await;
    for version in ["1.9.0", "1.0.0"] {
        let manifest = include_str!("../../../plugins/contract-fixtures/wordperch-music-files.json");
        let mut manifest: serde_json::Value = serde_json::from_str(manifest).unwrap();
        manifest["version"] = version.into();
        let package = wordperch_plugins::package::with_manifest(&songs::music_files(), &manifest.to_string());
        home.install(MUSIC, package).await;
        assert_eq!(home.lab.host.plugin(MUSIC).unwrap().version(), version);
        home.looked().await;
        assert_eq!(home.folder().id, folder);
        assert_eq!(home.items(View::Tracks).await, before);
        assert_eq!(home.items(View::Playlists).await, playlists);
        assert_eq!(home.read(), 3, "{version} read a song again");
        let tide = home.named("Tide").await;
        assert_eq!(heard(&home, &tide.id).await, wav(&SONGS[0]));
    }
}
