#![expect(clippy::expect_used, reason = "contract tests fail by panicking")]

mod access;
mod capabilities;
mod shelf;
mod streaming;

use std::sync::Arc;

use crate::{Command, Extra, Failure, Item, Kind, LONGEST_ID, List, Plays, Source, View};

pub use access::{one_reader_holds_a_place_at_a_time, only_the_readers_the_owner_chose_may_listen};
pub use capabilities::{
    a_cover_is_a_picture_of_what_was_asked, a_player_does_only_what_it_names, a_player_plays_and_pauses,
    choosing_a_place_starts_nothing, details_say_who_plays_and_how_long, music_never_moves_when_its_place_disappears,
    what_is_not_declared_is_refused_without_asking,
};
pub use shelf::{ALBUM, ARTIST, GENRE, PLAYLIST, SONGS, Song, YEAR, wav};
pub use streaming::{a_listener_who_leaves_ends_the_work, a_track_plays_from_any_byte, several_readers_listen_at_once};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    SignedOut,
    Busy,
    Down,
    MusicGone,
}

pub trait Provider: Send + Sync {
    fn suffers(&self, trouble: Trouble) -> bool;
    fn listeners(&self) -> usize;

    fn asked(&self) -> usize {
        0
    }

    fn loses(&self, _destination: &str) {}

    fn plays_at(&self, _destination: &str) -> bool {
        false
    }
}

#[derive(Clone)]
pub struct Bench {
    pub source: Arc<dyn Source>,
    pub provider: Arc<dyn Provider>,
}

impl std::fmt::Debug for Bench {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bench")
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

impl Bench {
    fn streams(&self) -> bool {
        self.source.capabilities().streams()
    }

    fn controls(&self) -> bool {
        self.source.capabilities().plays.contains(&Plays::Controls)
    }

    async fn all(&self, view: &View, limit: u32) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let page = self.source.browse(view, cursor.as_deref(), limit).await;
            let page = page.expect("a page");
            assert!(page.items.len() <= usize::try_from(limit).expect("a limit"), "{page:?}");
            for item in page.items {
                assert!(!items.iter().any(|other| other.id == item.id), "{} twice", item.id);
                items.push(item);
            }
            assert!(items.len() <= 1000, "the pages never end");
            match page.next {
                Some(next) => cursor = Some(next),
                None => return items,
            }
        }
    }

    async fn listed(&self) -> Vec<Item> {
        let mut items = Vec::new();
        for list in self.source.capabilities().lists {
            items.extend(self.all(&view(list), 100).await);
        }
        items
    }

    async fn one(&self) -> Item {
        self.listed().await.into_iter().next().expect("an item")
    }

    async fn place(&self) -> Option<String> {
        if !self.source.capabilities().has(Extra::Destinations) {
            return None;
        }
        let places = self.source.destinations().await.expect("places to play");
        Some(places.into_iter().next().expect("a place").id)
    }
}

const fn view(list: List) -> View {
    match list {
        List::Albums => View::Albums,
        List::Playlists => View::Playlists,
        List::Tracks => View::Tracks,
    }
}

const fn kind(list: List) -> Kind {
    match list {
        List::Albums => Kind::Album,
        List::Playlists => Kind::Playlist,
        List::Tracks => Kind::Track,
    }
}

pub async fn what_is_listed_can_be_found_again(bench: Bench) {
    let lists = bench.source.capabilities().lists;
    assert_ne!(lists, []);
    for list in lists {
        let items = bench.all(&view(list), 100).await;
        assert!(!items.is_empty(), "{list:?}");
        for item in items {
            assert_eq!(item.kind, kind(list), "{item:?}");
            assert!(!item.title.is_empty() && !item.id.is_empty() && item.id.len() <= LONGEST_ID);
            let found = bench.source.find(&item.id).await.expect("the item");
            assert_eq!(
                (&found.id, found.kind, &found.title),
                (&item.id, item.kind, &item.title)
            );
        }
    }
}

pub async fn small_pages_join_into_the_same_list(bench: Bench) {
    for list in bench.source.capabilities().lists {
        let whole = bench.all(&view(list), 100).await;
        assert_eq!(bench.all(&view(list), 1).await, whole, "{list:?}");
    }
}

pub async fn an_album_and_a_playlist_hold_their_tracks_in_order(bench: Bench) {
    let lists = bench.source.capabilities().lists;
    for (list, title) in [(List::Albums, ALBUM), (List::Playlists, PLAYLIST)] {
        if !bench.streams() || !lists.contains(&list) {
            continue;
        }
        let items = bench.all(&view(list), 100).await;
        let item = items.iter().find(|item| item.title == title).expect("the item");
        let inside = bench.all(&View::Inside(item.id.clone()), 1).await;
        assert!(inside.iter().all(|track| track.kind == Kind::Track));
        let titles: Vec<&str> = inside.iter().map(|track| track.title.as_str()).collect();
        let mut expected: Vec<&str> = SONGS.iter().map(|song| song.title).collect();
        if list == List::Playlists {
            expected.reverse();
        }
        assert_eq!(titles, expected, "{title}");
    }
}

