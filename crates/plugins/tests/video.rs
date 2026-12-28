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
use wordperch_contract::types::{MarketplaceGet, MarketplaceState, PluginChangeHow, PluginStatus};
use wordperch_core::language::Language;
use wordperch_plugins::Options;
use wordperch_plugins::market::Market;
use wordperch_plugins::registry::Registries;
use wordperch_plugins::shelf::Shelf;
use wordperch_plugins_api::host::{Host as _, PluginVideo};
use wordperch_video_api::{ClipKind, Failure, Item, Kind, PictureKind, Source};

const SAMPLE: &str = "hello-video";
const FILES: &str = "wordperch-video-files";
const FILM: &[u8] = b"a drawn film";
const TRAILER: &[u8] = b"a drawn trailer";

fn package() -> Vec<u8> {
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/samples");
    fs::read(samples.join("hello-video/hello-video.wasm")).unwrap()
}

fn found(home: &Home) -> Option<PluginVideo> {
    of(home, SAMPLE)
}

fn of(home: &Home, id: &str) -> Option<PluginVideo> {
    home.lab.host.video().into_iter().find(|plugin| plugin.id == id)
}

fn plugins_page(home: &Home) -> Market {
    let shelf = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/shelf");
    let store = Arc::clone(&home.lab.store);
    let registries = Registries::new(Arc::clone(&store)).unwrap();
    Market::with_shelf(store, home.lab.host.clone(), registries, Shelf::new(Some(shelf), &[]))
}

async fn state(market: &Market) -> MarketplaceState {
    let offers = market.offers(Language::English).await.unwrap().offers.into_iter();
    let mut states = offers
        .filter(|offer| offer.item.id == FILES)
        .map(|offer| offer.item.state);
    states.next().unwrap()
}

async fn settled(home: &Home, ready: u64) {
    settled_of(home, SAMPLE, ready).await;
}

async fn settled_of(home: &Home, id: &str, ready: u64) {
    let done = async {
        loop {
            let folders = home.lab.host.folders(id, Language::English).unwrap().unwrap().folders;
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
        home.lab.host.folders(id, Language::English),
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
async fn what_a_film_is_about_and_its_pictures_come_from_the_plugin() {
    let home = home();
    home.put("Films/Tide (2020).mp4", FILM);
    home.put("Films/Tide (2020).txt", b"A keeper waits.");
    home.put("Films/Tide (2020).jpg", b"a drawn picture");
    home.put("Films/Vale (2018).mp4", FILM);
    home.install(SAMPLE, package()).await;
    home.lab.host.choose_folder(SAMPLE, "Films").unwrap();
    settled(&home, 4).await;
    let source = found(&home).unwrap().source;
    let films = items(&*source).await;
    let id = |title: &str| films.iter().find(|film| film.title == title).unwrap().id.clone();
    let asked = [id("Tide"), id("Vale"), "nobody".to_owned()];

    let told = source.details(&asked).await.unwrap();
    let told: Vec<_> = told
        .iter()
        .map(|one| (one.id.as_str(), one.summary.as_deref()))
        .collect();
    assert_eq!(told, [(asked[0].as_str(), Some("A keeper waits."))]);

    let drawn = source.artwork(&asked).await.unwrap();
    assert_eq!(drawn.len(), 1);
    assert_eq!((&drawn[0].id, drawn[0].pictures.len()), (&asked[0], 1));
    let picture = &drawn[0].pictures[0];
    assert_eq!(
        (picture.kind, picture.place.path.as_str()),
        (PictureKind::Backdrop, "Tide (2020).jpg")
    );
    let mut bytes = Vec::new();
    source
        .open(&picture.place)
        .unwrap()
        .file
        .read_to_end(&mut bytes)
        .unwrap();
    assert_eq!(bytes, b"a drawn picture");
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
async fn video_files_comes_from_the_plugins_page_and_leaves_the_same_way() {
    let home = home();
    wordperch_plugins::reviewed::set_developer(&home.lab.store, false).unwrap();
    home.put("Films/Tide (2020)/Tide (2020).mp4", FILM);
    home.put("Films/Tide (2020)/trailer.mp4", TRAILER);
    home.put("Films/Tide (2020)/poster.jpg", b"a drawn poster");
    home.put(
        "Films/Tide (2020)/movie.nfo",
        b"<movie><plot>A keeper waits.</plot></movie>",
    );
    home.put("Films/Tide (2020)/Subs/Tide (2020).en.forced.srt", b"words");
    home.put("Films/Vale (2018)/Vale (2018)-trailer.mp4", TRAILER);
    let market = plugins_page(&home);
    assert_eq!(state(&market).await, MarketplaceState::Get);
    let wanted = MarketplaceGet {
        receipt: None,
        version: "1.2.0".to_owned(),
        permissions: vec!["folders:read".to_owned(), "storage".to_owned()],
        registry: None,
        terms: None,
        allow: false,
    };
    let info = market.get(FILES, &wanted, PluginChangeHow::Owner).await.unwrap();
    assert_eq!((info.status, info.reviewed), (PluginStatus::Active, Some(true)));
    assert_eq!(state(&market).await, MarketplaceState::Installed);

    home.lab.host.choose_folder(FILES, "Films").unwrap();
    settled_of(&home, FILES, 3).await;
    let source = of(&home, FILES).unwrap().source;
    let found = items(&*source).await;
    let named = |title: &str| {
        let film = found.iter().find(|item| item.kind == Kind::Film && item.title == title);
        film.unwrap().id.clone()
    };
    for title in ["Tide", "Vale"] {
        let film = named(title);
        let mut clips = found.iter().filter(|item| item.parent.as_ref() == Some(&film));
        assert_eq!(clips.next().unwrap().clip, Some(ClipKind::Trailer), "{title}");
    }

    let tide = [named("Tide")];
    let told = source.details(&tide).await.unwrap();
    assert_eq!(told[0].summary.as_deref(), Some("A keeper waits."));
    let drawn = source.artwork(&tide).await.unwrap();
    assert_eq!(drawn[0].pictures[0].kind, PictureKind::Poster);
    assert_eq!(drawn[0].pictures[0].place.path, "Tide (2020)/poster.jpg");
    let said = source.subtitles(&tide).await.unwrap();
    let words = &said[0].files[0];
    assert_eq!(words.place.path, "Tide (2020)/Subs/Tide (2020).en.forced.srt");
    assert_eq!((words.language.as_deref(), words.forced), (Some("en"), true));

    home.lab.host.set_enabled(FILES, false).await.unwrap();
    assert!(of(&home, FILES).is_none(), "turned off");
    home.lab.host.set_enabled(FILES, true).await.unwrap();
    assert!(of(&home, FILES).is_some(), "turned on again");
    home.lab.host.uninstall(FILES, false).await.unwrap();
    assert!(of(&home, FILES).is_none(), "removed");
    assert_eq!(state(&market).await, MarketplaceState::Get);
    assert_eq!(
        fs::read(home.root().join("Films/Tide (2020)/trailer.mp4")).unwrap(),
        TRAILER
    );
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
