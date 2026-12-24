use wordperch_plugin::audio_files::{FileFormat, Tags};
use wordperch_plugin::folders::{FolderFailure, Problem, Progress};
use wordperch_plugin::music::{AudioFormat, Item, Kind, MusicFailure, PictureType, View};
use wordperch_plugin::test_host::{TestFolder, TestHost};

use super::{LOOK, MusicFiles};

const FOLDER: &str = "f-1";
const JPEG: &[u8] = b"\xff\xd8\xff a cover";

fn tags(title: &str, album: Option<&str>, number: u32) -> Tags {
    Tags {
        format: FileFormat::Flac,
        seconds: Some(200),
        title: Some(title.to_owned()),
        artist: Some("Vale".to_owned()),
        album: album.map(str::to_owned),
        album_artist: None,
        disc: None,
        number: Some(number),
        year: Some(1999),
        genre: Some("Ambient".to_owned()),
    }
}

fn folder() -> TestFolder {
    TestFolder::new(FOLDER, "Quiet")
        .with_song(
            "harbour/2.flac",
            "1:2:3/9",
            b"the second song",
            tags("Fog", Some("Harbour"), 2),
        )
        .with_song(
            "harbour/1.flac",
            "1:1:3/9",
            b"the first song",
            tags("Tide", Some("Harbour"), 1),
        )
        .with_cover("harbour/1.flac", JPEG)
        .with_song("loose.mp3", "1:3:3/9", b"a loose song", tags("  ", None, 0))
        .with_file("broken.mp3", "1:4:3/9", b"not a song")
        .with_file("notes.txt", "1:5:3/9", b"not music")
        .with_file(
            "evening.m3u",
            "1:6:3/9",
            b"loose.mp3\nharbour/1.flac\nmissing.mp3\nbroken.mp3\n",
        )
}

fn with(folder: TestFolder) -> TestHost<MusicFiles> {
    let host = TestHost::new(include_str!("../plugin.json")).with_folder(folder);
    host.tick(LOOK).expect("a look at the folder");
    host
}

fn host() -> TestHost<MusicFiles> {
    with(folder())
}

wordperch_plugin::background_music_contract!(host, stream, artwork, metadata);

fn listed(host: &TestHost<MusicFiles>, view: View) -> Vec<Item> {
    host.listener("mara").browse(view, None, 50).expect("a list").items
}

fn titles(host: &TestHost<MusicFiles>, view: View) -> Vec<String> {
    listed(host, view).into_iter().map(|item| item.title).collect()
}

fn named(host: &TestHost<MusicFiles>, view: View, title: &str) -> Item {
    let mut items = listed(host, view).into_iter();
    items.find(|item| item.title == title).expect("the item")
}

fn later(host: &TestHost<MusicFiles>, folder: TestFolder, seconds: i64) {
    host.set_clock(1_700_000_000 + seconds);
    host.set_folder(folder);
    host.tick(LOOK).expect("another look");
}

fn all_done(ready: u32, unreadable: u32) -> Progress {
    Progress {
        ready,
        waiting: 0,
        unreadable,
        problem: None,
    }
}

#[test]
fn a_folder_becomes_albums_playlists_and_tracks() {
    let host = host();
    assert_eq!(titles(&host, View::Albums), ["Harbour"]);
    assert_eq!(titles(&host, View::Playlists), ["evening"]);
    assert_eq!(titles(&host, View::Tracks), ["Fog", "loose", "Tide"]);
    let album = named(&host, View::Albums, "Harbour");
    assert_eq!(titles(&host, View::Inside(album.id)), ["Tide", "Fog"]);
    let playlist = named(&host, View::Playlists, "evening");
    assert_eq!(titles(&host, View::Inside(playlist.id)), ["loose", "Tide"]);
    assert_eq!(host.progress(FOLDER), Some(all_done(3, 1)));
}

#[test]
fn every_word_has_to_match() {
    let host = host();
    assert_eq!(
        titles(&host, View::Search("VALE harbour".into())),
        ["Harbour", "Fog", "Tide"]
    );
    assert_eq!(titles(&host, View::Search("vale fog".into())), ["Fog"]);
    assert_eq!(titles(&host, View::Search("nothing".into())), [""; 0]);
}

