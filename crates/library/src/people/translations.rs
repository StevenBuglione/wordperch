use serde::{Deserialize, Serialize};
use wordperch_library_api::people::{Kind, SourceText};

use super::Known;

const BIOGRAPHY: &str = "biography";
const ENGLISH: &str = "en";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Translation {
    text: String,
    language: Option<String>,
    link: Option<String>,
    licence: Option<String>,
    licence_link: Option<String>,
    creator: Option<String>,
}

pub(super) fn read(kept: Option<String>) -> Vec<Translation> {
    kept.and_then(|kept| serde_json::from_str(&kept).ok())
        .unwrap_or_default()
}

pub(super) fn write(texts: &[SourceText]) -> Option<String> {
    let translations: Vec<Translation> = texts
        .iter()
        .map(|one| Translation {
            text: one.text.clone(),
            language: one.language.clone(),
            link: one.credit.link.clone(),
            licence: one.credit.licence.clone(),
            licence_link: one.credit.licence_link.clone(),
            creator: one.credit.creator.clone(),
        })
        .collect();
    (!translations.is_empty()).then(|| serde_json::to_string(&translations).ok())?
}

fn distance(language: Option<&String>, wanted: &str) -> u8 {
    let Some(language) = language else { return 1 };
    let language = language.split('-').next().unwrap_or(language);
    if language.eq_ignore_ascii_case(wanted) {
        0
    } else {
        1 + u8::from(!language.eq_ignore_ascii_case(ENGLISH))
    }
}

fn translate(row: &mut Known, wanted: &str) {
    let mut nearest = distance(row.language.as_ref(), wanted);
    for one in std::mem::take(&mut row.translations) {
        let far = distance(one.language.as_ref(), wanted);
        if far < nearest {
            nearest = far;
            row.text = Some(one.text);
            row.language = one.language;
            row.credit.link = one.link;
            row.credit.licence = one.licence;
            row.credit.licence_link = one.licence_link;
            row.credit.creator = one.creator;
        }
    }
}

pub(super) fn prefer(rows: &mut [Known], wanted: &str) {
    let told = |row: &Known| row.field == BIOGRAPHY && row.credit.kind == Kind::Source;
    for row in rows.iter_mut().filter(|row| told(row)) {
        translate(row, wanted);
    }
    let Some(first) = rows.iter().position(told) else {
        return;
    };
    let last = first + rows.iter().skip(first).take_while(|row| told(row)).count();
    if let Some(told) = rows.get_mut(first..last) {
        told.sort_by_key(|row| distance(row.language.as_ref(), wanted));
    }
}
