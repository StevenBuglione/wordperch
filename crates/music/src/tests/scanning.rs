use std::fs;
use std::sync::atomic::Ordering;
use std::time::Duration;

use wordperch_music_api::contract::{ALBUM, PLAYLIST, SONGS, wav};
use wordperch_music_api::{Kind, Source as _, View};

use super::{Home, TestReader, home, home_with, shelf};

fn read(home: &Home) -> usize {
    home.reader.songs.load(Ordering::SeqCst)
}

#[test]
fn a_folder_is_chosen_from_the_music_root_and_nowhere_else() {
    let home = home();
    fs::create_dir_all(home.root().join("Quiet/inner")).unwrap();
    fs::create_dir(home.root().join("Loud")).unwrap();
    std::os::unix::fs::symlink("/etc", home.root().join("etc")).unwrap();
    for directory in [
        "..",
        "/etc",
        "etc",
        "Quiet/..",
        "Quiet/inner",
        "missing",
        ".",
        ".hidden",
    ] {
        assert_eq!(
            home.choose(directory).unwrap_err(),
            "music_folder_unavailable",
            "{directory}"
        );
    }
    assert_eq!(home.overview().available, ["Loud", "Quiet"]);
    let quiet = home.choose("Quiet").unwrap();
    assert_eq!(home.choose("Quiet").unwrap(), quiet);
    assert_eq!(home.choose("").unwrap_err(), "music_folder_overlaps");
    assert_eq!(home.overview().available, ["Loud"]);
    assert!(home.store.write(|tx| crate::index::remove(tx, &quiet)).unwrap());
    home.choose("").unwrap();
    assert_eq!(home.choose("Loud").unwrap_err(), "music_folder_overlaps");
    assert_eq!(home.overview().available, Vec::<String>::new());
}

#[tokio::test]
async fn songs_keep_their_id_while_files_move_change_and_come_back() {
    let home = home();
    shelf(&home);
    home.choose("Quiet").unwrap();
    home.scan();
    let before = home.items(View::Tracks).await;
    assert_eq!(home.scan().read, 0, "nothing changed");

    let quiet = home.root().join("Quiet");
    fs::rename(quiet.join("harbour/fog.wav"), quiet.join("Fog again.wav")).unwrap();
    assert_eq!(home.scan().read, 1);
    assert_eq!(home.items(View::Tracks).await, before);

    let mut retagged = wav(&SONGS[0]);
    let at = retagged.windows(4).position(|bytes| bytes == b"Tide").unwrap();
    retagged.splice(at..at + 4, *b"Wave");
    home.put("Quiet/harbour/tide.wav", retagged);
    home.scan();
    let tide = before.iter().find(|item| item.title == "Tide").unwrap();
    assert_eq!(home.source().find(&tide.id).await.unwrap().title, "Wave");

    let away = home.dir.path().join("lamp.wav");
    fs::rename(quiet.join("harbour/lamp.wav"), &away).unwrap();
    home.scan();
    assert_eq!(home.titles(View::Tracks).await, ["Fog", "Wave"]);
    fs::rename(&away, quiet.join("harbour/lamp.wav")).unwrap();
    home.scan();
    let lamp = before.iter().find(|item| item.title == "Lamp").unwrap();
    assert_eq!(home.source().find(&lamp.id).await.unwrap(), *lamp);
}

#[tokio::test]
async fn damaged_files_odd_names_and_copies_are_all_accounted_for() {
    let home = home();
    shelf(&home);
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
    let bytes = std::ffi::OsStr::new("latin-");
    let odd = [std::os::unix::ffi::OsStrExt::as_bytes(bytes), b"\xe9.wav"].concat();
    let odd: &std::ffi::OsStr = std::os::unix::ffi::OsStrExt::from_bytes(&odd);
    fs::write(home.root().join("Quiet").join(odd), wav(&SONGS[0])).unwrap();
    home.choose("Quiet").unwrap();
    home.scan();
    let overview = home.overview();
    let folder = overview.folders.first().unwrap();
    assert_eq!((folder.tracks, folder.unplayable, folder.skipped), (8, 2, 2));
    assert_eq!((folder.waiting, folder.failure.as_deref()), (0, None));
    let titles = home.titles(View::Tracks).await;
    assert_eq!(titles.iter().filter(|title| *title == "Tide").count(), 2);
    assert!(titles.contains(&"leading space".to_owned()), "{titles:?}");
    let found = home.titles(View::Search("CAF\u{c9} \u{1f41f}".to_owned())).await;
    assert_eq!(found.len(), 1);
    home.scan();
    assert_eq!(read(&home), 10, "a damaged file is not read again until it changes");
}