#[test]
fn a_list_is_read_a_page_at_a_time() {
    let host = host();
    let listener = host.listener("mara");
    for view in [View::Tracks, View::Search("vale".into())] {
        let (mut seen, mut cursor) = (Vec::new(), None);
        loop {
            let page = listener.browse(view.clone(), cursor.as_deref(), 1).expect("a page");
            assert_eq!(page.items.len(), 1);
            seen.extend(page.items);
            cursor = page.next;
            if cursor.is_none() {
                break;
            }
        }
        assert_eq!(seen, listed(&host, view));
    }
    for cursor in ["t-unknown", "x"] {
        let past = listener.browse(View::Tracks, Some(cursor), 1);
        assert_eq!(past, Err(MusicFailure::NotFound));
    }
}

#[test]
fn details_and_covers_of_an_album_come_from_its_songs() {
    let host = host();
    let album = named(&host, View::Albums, "Harbour");
    let listener = host.listener("mara");
    let details = listener.describe(std::slice::from_ref(&album.id)).expect("details");
    let details = details.first().expect("the album");
    assert_eq!((details.artist.as_deref(), details.seconds), (Some("Vale"), Some(400)));
    let cover = listener.artwork(&album.id, 300).expect("an answer").expect("a cover");
    assert_eq!((cover.type_, cover.bytes.as_slice()), (PictureType::Jpeg, JPEG));
}

#[test]
fn only_a_file_read_as_audio_is_sent() {
    let host = host();
    let tide = named(&host, View::Tracks, "Tide");
    let (info, bytes) = host.listener("mara").open(&tide.id, 4).expect("a song");
    assert_eq!(
        (info.format, info.length, bytes.as_slice()),
        (AudioFormat::Flac, 14, &b"first song"[..])
    );
    let broken = host.records("files");
    let broken = broken
        .iter()
        .find(|entry| entry.order.ends_with("broken.mp3"))
        .expect("known");
    assert_eq!(
        host.listener("mara").open(&broken.id, 0).err(),
        Some(MusicFailure::NotFound)
    );
    let album = named(&host, View::Albums, "Harbour");
    assert_eq!(
        host.listener("mara").open(&album.id, 0).err(),
        Some(MusicFailure::CannotPlay)
    );
}

#[test]
fn a_changed_file_waits_to_be_read_again() {
    let host = host();
    let tide = named(&host, View::Tracks, "Tide");
    let newer = folder().with_song(
        "harbour/1.flac",
        "1:1:4/10",
        b"another",
        tags("High tide", Some("Harbour"), 1),
    );
    host.set_folder(newer.clone());
    assert_eq!(
        host.listener("mara").open(&tide.id, 0).err(),
        Some(MusicFailure::Busy(Some(60)))
    );
    later(&host, newer, 60);
    let again = host.listener("mara").find(&tide.id).expect("the same track");
    assert_eq!((again.id, again.title.as_str()), (tide.id.clone(), "High tide"));
    assert_eq!(
        host.listener("mara").open(&tide.id, 0).expect("the new file").1,
        b"another"
    );
    assert_eq!(host.progress(FOLDER), Some(all_done(3, 1)));
}

#[test]
fn a_moved_file_keeps_its_id_and_a_lost_one_returns_with_its_own() {
    let host = host();
    let loose = named(&host, View::Tracks, "loose");
    let moved = folder().without_file("loose.mp3").with_song(
        "new/place.mp3",
        "1:3:3/12",
        b"a loose song",
        tags("Loose", None, 0),
    );
    later(&host, moved, 60);
    assert_eq!(named(&host, View::Tracks, "Loose").id, loose.id);
    later(&host, folder().without_file("loose.mp3"), 120);
    assert_eq!(host.listener("mara").find(&loose.id), Err(MusicFailure::NotFound));
    assert_eq!(titles(&host, View::Tracks), ["Fog", "Tide"]);
    later(&host, folder(), 180);
    assert_eq!(named(&host, View::Tracks, "loose").id, loose.id);
    assert_eq!(host.progress(FOLDER), Some(all_done(3, 1)));
}

