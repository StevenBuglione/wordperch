//! `Comic.comicInfo`: what a `ComicInfo.xml` says, read by Xerces with namespaces off and no DTD. Anything that
//! can't be parsed gives no information rather than refusing the comic.

use serde::{Deserialize, Serialize};
use wordperch_domain::kotlin;

use crate::java::text::{is_regex_space, replace_runs};
use crate::xml::{self, Xml};

/// What a comic's ComicInfo.xml says about it (`ComicInfo`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComicInfo {
    pub series: Option<String>,
    pub number: Option<String>,
    pub title: Option<String>,
    /// `Manga` is `YesAndRightToLeft`: the pages are read right to left.
    pub right_to_left: bool,
    pub writer: Option<String>,
    pub language: Option<String>,
}

/// The first element named `name` below the document element: its text with `\s` runs made one space and
/// trimmed, when that is 1 to 256 UTF-16 units with no control characters.
fn field(xml: &Xml<'_, '_>, name: &str) -> Option<String> {
    let node = xml.elements_by_tag_name(name).next()?;
    let text = replace_runs(&xml.text_content(node), is_regex_space);
    let text = kotlin::trim(&text);
    let length = kotlin::utf16_len(text);
    ((1..=256).contains(&length) && !text.chars().any(kotlin::is_iso_control)).then(|| text.to_owned())
}

/// `Comic.comicInfo(bytes)`.
pub fn comic_info(bytes: &[u8]) -> ComicInfo {
    xml::with_document_without_namespaces(bytes, |xml| ComicInfo {
        series: field(xml, "Series"),
        number: field(xml, "Number"),
        title: field(xml, "Title"),
        right_to_left: field(xml, "Manga").as_deref() == Some("YesAndRightToLeft"),
        writer: field(xml, "Writer").map(|w| kotlin::trim(w.split(',').next().unwrap_or_default()).to_owned()),
        language: field(xml, "LanguageISO"),
    })
    .unwrap_or_default()
}
