use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::http::request::Parts;
use tokio::sync::Notify;
use wordperch_library_api::catalog::query::resolve;
use wordperch_sources_api::{ENGLISH, LANGUAGES};

use super::super::support::query;

const MOST: usize = 50;

fn offered(asked: Option<&str>) -> &'static str {
    let asked = asked
        .and_then(|asked| asked.split(['-', '_']).next())
        .unwrap_or_default();
    let mut languages = LANGUAGES.into_iter();
    languages.find(|one| one.eq_ignore_ascii_case(asked)).unwrap_or(ENGLISH)
}

pub(in crate::api) fn read_in(parts: &Parts) -> &'static str {
    offered(query(&parts.uri, "language").as_deref())
}

#[derive(Debug, Default)]
pub(in crate::api) struct Opened {
    newest_first: Mutex<VecDeque<(String, String)>>,
    languages: Mutex<BTreeSet<&'static str>>,
    news: Arc<Notify>,
}

impl Opened {
    pub(in crate::api) fn add(&self, connection: &str, author: &str, language: &'static str) {
        if let Some((connection, person)) = resolve(connection, author) {
            let mut languages = self.languages.lock().unwrap_or_else(PoisonError::into_inner);
            languages.insert(language);
            drop(languages);
            self.put_first((connection, person.to_owned()));
        }
    }

    fn put_first(&self, author: (String, String)) {
        let mut opened = self.newest_first.lock().unwrap_or_else(PoisonError::into_inner);
        opened.retain(|one| *one != author);
        opened.push_front(author);
        opened.truncate(MOST);
        drop(opened);
        self.news.notify_one();
    }

    pub(super) fn newest_first(&self) -> Vec<(String, String)> {
        let opened = self.newest_first.lock().unwrap_or_else(PoisonError::into_inner);
        opened.iter().cloned().collect()
    }

    pub(super) fn languages(&self) -> Vec<&'static str> {
        let mut languages = self.languages.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *languages).into_iter().collect()
    }

    pub(super) fn news(&self) -> Arc<Notify> {
        Arc::clone(&self.news)
    }
}

pub(super) async fn within(news: &Notify, wait: Duration) -> bool {
    tokio::time::timeout(wait, news.notified()).await.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people(opened: &Opened) -> Vec<String> {
        opened.newest_first().into_iter().map(|(_, person)| person).collect()
    }

    #[test]
    fn the_author_opened_last_comes_first_and_old_ones_are_forgotten() {
        let opened = Opened::default();
        for person in ["a", "b", "a"] {
            opened.add("library", person, "en");
        }
        assert_eq!(people(&opened), ["a", "b"]);
        for person in 0..MOST {
            opened.add("library", &person.to_string(), "en");
        }
        assert_eq!(people(&opened).len(), MOST);
        assert!(!people(&opened).contains(&"a".to_owned()));
    }

    #[test]
    fn an_author_of_another_library_is_remembered_with_that_library() {
        let opened = Opened::default();
        for author in ["7", "@home/7", "@", "@/8"] {
            opened.add("library", author, "es");
        }
        let known = [("library", "8"), ("member-home", "7"), ("library", "7")];
        assert_eq!(
            opened.newest_first(),
            known.map(|(library, person)| (library.to_owned(), person.to_owned()))
        );
    }

    #[test]
    fn a_language_the_app_isnt_written_in_or_an_odd_one_is_english() {
        for (asked, language) in [("es", "es"), ("es-MX", "es"), ("ES", "es"), ("en-GB", "en")] {
            assert_eq!(offered(Some(asked)), language, "{asked}");
        }
        for odd in ["", "fr", "español", "es;x", "-", "../es"] {
            assert_eq!(offered(Some(odd)), "en", "{odd}");
        }
        assert_eq!(offered(None), "en");
    }

    #[tokio::test(start_paused = true)]
    async fn an_opened_author_ends_the_wait_also_when_it_was_opened_before_the_wait() {
        let opened = Opened::default();
        opened.add("library", "a", "en");
        let news = opened.news();
        assert!(within(&news, Duration::from_mins(10)).await);
        assert!(!within(&news, Duration::from_mins(10)).await);
    }
}
