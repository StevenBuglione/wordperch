#![expect(clippy::unwrap_used, reason = "tests and their bench fail by panicking")]

mod common;
#[path = "common/songs.rs"]
mod songs;

use std::fs;
use std::io::Read as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use songs::{Home, home, home_with};
use wordperch_plugins::Options;
use wordperch_plugins_api::host::{Host as _, PluginVideo};
use wordperch_video_api::{ClipKind, Failure, Item, Kind, Source};

const SAMPLE: &str = "hello-video";
const FILM: &[u8] = b"a drawn film";
const TRAILER: &[u8] = b"a drawn trailer";

fn package() -> Vec<u8> {
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/samples");
    fs::read(samples.join("hello-video/hello-video.wasm")).unwrap()
}

fn found(home: &Home) -> Option<PluginVideo> {
    home.lab.host.video().into_iter().find(|plugin| plugin.id == SAMPLE)
}

async fn settled(home: &Home, ready: u64) {
    let done = async {
        loop {
            let folders = home.lab.host.folders(SAMPLE).unwrap().unwrap().folders;
            if folders.iter().all(|folder| u64::from(folder.ready) == ready) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let waited = tokio::time::timeout(Duration::from_secs(60), done).await;
    assert!(
        waited.is_ok(),
        "{:?} {:?}",
        home.lab.host.folders(SAMPLE),
        home.lab.logged()
    );
}

async fn films() -> (Home, Arc<dyn Source>) {
    let home = home();
    home.put("Films/Tide (2020).mp4", FILM);
    home.put("Films/Tide (2020)-trailer.mp4", TRAILER);
    home.install(SAMPLE, package()).await;
    home.lab.host.choose_folder(SAMPLE, "Films").unwrap();
    settled(&home, 2).await;
    let source = found(&home).unwrap().source;
    (home, source)
}

async fn items(source: &dyn Source) -> Vec<Item> {
    let rows = source.catalogue(None).await.unwrap().rows;
    let ids: Vec<String> = rows.into_iter().map(|row| row.id).collect();
    source.items(&ids).await.unwrap()
}

async fn trailer(source: &dyn Source) -> Item {
    let mut items = items(source).await.into_iter();
    items.find(|item| item.clip == Some(ClipKind::Trailer)).unwrap()
}

#[tokio::test]
async fn a_film_and_its_trailer_are_found_and_the_server_opens_the_file_itself() {
    let (_home, source) = films().await;
    let found = items(&*source).await;
    let film = found.iter().find(|item| item.kind == Kind::Film).unwrap();
    assert_eq!((film.title.as_str(), film.year), ("Tide", Some(2020)));
    let trailer = trailer(&*source).await;
    assert_eq!(trailer.parent.as_deref(), Some(film.id.as_str()));
    let place = source.file(&trailer.id, "file").await.unwrap();
    assert_eq!(place.path, "Tide (2020)-trailer.mp4");
    let mut opened = source.open(&place).unwrap();
    let mut bytes = Vec::new();
    opened.file.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, TRAILER);
    assert_eq!(usize::try_from(opened.size).unwrap(), TRAILER.len());
}

#[tokio::test]
async fn only_the_file_that_was_named_is_opened() {
    let (home, source) = films().await;
    let trailer = trailer(&*source).await;
    let place = source.file(&trailer.id, "file").await.unwrap();
    home.put("Secret/kept.mp4", b"not chosen");
    for path in ["../Secret/kept.mp4", "/etc/hostname", "Tide (2020).txt", ""] {
        let mut asked = place.clone();
        path.clone_into(&mut asked.path);
        assert!(source.open(&asked).is_err(), "{path}");
    }
    let mut elsewhere = place.clone();
    "another-folder".clone_into(&mut elsewhere.folder);
    assert!(source.open(&elsewhere).is_err());
    home.put(
        "Films/Tide (2020)-trailer.mp4",
        b"another trailer, just as long as it likes",
    );
    assert_eq!(source.open(&place).map(|_| ()), Err(Failure::NotFound));
}

#[tokio::test]
async fn a_plugin_that_is_turned_off_or_removed_has_no_films() {
    let (home, _) = films().await;
    home.lab.host.set_enabled(SAMPLE, false).await.unwrap();
    assert!(found(&home).is_none());
    home.lab.host.set_enabled(SAMPLE, true).await.unwrap();
    assert!(found(&home).is_some());
    home.lab.host.uninstall(SAMPLE, false).await.unwrap();
    assert!(found(&home).is_none());
}

#[tokio::test]
async fn a_plugin_that_isnt_ours_is_refused_with_developer_plugins_on() {
    let home = home_with(|options| *options = Options::default());
    let refused = home.lab.host.install(package().into()).await.unwrap_err();
    assert!(
        refused.to_string().contains("isn't ready for other plugins yet"),
        "{refused}"
    );
    assert!(found(&home).is_none());
}
