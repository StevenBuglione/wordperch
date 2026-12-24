use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;
use wordperch_plugin::facts::{Credit, Picture, Step, encoded};

use crate::unreadable;

const API: &str = "https://commons.wikimedia.org/w/api.php?format=json&formatversion=2&action=query&prop=imageinfo";

#[derive(Deserialize)]
struct Answer {
    query: Query,
}

#[derive(Deserialize)]
struct Query {
    pages: Vec<Page>,
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    imageinfo: Vec<Image>,
}

#[derive(Deserialize)]
struct Image {
    thumburl: Option<String>,
    thumbwidth: Option<u32>,
    thumbheight: Option<u32>,
    descriptionurl: String,
    #[serde(default)]
    extmetadata: BTreeMap<String, Entry>,
}

#[derive(Deserialize)]
struct Entry {
    value: Value,
}

pub(crate) fn address(file: &str) -> String {
    format!(
        "{API}&iiprop={}&iiurlwidth=1200&iiextmetadatafilter={}&titles={}",
        encoded("url|size|extmetadata"),
        encoded("LicenseShortName|LicenseUrl|Artist|NonFree"),
        encoded(&format!("File:{file}"))
    )
}

pub(crate) fn read(body: &str) -> Result<Option<Picture>, Step> {
    let answer: Answer = serde_json::from_str(body).map_err(|_| unreadable("Wikimedia Commons"))?;
    let image = answer.query.pages.into_iter().flat_map(|page| page.imageinfo).next();
    Ok(image.and_then(|image| {
        let told = |name: &str| {
            let value = image.extmetadata.get(name)?.value.as_str()?;
            Some(value.to_owned()).filter(|value| !value.trim().is_empty())
        };
        if image.extmetadata.contains_key("NonFree") {
            return None;
        }
        Some(Picture {
            address: image.thumburl.clone()?,
            width: image.thumbwidth,
            height: image.thumbheight,
            credit: Credit {
                link: Some(image.descriptionurl.clone()),
                licence: Some(told("LicenseShortName")?),
                licence_link: told("LicenseUrl"),
                creator: told("Artist"),
            },
        })
    }))
}