#[tokio::test]
async fn a_playlist_follows_its_file_and_never_leaves_the_folder() {
    let home = home();
    shelf(&home);
    home.put("private/secret.wav", wav(&SONGS[0]));
    home.put(
        "Quiet/lists/Night.m3u",
        "#PLAYLIST:Night walk\n../harbour/fog.wav\n../../private/secret.wav\n/etc/passwd\n../harbour/later.wav\n",
    );
    home.choose("Quiet").unwrap();
    home.scan();
    let playlists = home.items(View::Playlists).await;
    let night = playlists.iter().find(|item| item.title == "Night walk").unwrap();
    assert_eq!(playlists.len(), 2);
    let inside = View::Inside(night.id.clone());
    assert_eq!(home.titles(inside.clone()).await, ["Fog"]);
    home.put("Quiet/harbour/later.wav", wav(&SONGS[2]));
    home.scan();
    assert_eq!(home.titles(inside.clone()).await, ["Fog", "Lamp"]);
    home.put("Quiet/lists/Night.m3u", "../harbour/tide.wav\n");
    home.scan();
    assert_eq!(home.titles(inside).await, ["Tide"]);
    assert_eq!(home.source().find(&night.id).await.unwrap().title, "Night");
    fs::remove_file(home.root().join("Quiet/lists/Night.m3u")).unwrap();
    home.scan();
    assert_eq!(home.titles(View::Playlists).await, [PLAYLIST]);
}

#[tokio::test]
async fn a_folder_that_is_away_or_empty_keeps_what_was_found() {
    let home = home();
    shelf(&home);
    home.choose("Quiet").unwrap();
    home.scan();
    let (quiet, away) = (home.root().join("Quiet"), home.dir.path().join("unplugged"));
    fs::rename(&quiet, &away).unwrap();
    home.scan();
    assert_eq!(
        home.overview().folders[0].failure.as_deref(),
        Some("folder_unavailable")
    );
    fs::create_dir(&quiet).unwrap();
    home.scan();
    assert_eq!(home.overview().folders[0].failure.as_deref(), Some("folder_empty"));
    assert_eq!(home.items(View::Tracks).await.len(), 3);
    fs::remove_dir(&quiet).unwrap();
    fs::rename(&away, &quiet).unwrap();
    home.scan();
    assert_eq!(home.overview().folders[0].failure, None);
    assert_eq!(read(&home), 3);
}

#[test]
fn a_missing_reader_is_told_and_nothing_is_called_damaged() {
    let home = home_with(TestReader {
        missing: true,
        ..TestReader::default()
    });
    shelf(&home);
    home.choose("Quiet").unwrap();
    home.scan();
    let folder = home.overview().folders.remove(0);
    assert_eq!(folder.failure.as_deref(), Some("music_reader_unavailable"));
    assert_eq!((folder.unplayable, folder.waiting), (0, 3));
}

#[tokio::test]
async fn twenty_thousand_songs_are_scanned_in_parts_searched_and_paged() {
    let home = home();
    let song = wav(&SONGS[0]);
    let (head, tail) = song.split_at(300);
    assert!(tail.len() > head.len());
    let title = head.windows(4).position(|bytes| bytes == b"Tide").unwrap();
    let mut small = head.to_vec();
    for n in 0..20_000_u32 {
        small.splice(title..title + 4, format!("{n:04x}").into_bytes());
        home.put(&format!("Quiet/{:03}/{n}.wav", n % 200), &small);
    }
    home.choose("Quiet").unwrap();
    let first = home.scan_for(Duration::ZERO);
    assert_eq!((first.found, first.remaining), (20_000, 20_000));
    while home.scan_for(Duration::from_secs(5)).remaining > 0 {}
    assert_eq!(read(&home), 20_000);
    assert_eq!(home.overview().folders[0].tracks, 20_000);
    assert_eq!(home.titles(View::Search("4e1f".to_owned())).await, ["4e1f"]);
    let (source, mut cursor, mut seen) = (home.source(), None::<String>, 0);
    loop {
        let page = source.browse(&View::Tracks, cursor.as_deref(), 100).await.unwrap();
        assert!(page.items.iter().all(|item| item.kind == Kind::Track));
        seen += page.items.len();
        cursor = page.next;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(seen, 20_000);
    assert_eq!(
        home.items(View::Albums).await.len(),
        100,
        "{ALBUM} in 200 folders, a page at a time"
    );
}
