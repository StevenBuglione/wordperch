use super::TestHost;
use crate::Plugin;
use crate::draft::video::{
    Description, Drawn, FilePlace, Item, Listing, Section, Subtitled, Video, VideoArtwork, VideoDetails, VideoFailure,
    VideoFile, VideoSubtitles,
};

impl<P: Plugin + Video + Default> TestHost<P> {
    pub fn sections(&self) -> Result<Vec<Section>, VideoFailure> {
        self.on(None, |plugin, _| plugin.sections())
    }

    pub fn catalogue(&self, after: Option<&str>) -> Result<Listing, VideoFailure> {
        self.on(None, |plugin, _| plugin.catalogue(after))
    }

    pub fn items(&self, ids: &[String]) -> Result<Vec<Item>, VideoFailure> {
        self.on(None, |plugin, _| plugin.items(ids))
    }
}

impl<P: Plugin + VideoFile + Default> TestHost<P> {
    pub fn file(&self, item: &str, version: &str) -> Result<FilePlace, VideoFailure> {
        self.on(None, |plugin, _| plugin.file(item, version))
    }
}

impl<P: Plugin + VideoDetails + Default> TestHost<P> {
    pub fn details(&self, ids: &[String]) -> Result<Vec<Description>, VideoFailure> {
        self.on(None, |plugin, _| plugin.details(ids))
    }
}

impl<P: Plugin + VideoArtwork + Default> TestHost<P> {
    pub fn artwork(&self, ids: &[String]) -> Result<Vec<Drawn>, VideoFailure> {
        self.on(None, |plugin, _| plugin.artwork(ids))
    }
}

impl<P: Plugin + VideoSubtitles + Default> TestHost<P> {
    pub fn subtitles(&self, ids: &[String]) -> Result<Vec<Subtitled>, VideoFailure> {
        self.on(None, |plugin, _| plugin.subtitles(ids))
    }
}
