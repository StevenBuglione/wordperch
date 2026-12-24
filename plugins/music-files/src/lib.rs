mod containers;
mod held;
mod look;
mod play;
mod playlist;
mod reading;
mod shelf;
#[cfg(test)]
mod tests;
mod walking;

use wordperch_plugin::music::{
    Artwork, Details, Item, Metadata, Music, MusicFailure, Page, Picture, Stream, Track, View,
};
use wordperch_plugin::{Contributions, Plugin, Schedule};

const LOOK: &str = "look";
const EVERY_SECONDS: u32 = 60;

#[derive(Default)]
struct MusicFiles;

impl Plugin for MusicFiles {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions {
            schedules: vec![Schedule {
                name: LOOK.to_owned(),
                every_seconds: EVERY_SECONDS,
            }],
            ..Contributions::default()
        })
    }

    fn tick(&self, _schedule: &str) -> Result<(), String> {
        look::look()
    }
}

impl Music for MusicFiles {
    fn browse(&self, view: View, cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure> {
        shelf::browse(&view, cursor, limit)
    }

    fn find(&self, id: &str) -> Result<Item, MusicFailure> {
        shelf::find(id)
    }
}

impl Stream for MusicFiles {
    fn open(&self, track: &str, offset: u64) -> Result<Box<dyn Track>, MusicFailure> {
        Ok(Box::new(play::open(track, offset)?))
    }
}

impl Artwork for MusicFiles {
    fn artwork(&self, id: &str, size: u32) -> Result<Option<Picture>, MusicFailure> {
        play::artwork(id, size)
    }
}

impl Metadata for MusicFiles {
    fn describe(&self, ids: &[String]) -> Result<Vec<Details>, MusicFailure> {
        Ok(shelf::describe(ids))
    }
}

wordperch_plugin::export!(MusicFiles, music, stream, artwork, metadata);
