pub mod artwork;
pub mod control;
pub mod destinations;
pub mod metadata;
pub mod stream;

use super::{Checked, Finding};
use crate::Plugin;
use crate::manifest::{BACKGROUND_MUSIC, MusicList, MusicSpec};
use crate::music::{Item, Kind, LONGEST_ID, Music, MusicFailure, View};
use crate::test_host::{Listener, ServiceFault, TestHost};

const READER: &str = "contract-reader";
const LIMIT: u32 = 50;
const LONGEST_TITLE: usize = 300;
const WAIT: u32 = 7;

fn wrong<T>(problem: &str, fix: &str) -> Result<T, Finding> {
    Err(Finding::new(BACKGROUND_MUSIC, problem, fix))
}

fn declared<P: Plugin + Default>(host: &TestHost<P>) -> Result<MusicSpec, Finding> {
    let manifest = host.manifest();
    if manifest.provides.iter().any(|one| one.contract == BACKGROUND_MUSIC)
        && let Some(music) = manifest.music
    {
        return Ok(music);
    }
    wrong(
        "plugin.json doesn't say the plugin plays music, so WordPerch never offers it",
        r#"Add "provides": [{ "contract": "background-music", "version": 1 }] and a "music" section to plugin.json."#,
    )
}

fn named<P: Plugin + Default>(host: &TestHost<P>, interface: &str, entry: &str) -> Checked {
    if declared(host)?.interfaces().contains(&interface) {
        return Ok(());
    }
    wrong(
        &format!("the plugin has {interface}, and plugin.json doesn't say so, so WordPerch never uses it"),
        &format!("Add {entry} to the music section of plugin.json."),
    )
}

fn listing(list: MusicList) -> Option<(View, Kind, &'static str)> {
    match list {
        MusicList::Albums => Some((View::Albums, Kind::Album, "albums")),
        MusicList::Playlists => Some((View::Playlists, Kind::Playlist, "playlists")),
        MusicList::Tracks => Some((View::Tracks, Kind::Track, "tracks")),
        MusicList::Unknown => None,
    }
}

fn shown(items: &[Item]) -> Checked {
    for (index, one) in items.iter().enumerate() {
        if one.id.is_empty() || one.id.len() > LONGEST_ID {
            return wrong(
                &format!("the item named '{}' has an id WordPerch drops", one.title),
                &format!("Give every item an id of 1 to {LONGEST_ID} characters that never changes."),
            );
        }
        if one.title.trim().is_empty() || one.title.chars().count() > LONGEST_TITLE {
            return wrong(
                &format!("the item '{}' has no title a reader could choose it by", one.id),
                &format!("Give every item a title of 1 to {LONGEST_TITLE} characters. A file's name will do."),
            );
        }
        if items.iter().take(index).any(|other| other.id == one.id) {
            return wrong(
                &format!("two items share the id '{}'", one.id),
                "Return each item once in a list, with an id of its own.",
            );
        }
    }
    Ok(())
}

fn everything<P: Plugin + Music + Default>(host: fn() -> TestHost<P>) -> Result<Vec<Item>, Finding> {
    let mut found = Vec::new();
    for (view, kind, name) in declared(&host())?.lists.into_iter().filter_map(listing) {
        let page = host().listener(READER).browse(view, None, LIMIT).or_else(|failure| {
            wrong(
                &format!("browsing {name} failed on the answers you recorded: {failure:?}"),
                &format!("Record what your service answers when it lists {name}, {LIMIT} at a time."),
            )
        })?;
        if let Some(other) = page.items.iter().find(|item| item.kind != kind) {
            return wrong(
                &format!("the list of {name} has '{}', which is another kind", other.title),
                "Return only what the view asks for.",
            );
        }
        if page.items.len() > usize::try_from(LIMIT).unwrap_or(usize::MAX) {
            return wrong(
                &format!("a page of {name} is longer than the {LIMIT} asked for"),
                "Return at most `limit` items and a cursor for the rest.",
            );
        }
        shown(&page.items)?;
        found.extend(page.items);
    }
    if found.is_empty() {
        return wrong(
            "nothing the plugin lists has any items, so nothing else can be checked",
            "Record at least one album, playlist or track.",
        );
    }
    Ok(found)
}

fn first<P: Plugin + Music + Default>(host: fn() -> TestHost<P>) -> Result<Item, Finding> {
    everything(host)?.into_iter().next().map_or_else(
        || wrong("nothing is listed", "Record at least one album, playlist or track."),
        Ok,
    )
}

