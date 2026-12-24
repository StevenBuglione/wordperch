use serde::Deserialize;
use wordperch_plugin::facts::{Step, encoded};

use crate::{Text, unreadable};

const API: &str = "wikipedia.org/w/api.php?format=json&formatversion=2&action=query&redirects=1";

#[derive(Deserialize)]
struct Answer {
    query: Query,
}

#[derive(Deserialize)]
struct Query {
    pages: Vec<Page>,
    rightsinfo: Rights,
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    missing: bool,
    #[serde(default)]
    extract: String,
    canonicalurl: Option<String>,
    #[serde(default)]
    pageprops: Properties,
}

#[derive(Default, Deserialize)]
struct Properties {
    disambiguation: Option<String>,
}

#[derive(Deserialize)]
struct Rights {
    url: String,
    text: String,
}

pub(crate) fn address(language: &str, title: &str) -> String {
    let wanted = encoded("extracts|info|pageprops");
    format!(
        "https://{language}.{API}&prop={wanted}&exintro=1&explaintext=1&inprop=url&ppprop=disambiguation&meta=siteinfo&siprop=rightsinfo&titles={}",
        encoded(title)
    )
}

fn licence(rights: &Rights) -> String {
    if let Some((_, terms)) = rights.url.split_once("creativecommons.org/licenses/") {
        let mut parts = terms.split('/');
        if let (Some(kind), Some(version)) = (parts.next(), parts.next()) {
            return format!("CC {} {version}", kind.to_uppercase()).trim_end().to_owned();
        }
    }
    let plain = rights
        .text
        .replace("Attribution-Share Alike", "BY-SA")
        .replace("Attribution-ShareAlike", "BY-SA");
    plain.replace("Creative Commons", "CC")
}

pub(crate) fn read(language: &str, body: &str) -> Result<Option<Text>, Step> {
    let answer: Answer = serde_json::from_str(body).map_err(|_| unreadable("Wikipedia"))?;
    let licence = licence(&answer.query.rightsinfo);
    let page = answer.query.pages.into_iter().next();
    let usable = page.filter(|page| !page.missing && page.pageprops.disambiguation.is_none());
    Ok(usable.and_then(|page| {
        Some(Text {
            link: page.canonicalurl?,
            language: language.to_owned(),
            licence,
            licence_link: Some(answer.query.rightsinfo.url),
            body: Some(tidy(&page.extract)).filter(|text| !text.is_empty())?,
        })
    }))
}

fn tidy(extract: &str) -> String {
    let mut out = String::with_capacity(extract.len());
    let mut rest = extract.trim();
    while let Some(open) = rest.find('(') {
        let (before, inside) = rest.split_at(open);
        let Some(close) = closing(inside) else { break };
        let (bracket, after) = inside.split_at(close);
        out.push_str(before);
        out.push_str(&bracketed(bracket));
        rest = after;
    }
    out.push_str(rest);
    out.replace("  ", " ").replace(" ,", ",").replace(" .", ".")
}

fn closing(text: &str) -> Option<usize> {
    let mut depth = 0_u32;
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 {
            return Some(at + c.len_utf8());
        }
    }
    None
}

fn bracketed(bracket: &str) -> String {
    let inside = bracket.trim_start_matches('(').trim_end_matches(')').trim();
    let sounds = |part: &str| {
        let part = part.trim();
        part.is_empty()
            || part
                .split(['-', ' '])
                .any(|word| word.len() > 1 && word == word.to_uppercase() && word.chars().all(char::is_alphabetic))
    };
    let Some((first, rest)) = inside.split_once(';') else {
        return if inside.is_empty() {
            String::new()
        } else {
            bracket.to_owned()
        };
    };
    if sounds(first) && !rest.trim().is_empty() {
        format!("({})", rest.trim())
    } else {
        bracket.to_owned()
    }
}