pub async fn search_finds_words_in_any_case(bench: Bench) {
    if !bench.source.capabilities().searches {
        return;
    }
    let find = async |words: &str| -> Vec<String> {
        let items = bench.all(&View::Search(words.to_owned()), 100).await;
        items.into_iter().map(|item| item.title).collect()
    };
    let [first, ..] = SONGS;
    assert_eq!(find(&first.title.to_uppercase()).await, [first.title]);
    assert!(find(ALBUM).await.contains(&ALBUM.to_owned()));
    assert_eq!(find("nothing sounds like this").await, Vec::<String>::new());
    assert_eq!(find("%").await, Vec::<String>::new());
}

pub async fn an_unknown_or_crafted_id_is_not_found(bench: Bench) {
    let long = "a".repeat(LONGEST_ID + 1);
    let place = bench.place().await;
    for id in [
        "",
        "nothing",
        "../../etc/passwd",
        "tracks/../../key",
        "/etc/passwd",
        "t-",
        "%",
        &long,
    ] {
        assert_eq!(bench.source.find(id).await, Err(Failure::NotFound), "{id}");
        if bench.streams() {
            let inside = bench.source.browse(&View::Inside(id.to_owned()), None, 10).await;
            assert_eq!(inside, Err(Failure::NotFound), "{id}");
            assert_eq!(bench.source.open(id, 0).await.err(), Some(Failure::NotFound), "{id}");
        } else {
            let played = bench
                .source
                .control(&Command::Play(id.to_owned()), place.as_deref())
                .await;
            assert_eq!(played, Err(Failure::NotFound), "{id}");
        }
    }
}

pub async fn trouble_keeps_its_meaning(bench: Bench) {
    let place = bench.place().await;
    let items = if bench.streams() {
        bench.all(&View::Tracks, 100).await
    } else {
        bench.listed().await
    };
    let item = items.first().expect("an item");
    for (trouble, expected) in [
        (Trouble::SignedOut, Failure::NotSignedIn),
        (Trouble::Busy, Failure::Busy(Some(7))),
        (Trouble::Down, Failure::Unreachable),
        (Trouble::MusicGone, Failure::NotFound),
    ] {
        if !bench.provider.suffers(trouble) {
            continue;
        }
        if bench.streams() {
            let opened = bench.source.open(&item.id, 0).await;
            assert_eq!(opened.err(), Some(expected), "{trouble:?}");
        } else {
            let played = bench
                .source
                .control(&Command::Play(item.id.clone()), place.as_deref())
                .await;
            assert_eq!(played, Err(expected), "{trouble:?}");
        }
    }
}

#[macro_export]
macro_rules! music_contract {
    ($bench:path) => {
        $crate::music_contract!(@tests $bench;
            what_is_listed_can_be_found_again,
            small_pages_join_into_the_same_list,
            an_album_and_a_playlist_hold_their_tracks_in_order,
            search_finds_words_in_any_case,
            a_track_plays_from_any_byte,
            several_readers_listen_at_once,
            a_listener_who_leaves_ends_the_work,
            an_unknown_or_crafted_id_is_not_found,
            a_player_plays_and_pauses,
            a_player_does_only_what_it_names,
            a_cover_is_a_picture_of_what_was_asked,
            details_say_who_plays_and_how_long,
            choosing_a_place_starts_nothing,
            music_never_moves_when_its_place_disappears,
            what_is_not_declared_is_refused_without_asking,
            trouble_keeps_its_meaning,
        );
    };
    (@tests $bench:path; $($name:ident,)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
            async fn $name() {
                let (bench, _held) = $bench().await;
                $crate::contract::$name(bench).await;
            }
        )*
    };
}

#[macro_export]
macro_rules! music_access_contract {
    ($db:ty, $music:ty, $fresh:expr, $write:path) => {
        #[test]
        fn only_the_readers_the_owner_chose_may_listen() -> Result<(), String> {
            let mut db = $fresh;
            let tx = $write(&mut db);
            $crate::contract::only_the_readers_the_owner_chose_may_listen::<$db, $music>(&tx)
        }

        #[test]
        fn one_reader_holds_a_place_at_a_time() -> Result<(), String> {
            let mut db = $fresh;
            let tx = $write(&mut db);
            $crate::contract::one_reader_holds_a_place_at_a_time::<$db, $music>(&tx)
        }
    };
}
