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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VideoPart {
    Details,
    Artwork,
    Subtitles,
    #[serde(other)]
    Unknown,
}

fn repeats<T: PartialEq>(names: &[T], unknown: &T) -> bool {
    let known = names.iter().filter(|name| *name != unknown);
    known.enumerate().any(|(at, name)| {
        names
            .iter()
            .filter(|name| *name != unknown)
            .skip(at + 1)
            .any(|other| other == name)
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSpec {
    pub ways: Vec<VideoWay>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub has: Vec<VideoPart>,
    #[serde(flatten)]
    pub later: BTreeMap<String, serde_json::Value>,
}

impl VideoSpec {
    pub fn plays(&self, way: VideoWay) -> bool {
        self.ways.contains(&way)
    }

    pub fn tells(&self, part: VideoPart) -> bool {
        self.has.contains(&part)
    }

    pub fn interfaces(&self) -> Vec<&'static str> {
        let file = self.plays(VideoWay::File).then_some("video-file");
        let details = self.tells(VideoPart::Details).then_some("video-details");
        let artwork = self.tells(VideoPart::Artwork).then_some("video-artwork");
        let subtitles = self.tells(VideoPart::Subtitles).then_some("video-subtitles");
        std::iter::once("video")
            .chain(file)
            .chain(details)
            .chain(artwork)
            .chain(subtitles)
            .collect()
    }

    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.plays(VideoWay::File) {
            out.push("video.ways must name a way this WordPerch can play: FILE".into());
        }
        for (twice, list) in [
            (repeats(&self.ways, &VideoWay::Unknown), "ways"),
            (repeats(&self.has, &VideoPart::Unknown), "has"),
        ] {
            if twice {
                out.push(format!("video.{list} names something twice"));
            }
        }
        out
    }

    pub fn unknown(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .later
            .keys()
            .map(|name| format!("video.{name} is not something this kit knows"))
            .collect();
        for (unknown, list) in [
            (self.ways.contains(&VideoWay::Unknown), "ways"),
            (self.has.contains(&VideoPart::Unknown), "has"),
        ] {
            if unknown {
                out.push(format!("video.{list} names something this kit doesn't know"));
            }
        }
        out
    }
}