fn inside<P: Plugin + Music + Default>(listener: &Listener<'_, P>, item: &Item) -> Result<Vec<Item>, Finding> {
    let page = listener
        .browse(View::Inside(item.id.clone()), None, LIMIT)
        .or_else(|failure| {
            wrong(
                &format!("listing the tracks of '{}' failed: {failure:?}", item.title),
                "Answer View::Inside with the tracks of the album or playlist, and record that answer.",
            )
        })?;
    if page.items.iter().any(|one| one.kind != Kind::Track) {
        return wrong(
            &format!("'{}' has something inside that isn't a track", item.title),
            "Return only tracks for View::Inside.",
        );
    }
    Ok(page.items)
}

const fn status(status: u16) -> ServiceFault {
    ServiceFault::Status {
        status,
        retry_after: Some(WAIT),
        body: String::new(),
    }
}

pub fn the_manifest_declares_it<P: Plugin + Music + Default>(host: fn() -> TestHost<P>) -> Checked {
    declared(&host()).map(drop)
}

pub fn what_is_listed_can_be_chosen<P: Plugin + Music + Default>(host: fn() -> TestHost<P>) -> Checked {
    for item in everything(host)? {
        let found = host().listener(READER).find(&item.id).or_else(|failure| {
            wrong(
                &format!(
                    "find() failed for '{}', which the plugin listed: {failure:?}",
                    item.title
                ),
                "Return the item with this id, and record your service's answer for it.",
            )
        })?;
        if (&found.id, found.kind) != (&item.id, item.kind) {
            return wrong(
                &format!("find('{}') returned another item", item.id),
                "Return the item with the id and kind it was listed with.",
            );
        }
    }
    Ok(())
}

pub fn a_refusal_keeps_its_meaning<P: Plugin + Music + Default>(host: fn() -> TestHost<P>) -> Checked {
    if host().manifest().service.is_none() {
        return Ok(());
    }
    let item = first(host)?;
    for (fault, expected, means) in [
        (status(401), MusicFailure::NotSignedIn, "it refused the key"),
        (status(404), MusicFailure::NotFound, "the item is gone"),
        (
            status(429),
            MusicFailure::Busy(Some(WAIT)),
            "it is busy, and says when to try again",
        ),
        (status(503), MusicFailure::Unreachable, "it is down"),
        (ServiceFault::Unreachable, MusicFailure::Unreachable, "nothing answers"),
    ] {
        let told = host().with_service_fault(fault).listener(READER).find(&item.id);
        if told != Err(expected.clone()) {
            let told = told.map_or_else(|failure| format!("MusicFailure::{failure:?}"), |_| "an item".to_owned());
            return wrong(
                &format!("when the service fails because {means}, find() gives {told}"),
                &format!(
                    "Return MusicFailure::{expected:?}. MusicFailure::from_status and From<ServiceError> do this."
                ),
            );
        }
    }
    Ok(())
}

#[macro_export]
macro_rules! background_music_contract {
    ($host:ident $(, $part:ident)*) => {
        $crate::__contract_tests! { background_music_contract, "background-music", $host, $crate::contract::background_music;
            the_manifest_declares_it,
            what_is_listed_can_be_chosen,
            a_refusal_keeps_its_meaning,
        }
        $($crate::__background_music_part!($host, $part);)*
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __background_music_part {
    ($host:ident, stream) => {
        $crate::__contract_tests! { background_music_stream_contract, "background-music", $host, $crate::contract::background_music::stream;
            the_manifest_declares_it,
            a_track_plays_from_any_point,
            a_track_cut_short_is_a_failure,
            only_audio_is_played,
        }
    };
    ($host:ident, artwork) => {
        $crate::__contract_tests! { background_music_artwork_contract, "background-music", $host, $crate::contract::background_music::artwork;
            the_manifest_declares_it,
            a_cover_is_a_small_picture,
            a_web_page_is_not_a_cover,
        }
    };
    ($host:ident, metadata) => {
        $crate::__contract_tests! { background_music_metadata_contract, "background-music", $host, $crate::contract::background_music::metadata;
            the_manifest_declares_it,
            details_belong_to_what_was_asked,
        }
    };
    ($host:ident, control) => {
        $crate::__contract_tests! { background_music_control_contract, "background-music", $host, $crate::contract::background_music::control;
            the_manifest_declares_it,
            every_declared_control_works,
            what_is_playing_is_told,
        }
    };
    ($host:ident, destinations) => {
        $crate::__contract_tests! { background_music_destinations_contract, "background-music", $host, $crate::contract::background_music::destinations;
            the_manifest_declares_it,
            a_listed_destination_can_be_chosen,
            a_destination_that_is_gone_is_told,
        }
    };
}
