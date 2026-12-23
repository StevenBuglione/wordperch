use super::TestHost;
use crate::music::{
    Artwork, AudioInfo, Command, Control, Destination, Destinations, Details, Item, Metadata, Music, MusicFailure,
    NowPlaying, Page, Picture, Stream, View,
};
use crate::{Caller, Plugin};

pub struct Listener<'a, P> {
    host: &'a TestHost<P>,
    caller: Caller,
}

impl<P> std::fmt::Debug for Listener<'_, P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listener")
            .field("caller", &self.caller)
            .finish_non_exhaustive()
    }
}

impl<P: Plugin + Music + Default> TestHost<P> {
    pub fn listener(&self, reader: &str) -> Listener<'_, P> {
        Listener {
            host: self,
            caller: Caller::reader(reader),
        }
    }
}

impl<P: Plugin + Default> Listener<'_, P> {
    fn on<R>(&self, call: impl FnOnce(&P) -> R) -> R {
        self.host.restart();
        self.host.on(Some(&self.caller), |plugin, _| call(plugin))
    }
}

impl<P: Plugin + Music + Default> Listener<'_, P> {
    pub fn browse(&self, view: View, cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure> {
        self.on(|plugin| plugin.browse(view, cursor, limit))
    }

    pub fn find(&self, id: &str) -> Result<Item, MusicFailure> {
        self.on(|plugin| plugin.find(id))
    }
}

impl<P: Plugin + Stream + Default> Listener<'_, P> {
    pub fn open(&self, track: &str, offset: u64) -> Result<(AudioInfo, Vec<u8>), MusicFailure> {
        self.on(|plugin| {
            let mut opened = plugin.open(track, offset)?;
            let mut bytes = Vec::new();
            while let Some(part) = opened.next()? {
                bytes.extend(part);
            }
            Ok((opened.info(), bytes))
        })
    }
}

impl<P: Plugin + Artwork + Default> Listener<'_, P> {
    pub fn artwork(&self, id: &str, size: u32) -> Result<Option<Picture>, MusicFailure> {
        self.on(|plugin| plugin.artwork(id, size))
    }
}

impl<P: Plugin + Metadata + Default> Listener<'_, P> {
    pub fn describe(&self, ids: &[String]) -> Result<Vec<Details>, MusicFailure> {
        self.on(|plugin| plugin.describe(ids))
    }
}

impl<P: Plugin + Control + Default> Listener<'_, P> {
    pub fn control(&self, command: Command, destination: Option<&str>) -> Result<(), MusicFailure> {
        self.on(|plugin| plugin.control(command, destination))
    }

    pub fn now(&self, destination: Option<&str>) -> Result<NowPlaying, MusicFailure> {
        self.on(|plugin| plugin.now(destination))
    }
}

impl<P: Plugin + Destinations + Default> Listener<'_, P> {
    pub fn destinations(&self) -> Result<Vec<Destination>, MusicFailure> {
        self.on(Destinations::destinations)
    }

    pub fn choose(&self, id: &str) -> Result<(), MusicFailure> {
        self.on(|plugin| plugin.choose(id))
    }
}
