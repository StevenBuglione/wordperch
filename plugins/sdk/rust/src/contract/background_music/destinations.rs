use super::{Checked, LONGEST_ID, READER, named, wrong};
use crate::Plugin;
use crate::music::{Command, Control, Destinations, Music, MusicFailure};
use crate::test_host::TestHost;

const GONE: &str = "contract-no-such-place";

pub fn the_manifest_declares_it<P: Plugin + Default>(host: fn() -> TestHost<P>) -> Checked {
    named(&host(), "music-destinations", r#""DESTINATIONS" in "capabilities""#)
}

pub fn a_listed_destination_can_be_chosen<P: Plugin + Music + Destinations + Default>(
    host: fn() -> TestHost<P>,
) -> Checked {
    let places = host().listener(READER).destinations().or_else(|failure| {
        wrong(
            &format!("destinations() failed on the answers you recorded: {failure:?}"),
            "Record what your service answers when asked where it can play.",
        )
    })?;
    if !places.iter().any(|place| place.id == host().destination()) {
        return wrong(
            "the destination the tests use isn't in the list",
            "Name one you recorded, with TestHost::with_destination.",
        );
    }
    for (index, place) in places.iter().enumerate() {
        if place.id.is_empty()
            || place.id.len() > LONGEST_ID
            || place.name.trim().is_empty()
            || places.iter().take(index).any(|other| other.id == place.id)
        {
            return wrong(
                &format!("the destination '{}' has no id or name of its own", place.name),
                "Give every destination a name and an id that stays the same.",
            );
        }
    }
    host()
        .listener(READER)
        .choose(&host().destination())
        .or_else(|failure| {
            wrong(
                &format!("choose() failed for a destination the plugin listed: {failure:?}"),
                "Get the destination ready, or do nothing. It starts no music.",
            )
        })
}

pub fn a_destination_that_is_gone_is_told<P: Plugin + Music + Control + Destinations + Default>(
    host: fn() -> TestHost<P>,
) -> Checked {
    let host = host();
    let listener = host.listener(READER);
    for (call, told) in [
        ("choose()", listener.choose(GONE)),
        ("control()", listener.control(Command::Resume, Some(GONE))),
        ("now()", listener.now(Some(GONE)).map(drop)),
    ] {
        if told != Err(MusicFailure::DestinationGone) {
            return wrong(
                &format!("for a destination that isn't there, {call} gives {told:?}"),
                "Return MusicFailure::DestinationGone, and never play somewhere else instead.",
            );
        }
    }
    Ok(())
}
