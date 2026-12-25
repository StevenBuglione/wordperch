use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use wordperch_intelligence_api::rules::ahead::Ahead;

const BOOKS: usize = 2;
const UNUSED: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Key {
    book: u64,
    length: usize,
    place: Option<(usize, i32)>,
}

impl Key {
    fn of(sections: &[(String, String)], place: Option<(&str, i32)>) -> Self {
        let mut hasher = DefaultHasher::new();
        sections.hash(&mut hasher);
        Self {
            book: hasher.finish(),
            length: sections.iter().map(|(_, text)| text.len()).sum(),
            place: place.and_then(|(href, offset)| {
                let at = sections.iter().position(|(section, _)| section == href);
                at.map(|at| (at, offset))
            }),
        }
    }
}

#[derive(Debug)]
struct Entry {
    key: Key,
    ahead: Ahead,
    used: Instant,
}

#[derive(Debug, Default)]
pub(crate) struct Kept(Mutex<Vec<Entry>>);

impl Kept {
    fn entries(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn drop_unused(&self, unused: Duration) {
        self.entries().retain(|entry| entry.used.elapsed() < unused);
    }

    fn found(&self, key: Key) -> Option<Ahead> {
        let mut entries = self.entries();
        let entry = entries.iter_mut().find(|entry| entry.key == key)?;
        entry.used = Instant::now();
        Some(entry.ahead.clone())
    }

    fn keep(&self, key: Key, ahead: Ahead) {
        let mut entries = self.entries();
        entries.retain(|entry| entry.key != key);
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.used));
        entries.truncate(BOOKS - 1);
        entries.push(Entry {
            key,
            ahead,
            used: Instant::now(),
        });
    }

    fn drop_later(self: &Arc<Self>) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            self.entries().clear();
            return;
        };
        let kept = Arc::downgrade(self);
        runtime.spawn(async move {
            tokio::time::sleep(UNUSED).await;
            if let Some(kept) = kept.upgrade() {
                kept.drop_unused(UNUSED);
            }
        });
    }

    pub(crate) fn ahead(
        self: &Arc<Self>,
        sections: &[(String, String)],
        place: Option<(&str, i32)>,
        make: impl FnOnce() -> Ahead,
    ) -> Ahead {
        let key = Key::of(sections, place);
        let ahead = self.found(key).unwrap_or_else(|| {
            let ahead = make();
            self.keep(key, ahead.clone());
            ahead
        });
        self.drop_later();
        ahead
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn book(last: &str) -> Vec<(String, String)> {
        [("c1", "Mara waited."), ("c2", last)]
            .map(|(href, text)| (href.into(), text.into()))
            .into()
    }

    fn asked(kept: &Arc<Kept>, sections: &[(String, String)], place: Option<(&str, i32)>) -> (bool, Ahead) {
        let made = Cell::new(false);
        let ahead = kept.ahead(sections, place, || {
            made.set(true);
            crate::voice::later(sections, place)
        });
        assert_eq!(ahead, crate::voice::later(sections, place));
        (made.get(), ahead)
    }

    #[tokio::test]
    async fn the_same_text_and_place_are_read_once() {
        let kept = Arc::default();
        let sections = book("Then Thornmouth fell.");
        assert!(asked(&kept, &sections, Some(("c1", 12))).0);
        assert!(!asked(&kept, &sections, Some(("c1", 12))).0);
        let (made, further) = asked(&kept, &sections, Some(("c2", 21)));
        assert!(made && further.names.is_empty(), "the reader went on");
    }

    #[tokio::test]
    async fn text_that_changed_under_the_same_name_is_read_again() {
        let kept = Arc::default();
        assert!(asked(&kept, &book(""), Some(("c1", 12))).1.names.is_empty());
        let (made, filled) = asked(&kept, &book("Then Thornmouth fell."), Some(("c1", 12)));
        assert!(made && filled.names.contains("thornmouth"));
    }

    #[tokio::test]
    async fn only_the_last_two_are_kept_and_only_for_a_while() {
        let kept = Arc::default();
        let books = ["Then Thornmouth fell.", "Then Corin came.", "Then Vale rang."].map(book);
        for sections in &books {
            asked(&kept, sections, None);
        }
        assert_eq!(kept.entries().len(), BOOKS);
        assert!(!asked(&kept, &books[1], None).0 && !asked(&kept, &books[2], None).0);
        assert!(asked(&kept, &books[0], None).0, "the oldest made room");
        kept.drop_unused(UNUSED);
        assert_eq!(kept.entries().len(), BOOKS);
        kept.drop_unused(Duration::ZERO);
        assert!(kept.entries().is_empty());
    }

    #[test]
    fn nothing_stays_where_nothing_could_drop_it() {
        let kept = Arc::default();
        asked(&kept, &book("Then Corin came."), None);
        assert!(kept.entries().is_empty());
    }
}
