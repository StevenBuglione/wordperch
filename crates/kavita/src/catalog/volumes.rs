use serde::Deserialize;

use super::id;
use crate::{Failure, Kavita, is_text_whitespace, reply};

impl Kavita {
    pub async fn reading_order(&self, key: &str, series: &str) -> Result<Vec<String>, Failure> {
        let series = id(series)?;
        let volumes: Vec<Volume> = reply(
            self.http
                .get(format!("{}?seriesId={series}", self.endpoint("Series/volumes")))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(volume_order(volumes).into_iter().map(|(id, _)| id).collect())
    }

    pub async fn files(&self, key: &str, series: &str) -> Result<Vec<(String, Option<String>)>, Failure> {
        let series = id(series)?;
        let volumes: Vec<Volume> = reply(
            self.http
                .get(format!("{}?seriesId={series}", self.endpoint("Series/volumes")))
                .header("x-api-key", key)
                .send()
                .await,
        )
        .await?;
        Ok(volume_order(volumes))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Volume {
    chapters: Vec<VolumeChapter>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    min_number: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VolumeChapter {
    id: i32,
    #[serde(default)]
    title_name: Option<String>,
    #[serde(default)]
    title: Option<String>,
}

fn file_title(chapter: &VolumeChapter, volume: Option<&str>) -> Option<String> {
    [chapter.title_name.as_deref(), volume, chapter.title.as_deref()]
        .into_iter()
        .flatten()
        .map(|t| t.trim_matches(is_text_whitespace))
        .find(|t| !t.is_empty() && t.chars().any(char::is_alphabetic))
        .map(crate::setup::book_title)
}

fn volume_order(mut volumes: Vec<Volume>) -> Vec<(String, Option<String>)> {
    let loose = |n: Option<f64>| n.is_none_or(|n| n <= 0.0 || n >= 100_000.0);
    volumes.sort_by(|a, b| {
        loose(a.min_number)
            .cmp(&loose(b.min_number))
            .then(a.min_number.unwrap_or(0.0).total_cmp(&b.min_number.unwrap_or(0.0)))
    });
    let mut seen = std::collections::HashSet::new();
    let mut files = Vec::new();
    for volume in volumes {
        for chapter in &volume.chapters {
            if seen.insert(chapter.id) {
                files.push((chapter.id.to_string(), file_title(chapter, volume.name.as_deref())));
            }
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::{Volume, volume_order};

    #[test]
    fn the_reading_order_puts_numbered_volumes_first_and_names_each_book_once() {
        let volumes: Vec<Volume> = serde_json::from_str(
            r#"[{"minNumber":0,"chapters":[{"id":9}]},{"minNumber":2,"chapters":[{"id":4},{"id":5}]},
                {"minNumber":100000,"chapters":[{"id":7}]},{"minNumber":1,"chapters":[{"id":3},{"id":4}]},{"chapters":[{"id":8}]}]"#,
        )
        .unwrap();
        let ids: Vec<String> = volume_order(volumes).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, ["3", "4", "5", "9", "8", "7"]);
    }
}
