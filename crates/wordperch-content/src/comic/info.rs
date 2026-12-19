use serde::{Deserialize, Serialize};
use wordperch_domain::utf16;

use crate::java::text::{is_regex_space, replace_runs};
use crate::xml::{self, Xml};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComicInfo {
    pub series: Option<String>,
    pub number: Option<String>,
    pub title: Option<String>,
    pub right_to_left: bool,
    pub writer: Option<String>,
    pub language: Option<String>,
}

fn field(xml: &Xml<'_, '_>, name: &str) -> Option<String> {
    let node = xml.elements_by_tag_name(name).next()?;
    let text = replace_runs(&xml.text_content(node), is_regex_space);
    let text = utf16::trim(&text);
    let length = utf16::utf16_len(text);
    ((1..=256).contains(&length) && !text.chars().any(utf16::is_iso_control)).then(|| text.to_owned())
}

pub fn comic_info(bytes: &[u8]) -> ComicInfo {
    xml::with_document_without_namespaces(bytes, |xml| ComicInfo {
        series: field(xml, "Series"),
        number: field(xml, "Number"),
        title: field(xml, "Title"),
        right_to_left: field(xml, "Manga").as_deref() == Some("YesAndRightToLeft"),
        writer: field(xml, "Writer").map(|w| utf16::trim(w.split(',').next().unwrap_or_default()).to_owned()),
        language: field(xml, "LanguageISO"),
    })
    .unwrap_or_default()
}
