mod hub;
mod speaker;

use wordperch_plugin::music::{
    Artwork, Command, Control, Destination, Destinations, Details, Item, Metadata, Music, MusicFailure, NowPlaying,
    Page, Picture, View,
};
use wordperch_plugin::{Contributions, Plugin};

#[derive(Default)]
struct HelloRemote;

impl Plugin for HelloRemote {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }
}

impl Music for HelloRemote {
    fn browse(&self, view: View, cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure> {
        match view {
            View::Playlists => hub::playlists(cursor, limit),
            View::Albums | View::Tracks | View::Search(_) | View::Inside(_) => Err(MusicFailure::NotSupported),
        }
    }

    fn find(&self, id: &str) -> Result<Item, MusicFailure> {
        hub::find(id)
    }
}

impl Artwork for HelloRemote {
    fn artwork(&self, id: &str, size: u32) -> Result<Option<Picture>, MusicFailure> {
        hub::artwork(id, size)
    }
}

impl Metadata for HelloRemote {
    fn describe(&self, ids: &[String]) -> Result<Vec<Details>, MusicFailure> {
        hub::describe(ids)
    }
}

impl Control for HelloRemote {
    fn control(&self, command: Command, destination: Option<&str>) -> Result<(), MusicFailure> {
        speaker::control(&command, destination)
    }

    fn now(&self, destination: Option<&str>) -> Result<NowPlaying, MusicFailure> {
        speaker::now(destination)
    }
}

impl Destinations for HelloRemote {
    fn destinations(&self) -> Result<Vec<Destination>, MusicFailure> {
        hub::speakers()
    }

    fn choose(&self, id: &str) -> Result<(), MusicFailure> {
        speaker::choose(id)
    }
}

wordperch_plugin::export!(HelloRemote, music, artwork, metadata, control, destinations);

#[cfg(test)]
mod tests {
    use wordperch_plugin::music::{Command, MusicFailure, RepeatMode};
    use wordperch_plugin::test_host::{ServiceAnswer, ServiceSent, TestHost};

    use super::HelloRemote;

    const EVENING: &str = r#"{"id":"evening","title":"Evening"}"#;
    const STUDY: &str = "v1/speakers/study";

    fn json(path: &str, body: &str) -> ServiceAnswer {
        ServiceAnswer::get(path, 200, "application/json", &[body.as_bytes()])
    }

    fn missing(path: &str) -> ServiceAnswer {
        ServiceAnswer::get(path, 404, "application/json", &[b"{}"])
    }

    fn host() -> TestHost<HelloRemote> {
        let state = format!(
            r#"{{"playing":true,"playlist":{EVENING},"position":41,"volume":30,"repeat":"off","shuffle":false}}"#
        );
        let gone = "v1/speakers/contract-no-such-place";
        TestHost::new(include_str!("../plugin.json"))
            .with_destination("study")
            .with_service_answer(json(
                "v1/playlists?limit=50",
                &format!(r#"{{"playlists":[{EVENING}]}}"#),
            ))
            .with_service_answer(json("v1/playlists/evening", EVENING))
            .with_service_answer(json(
                "v1/details?ids=evening",
                r#"{"details":[{"id":"evening","artist":"The Tones","seconds":9}]}"#,
            ))
            .with_service_answer(ServiceAnswer::get(
                "v1/art/evening?size=300",
                200,
                "image/png",
                &[b"\x89PNG"],
            ))
            .with_service_answer(json(
                "v1/speakers",
                r#"{"speakers":[{"id":"study","name":"Study","playing":false}]}"#,
            ))
            .with_service_answer(json(STUDY, &state))
            .with_service_answer(ServiceAnswer::post(STUDY, 200, "application/json", &[b"{}"]))
            .with_service_answer(missing(gone))
            .with_service_answer(ServiceAnswer::post(gone, 404, "application/json", &[b"{}"]))
    }

    wordperch_plugin::background_music_contract!(host, artwork, metadata, control, destinations);

    #[test]
    fn each_button_is_one_message_to_the_chosen_speaker() {
        for (command, message) in [
            (Command::Play("evening".into()), r#"{"do":"play","playlist":"evening"}"#),
            (Command::Resume, r#"{"do":"resume"}"#),
            (Command::Pause, r#"{"do":"pause"}"#),
            (Command::Next, r#"{"do":"next"}"#),
            (Command::Previous, r#"{"do":"previous"}"#),
            (Command::Seek(90), r#"{"do":"seek","position":90}"#),
            (Command::Volume(35), r#"{"do":"volume","volume":35}"#),
            (Command::Repeat(RepeatMode::All), r#"{"do":"repeat","repeat":"all"}"#),
            (Command::Shuffle(true), r#"{"do":"shuffle","shuffle":true}"#),
        ] {
            let host = host();
            host.listener("mara").control(command, Some("study")).expect("done");
            let sent = host.service_sent();
            let Some(ServiceSent::Request { path, body, .. }) = sent.last() else {
                unreachable!("a request, not {sent:?}")
            };
            assert_eq!((path.as_str(), body.as_slice()), (STUDY, message.as_bytes()));
        }
    }

    #[test]
    fn a_crafted_id_never_reaches_the_hub() {
        for id in ["", "../speakers", "evening?x", "a/b"] {
            let host = host();
            let listener = host.listener("mara");
            assert_eq!(listener.find(id), Err(MusicFailure::NotFound));
            assert_eq!(listener.artwork(id, 300), Err(MusicFailure::NotFound));
            assert_eq!(listener.choose(id), Err(MusicFailure::DestinationGone));
            assert!(host.service_sent().is_empty(), "{id}");
        }
    }
}