#[test]
fn an_album_goes_when_its_last_song_does() {
    let host = host();
    let empty = folder().without_file("harbour/1.flac").without_file("harbour/2.flac");
    later(&host, empty, 60);
    assert_eq!(titles(&host, View::Albums), [""; 0]);
    let playlist = named(&host, View::Playlists, "evening");
    assert_eq!(titles(&host, View::Inside(playlist.id)), ["loose"]);
}

#[test]
fn a_folder_that_cannot_be_read_loses_nothing() {
    for (now, problem) in [
        (folder().failing(FolderFailure::Unavailable), Problem::Unavailable),
        (folder().failing(FolderFailure::TooLarge), Problem::TooLarge),
        (TestFolder::new(FOLDER, "Quiet"), Problem::Empty),
    ] {
        let host = host();
        later(&host, now, 60);
        assert_eq!(host.progress(FOLDER).and_then(|told| told.problem), Some(problem));
        assert_eq!(titles(&host, View::Tracks).len(), 3);
        later(&host, folder(), 120);
        assert_eq!(host.progress(FOLDER), Some(all_done(3, 1)));
    }
}

#[test]
fn a_folder_no_longer_chosen_takes_its_music_with_it() {
    let host = host();
    let tide = named(&host, View::Tracks, "Tide");
    host.remove_folder(FOLDER);
    assert_eq!(
        host.listener("mara").open(&tide.id, 0).err(),
        Some(MusicFailure::NotFound)
    );
    host.tick(LOOK).expect("a look");
    for view in [View::Albums, View::Playlists, View::Tracks] {
        assert_eq!(titles(&host, view), [""; 0]);
    }
    for list in [
        "files",
        "waiting",
        "gone",
        "items",
        "inside",
        "playlists",
        "paths",
        "touched",
    ] {
        assert!(host.records(list).is_empty(), "{list}");
    }
    assert!(host.storage().is_empty());
}

#[test]
fn nothing_is_walked_again_until_it_is_time_or_asked() {
    let host = host();
    let more = folder().with_song("more.mp3", "1:9:3/9", b"more", tags("More", None, 0));
    later(&host, more.clone(), 10);
    assert_eq!(titles(&host, View::Tracks).len(), 3);
    later(&host, more.asked_at(5), 20);
    assert_eq!(titles(&host, View::Tracks).len(), 4);
}

#[test]
fn an_item_is_busy_and_not_gone_while_files_wait() {
    let host = TestHost::<MusicFiles>::new(include_str!("../plugin.json")).with_folder(folder());
    host.run(None, || {
        super::walking::walk(FOLDER).expect("a walk");
    });
    assert_eq!(
        host.listener("mara").find("a-chosen-before"),
        Err(MusicFailure::Busy(Some(5)))
    );
    assert_eq!(host.listener("mara").find("nonsense"), Err(MusicFailure::NotFound));
    host.tick(LOOK).expect("a look");
    assert_eq!(
        host.listener("mara").find("a-chosen-before"),
        Err(MusicFailure::NotFound)
    );
}

#[test]
fn a_library_larger_than_a_page_is_listed_once() {
    let mut many = TestFolder::new(FOLDER, "");
    for number in 0..1_300_u32 {
        let tags = tags(&format!("Song {number:04}"), Some("All"), number);
        many = many.with_song(&format!("{number:04}.flac"), &format!("1:{number}:3/9"), b"song", tags);
    }
    let host = with(many.clone());
    assert_eq!(host.progress(FOLDER), Some(all_done(1_300, 0)));
    assert_eq!(host.records("inside").len(), 1_300);
    later(&host, many.without_file("0700.flac"), 60);
    assert_eq!(host.progress(FOLDER), Some(all_done(1_299, 0)));
    assert_eq!(
        listed(&host, View::Albums).first().map(|item| item.kind),
        Some(Kind::Album)
    );
}
