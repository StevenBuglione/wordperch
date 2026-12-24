use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use wordperch_content::naming::java_space;
pub use wordperch_content::naming::{isbn13, title_key};
use wordperch_core::utf16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Confidence {
    File,
    Isbn,
    TitleAndAuthor,
    Title,
}

impl Confidence {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Isbn => "isbn",
            Self::TitleAndAuthor => "title_and_author",
            Self::Title => "title",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub work: String,
    pub title: String,
    pub isbn: Option<String>,
    pub writers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub a: String,
    pub b: String,
    pub confidence: Confidence,
}

pub fn utf16_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

pub fn family_names(writers: &[String]) -> HashSet<String> {
    writers
        .iter()
        .filter_map(|name| {
            let family = match name.split_once(',') {
                Some((before, _)) => before,
                None => utf16::trim(name).rsplit(java_space).next().unwrap_or_default(),
            };
            let key = title_key(family);
            let last = key.rsplit(' ').next().unwrap_or_default();
            (!last.is_empty()).then(|| last.to_owned())
        })
        .collect()
}

pub fn pairs<S: std::hash::BuildHasher>(
    entries: &[Entry],
    settled: &HashSet<(String, String), S>,
    same_file: &[(String, String)],
) -> Vec<Pair> {
    let mut found: HashMap<(String, String), Confidence> = HashMap::new();
    let mut offer = |x: &Entry, y: &Entry, c: Confidence| {
        if x.work == y.work {
            return;
        }
        let key = if utf16_cmp(&x.work, &y.work) == Ordering::Less {
            (x.work.clone(), y.work.clone())
        } else {
            (y.work.clone(), x.work.clone())
        };
        if settled.contains(&key) {
            return;
        }
        let had = found.entry(key).or_insert(c);
        if c < *had {
            *had = c;
        }
    };
    let by_work: HashMap<&str, &Entry> = entries.iter().map(|e| (e.work.as_str(), e)).collect();
    for (a, b) in same_file {
        if let (Some(x), Some(y)) = (by_work.get(a.as_str()), by_work.get(b.as_str())) {
            offer(x, y, Confidence::File);
        }
    }
    for same in groups(
        entries
            .iter()
            .filter_map(|e| isbn13(e.isbn.as_deref()).map(|isbn| (isbn, e))),
    ) {
        each_pair(&same, |x, y| offer(x, y, Confidence::Isbn));
    }
    let titled = entries
        .iter()
        .map(|e| (title_key(&e.title), e))
        .filter(|(k, _)| !k.is_empty());
    for same in groups(titled) {
        each_pair(&same, |x, y| {
            if let Some(confidence) = by_title(x, y) {
                offer(x, y, confidence);
            }
        });
    }
    let mut out: Vec<Pair> = found
        .into_iter()
        .map(|((a, b), confidence)| Pair { a, b, confidence })
        .collect();
    out.sort_by(|x, y| {
        x.confidence
            .cmp(&y.confidence)
            .then_with(|| utf16_cmp(&x.a, &y.a))
            .then_with(|| utf16_cmp(&x.b, &y.b))
    });
    out
}

fn each_pair<'a>(same: &[&'a Entry], mut visit: impl FnMut(&'a Entry, &'a Entry)) {
    for (i, &x) in same.iter().enumerate() {
        for &y in same.iter().skip(i + 1) {
            visit(x, y);
        }
    }
}

fn by_title(x: &Entry, y: &Entry) -> Option<Confidence> {
    let x = family_names(&x.writers);
    let y = family_names(&y.writers);
    if !x.is_empty() && !y.is_empty() && !x.is_disjoint(&y) {
        Some(Confidence::TitleAndAuthor)
    } else if x.is_empty() || y.is_empty() {
        Some(Confidence::Title)
    } else {
        None
    }
}

fn groups<'a>(keyed: impl Iterator<Item = (String, &'a Entry)>) -> Vec<Vec<&'a Entry>> {
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Vec<&Entry>> = Vec::new();
    for (key, entry) in keyed {
        let at = *index.entry(key).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        if let Some(group) = out.get_mut(at) {
            group.push(entry);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(work: &str, title: &str, isbn: Option<&str>, writers: &[&str]) -> Entry {
        Entry {
            work: work.into(),
            title: title.into(),
            isbn: isbn.map(Into::into),
            writers: writers.iter().map(|w| (*w).to_owned()).collect(),
        }
    }

    #[test]
    fn family_names_agree_however_written() {
        let names = family_names(&["Ursula K. Le Guin".into(), "Le Guin, Ursula".into(), " ".into()]);
        assert_eq!(names, HashSet::from(["guin".to_owned()]));
    }

    #[test]
    fn pairs_strongest_first_and_settled_left_out() {
        let entries = [
            entry("b", "Lantern", Some("9780306406157"), &["Ann Reed"]),
            entry("a", "The Lantern", None, &["Reed, Ann"]),
            entry("c", "Lantern", Some("0306406152"), &[]),
            entry("d", "Lantern", None, &["Other Person"]),
        ];
        let found = pairs(&entries, &HashSet::new(), &[]);
        let shown: Vec<(&str, &str, &str)> = found
            .iter()
            .map(|p| (p.a.as_str(), p.b.as_str(), p.confidence.reason()))
            .collect();
        assert_eq!(
            shown,
            [
                ("b", "c", "isbn"),
                ("a", "b", "title_and_author"),
                ("a", "c", "title"),
                ("c", "d", "title")
            ]
        );
        let settled = HashSet::from([("b".to_owned(), "c".to_owned())]);
        assert!(
            pairs(&entries, &settled, &[])
                .iter()
                .all(|p| (p.a.as_str(), p.b.as_str()) != ("b", "c"))
        );
        let file = pairs(&entries, &HashSet::new(), &[("a".into(), "d".into())]);
        assert_eq!(file[0].confidence, Confidence::File);
    }
}
