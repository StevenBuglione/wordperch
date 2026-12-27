use symphonia::core::meta::{StandardTag, Tag};
use wordperch_content::epub::position;

use super::labelled;

const PLACES: [&str; 7] = [
    "series-part",
    "series_part",
    "seriespart",
    "series_index",
    "series-index",
    "series_sequence",
    "series_position",
];
const MOVEMENTS: [&str; 2] = ["mvin", "movement"];
const LONGEST: usize = 16;

fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let text = text.strip_prefix('#').unwrap_or(text);
    let plain = text.len() <= LONGEST && text.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.');
    position(text).filter(|_| plain)
}

fn movement(text: &str) -> Option<f64> {
    let (at, _) = text.split_once('/').unwrap_or((text, ""));
    number(at).filter(|number| *number > 0.0)
}

fn under<'a>(tag: &'a Tag, labels: &[&str]) -> Option<&'a str> {
    labels.iter().find_map(|label| labelled(tag, label))
}

#[derive(Debug, Default)]
pub(super) struct Numbering {
    place: Option<f64>,
    movement: Option<f64>,
    part: Option<f64>,
    groupings: Vec<String>,
}

impl Numbering {
    pub(super) fn note(&mut self, tag: &Tag) {
        if let Some(text) = under(tag, &PLACES) {
            self.place = self.place.or(number(text));
        }
        if let Some(text) = under(tag, &MOVEMENTS) {
            self.movement = self.movement.or(movement(text));
        }
        if let Some(text) = labelled(tag, "part") {
            self.part = self.part.or(number(text));
        }
        if let Some(StandardTag::MovementNumber(at)) = &tag.std {
            self.movement = self.movement.or(movement(&at.to_string()));
        }
        if let Some(StandardTag::Grouping(text)) = &tag.std {
            self.groupings
                .extend(text.split(';').map(|name| name.trim().to_owned()));
        }
    }

    pub(super) fn within(&self, series: &str) -> Option<f64> {
        let grouped = || {
            let named = |name: &String| {
                let (name, at) = name.rsplit_once('#')?;
                number(at).filter(|_| name.trim_end().to_lowercase() == series.to_lowercase())
            };
            self.groupings.iter().find_map(named)
        };
        self.place.or(self.movement).or_else(grouped).or(self.part)
    }
}
