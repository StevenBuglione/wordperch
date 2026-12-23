mod server;

use wordperch_plugin::music::{Item, Music, MusicFailure, Page, Stream, Track, View};
use wordperch_plugin::{Contributions, Plugin};

#[derive(Default)]
struct __Name__;

impl Plugin for __Name__ {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }
}

impl Music for __Name__ {
    fn browse(&self, view: View, cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure> {
        server::browse(&view, cursor, limit)
    }

    fn find(&self, id: &str) -> Result<Item, MusicFailure> {
        server::find(id)
    }
}

impl Stream for __Name__ {
    fn open(&self, track: &str, offset: u64) -> Result<Box<dyn Track>, MusicFailure> {
        Ok(Box::new(server::open(track, offset)?))
    }
}

wordperch_plugin::export!(__Name__, music, stream);

#[cfg(test)]
mod tests {
    use wordperch_plugin::music::{AudioFormat, MusicFailure, View};
    use wordperch_plugin::test_host::{ServiceAnswer, TestHost};

    use super::__Name__;
    use super::server::encoded;

    const SONG: &[u8] = b"RIFF then the rest of the song";
    const ALBUM: &str = r#"{"path":"albums/harbour","title":"Harbour"}"#;
    const TRACK: &str = r#"{"path":"tracks/tide","title":"Tide"}"#;

    fn json(path: &str, body: &str) -> ServiceAnswer {
        ServiceAnswer::get(path, 200, "application/json", &[body.as_bytes()])
    }

    fn host() -> TestHost<__Name__> {
        let listed = |path: &str, items: &str| json(path, &format!(r#"{{"items":[{items}]}}"#));
        TestHost::new(include_str!("../plugin.json"))
            .with_service_answer(listed("v1/albums?limit=50", ALBUM))
            .with_service_answer(listed("v1/playlists?limit=50", ""))
            .with_service_answer(listed("v1/tracks?limit=50", TRACK))
            .with_service_answer(listed("v1/albums/harbour/tracks?limit=50", TRACK))
            .with_service_answer(listed("v1/search?limit=50&words=Tide", TRACK))
            .with_service_answer(listed("v1/search?limit=50&words=Harbour", ALBUM))
            .with_service_answer(json("v1/albums/harbour", ALBUM))
            .with_service_answer(json("v1/tracks/tide", TRACK))
            .with_service_answer(ServiceAnswer::get("v1/tracks/tide/audio", 200, "audio/wav", &[SONG]))
    }

    wordperch_plugin::background_music_contract!(host, stream);

    #[test]
    fn a_server_that_only_sends_whole_songs_still_plays_from_the_middle() {
        let whole = ServiceAnswer::get("v1/tracks/tide/audio", 200, "audio/wav", &[SONG]).only_from_the_start();
        let host = TestHost::<__Name__>::new(include_str!("../plugin.json"));
        let host = host.with_service_answer(whole);
        let (info, bytes) = host.listener("mara").open("tracks/tide", 10).expect("a song");
        assert_eq!((info.format, info.length), (AudioFormat::Wav, 30));
        assert_eq!(bytes, SONG.split_at(10).1);
    }

    #[test]
    fn a_crafted_id_never_reaches_the_server() {
        for id in [
            "",
            "tracks",
            "tracks/",
            "tracks/../albums/harbour",
            "tracks/a?b",
            "art/harbour",
            "/tracks/tide",
        ] {
            let host = host();
            let listener = host.listener("mara");
            assert_eq!(listener.find(id), Err(MusicFailure::NotFound), "{id}");
            assert_eq!(
                listener.browse(View::Inside(id.to_owned()), None, 50),
                Err(MusicFailure::NotFound)
            );
            assert!(host.service_sent().is_empty(), "{id}");
        }
    }

    #[test]
    fn words_are_sent_as_the_reader_typed_them() {
        assert_eq!(encoded("Für Mara & co"), "F%c3%bcr%20Mara%20%26%20co");
    }
}
