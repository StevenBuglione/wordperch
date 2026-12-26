use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const DRAFT: &str = "wordperch:draft";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VideoWay {
    File,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSpec {
    pub ways: Vec<VideoWay>,
    #[serde(flatten)]
    pub later: BTreeMap<String, serde_json::Value>,
}

impl VideoSpec {
    pub fn plays(&self, way: VideoWay) -> bool {
        self.ways.contains(&way)
    }

    pub fn interfaces(&self) -> Vec<&'static str> {
        let file = self.plays(VideoWay::File).then_some("video-file");
        std::iter::once("video").chain(file).collect()
    }

    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.plays(VideoWay::File) {
            out.push("video.ways must name a way this WordPerch can play: FILE".into());
        }
        if self.ways.iter().filter(|way| **way == VideoWay::File).count() > 1 {
            out.push("video.ways names something twice".into());
        }
        out
    }

    pub fn unknown(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .later
            .keys()
            .map(|name| format!("video.{name} is not something this kit knows"))
            .collect();
        if self.ways.contains(&VideoWay::Unknown) {
            out.push("video.ways names something this kit doesn't know".into());
        }
        out
    }
}
