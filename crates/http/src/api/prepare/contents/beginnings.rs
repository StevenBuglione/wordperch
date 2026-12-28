use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use wordperch_content::epub;
use wordperch_reading_api::edition::Edition as _;

use super::super::format::{self, Format, Unread};
use super::super::{files, lock, routes};
use super::{PATIENCE, blocking, digest_of};
use crate::Services;
use crate::api::Api;

const LONGEST: usize = 48;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::api) enum Begins {
    Words(String),
    Picture,
}

fn readable(one: char) -> bool {
    !one.is_control()
        && !matches!(one, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

fn first_words(text: &str) -> Option<String> {
    let line = text.lines().find(|line| line.chars().any(char::is_alphanumeric))?;
    let mut said = String::new();
    let mut length = 0;
    for word in line.split_whitespace() {
        let word: String = word.chars().filter(|one| readable(*one)).collect();
        let own = word.chars().count();
        if own == 0 {
            continue;
        }
        if length > 0 && length + 1 + own > LONGEST {
            let kept = said.trim_end_matches([',', ';', ':', '.', '-', '\u{2013}', '\u{2014}', ' ']);
            return Some(format!("{kept}\u{2026}"));
        }
        if own > LONGEST {
            return Some(word.chars().take(LONGEST).chain(['\u{2026}']).collect());
        }
        if length > 0 {
            said.push(' ');
            length += 1;
        }
        said.push_str(&word);
        length += own;
    }
    Some(said).filter(|said| !said.is_empty())
}

fn drawn<S: Services>(api: &Api<S>, digest: &str, silent: Vec<String>) -> Result<HashSet<String>, Unread> {
    let original = api.prepare.dirs.original::<S>(digest);
    let kind = format::kept(&original).map_err(|e| Unread::Internal(e.to_string()))?;
    if matches!(kind, Format::Pdf | Format::Comic(_)) {
        return Ok(silent.into_iter().collect());
    }
    Ok(epub::pictured(&routes::readable(api, digest, kind)?, silent)
        .into_iter()
        .collect())
}

async fn pictured<S: Services>(api: &Arc<Api<S>>, digest: String, silent: Vec<String>) -> Arc<HashSet<String>> {
    if let Some(found) = lock(&api.prepare.contents.pictures).get(&digest) {
        return found;
    }
    if !files::is_file(&api.prepare.dirs.original::<S>(&digest)) {
        return Arc::default();
    }
    let asked = digest.clone();
    let looked = blocking(api, move |api| drawn(api, &asked, silent));
    match tokio::time::timeout(PATIENCE, looked).await {
        Ok(Ok(found)) => {
            let found = Arc::new(found);
            lock(&api.prepare.contents.pictures).put(digest, Arc::clone(&found));
            found
        }
        Ok(Err(_)) | Err(_) => Arc::default(),
    }
}

pub(in crate::api) async fn beginnings<S: Services>(api: &Arc<Api<S>>, edition: &str) -> HashMap<String, Begins> {
    let edition = edition.to_owned();
    let read = api.db(move |store| {
        store.read(|db| {
            Ok((
                digest_of::<S>(db, &edition)?,
                S::ReadingEdition::resource_beginnings(db, &edition)?,
            ))
        })
    });
    let Ok((digest, texts)) = read.await else {
        return HashMap::new();
    };
    let mut found = HashMap::new();
    let mut silent = Vec::new();
    for (href, text) in texts {
        if let Some(words) = first_words(&text) {
            found.insert(href, Begins::Words(words));
        } else {
            silent.push(href);
        }
    }
    if let Some(digest) = digest.filter(|_| !silent.is_empty()) {
        let pictures = pictured(api, digest, silent).await;
        found.extend(pictures.iter().map(|href| (href.clone(), Begins::Picture)));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::first_words;

    #[test]
    fn a_section_is_told_by_its_first_line_cut_at_a_word() {
        let said = |text: &str| first_words(text);
        assert_eq!(
            said("The tide was out.\nNobody saw.").as_deref(),
            Some("The tide was out.")
        );
        assert_eq!(said("  \n* * *\n\n Seven  ropes ").as_deref(), Some("Seven ropes"));
        assert_eq!(
            said("The lamp on the harbour wall had been out for three nights, and nobody said so.").as_deref(),
            Some("The lamp on the harbour wall had been out for\u{2026}")
        );
        assert_eq!(
            said("She counted the ropes, the oars, the lamps, and the unremarkable rest.").as_deref(),
            Some("She counted the ropes, the oars, the lamps, and\u{2026}")
        );
        assert_eq!(
            said("She counted the ropes, the oars, the old lamps, unremarkably.").as_deref(),
            Some("She counted the ropes, the oars, the old lamps\u{2026}")
        );
        assert_eq!(said(&"\u{6f6e}".repeat(90)).unwrap().chars().count(), 49);
        assert_eq!(
            said("\u{202e}sdrawkcab\u{202c} words").as_deref(),
            Some("sdrawkcab words")
        );
        assert_eq!(said(""), None);
        assert_eq!(said(" \n * * * \n"), None);
    }
}
