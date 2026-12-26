use super::TestHost;
use crate::Plugin;
use crate::draft::video::{FilePlace, Item, Listing, Section, Video, VideoFailure, VideoFile};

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
