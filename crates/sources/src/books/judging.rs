use wordperch_content::naming::{isbn13, title_key};
use wordperch_sources_api::books::{MOST_OFFERED, Said};
use wordperch_sources_api::records::{BookIdentifier, BookRecord, Identifier};

use crate::matching::{ISBN, SAY_LITTLE, same_name};

const SPELT_WITH: usize = 5;
const SLIPS: usize = 2;
const SAY_WHAT_IT_IS: [&str; 6] = ["novel", "novella", "memoir", "roman", "short stories", "stories"];

fn value(kind: &str, value: &str) -> String {
    let isbn = (kind == ISBN).then(|| isbn13(Some(value))).flatten();
    isbn.unwrap_or_else(|| value.to_owned())
}

pub(super) fn same_number(one: &Identifier, other: &BookIdentifier) -> bool {
    one.kind == other.kind && value(&one.kind, &one.value) == value(&other.kind, &other.value)
}

pub(super) fn share_a_number(one: &BookRecord, other: &BookRecord) -> bool {
    one.identifiers.iter().any(|known| {
        let known = Identifier {
            kind: known.kind.clone(),
            value: known.value.clone(),
        };
        other.identifiers.iter().any(|number| same_number(&known, number))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Alike {
    Same,
    Partly,
    Different,
}

fn letters_apart(one: &str, other: &str) -> usize {
    let other: Vec<char> = other.chars().collect();
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (at, ours) in one.chars().enumerate() {
        let mut next = vec![at + 1];
        for ((theirs, above), before) in other.iter().zip(row.iter().skip(1)).zip(&row) {
            let left = next.last().copied().unwrap_or_default();
            next.push((before + usize::from(ours != *theirs)).min(left + 1).min(above + 1));
        }
        row = next;
    }
    row.last().copied().unwrap_or_default()
}

fn misspelt(one: &str, other: &str) -> bool {
    let (ours, theirs): (Vec<&str>, Vec<&str>) = (one.split(' ').collect(), other.split(' ').collect());
    let mut unlike = ours.iter().zip(&theirs).filter(|(one, other)| one != other);
    let only = unlike
        .next()
        .filter(|_| unlike.next().is_none() && ours.len() == theirs.len());
    only.is_some_and(|(one, other)| {
        let long = |word: &str| word.chars().count() >= SPELT_WITH && word.chars().all(char::is_alphabetic);
        long(one) && long(other) && letters_apart(one, other) <= SLIPS
    })
}

fn short(title: &str) -> String {
    title.split([':', ';']).next().map_or_default(title_key)
}

fn titles(said: &str, record: &BookRecord) -> Option<Alike> {
    let title = record.title.as_deref()?;
    let (ours, theirs) = (title_key(said), title_key(title));
    if ours.is_empty() || theirs.is_empty() {
        return None;
    }
    let subtitle = title_key(record.subtitle.as_deref().unwrap_or_default());
    let whole = title_key(&format!("{title} {}", record.subtitle.as_deref().unwrap_or_default()));
    let same_start = !short(said).is_empty() && short(said) == short(title);
    let says_nothing_new = subtitle.is_empty() || SAY_WHAT_IT_IS.contains(&subtitle.as_str());
    Some(if ours == whole || (ours == theirs && says_nothing_new) {
        Alike::Same
    } else if ours == theirs || same_start || misspelt(&short(said), &short(title)) {
        Alike::Partly
    } else {
        Alike::Different
    })
}

fn authors(said: &[String], record: &BookRecord) -> Option<bool> {
    (!said.is_empty() && !record.authors.is_empty()).then(|| {
        said.iter()
            .any(|ours| record.authors.iter().any(|theirs| same_name(ours, &theirs.name)))
    })
}

fn languages_differ(said: &Said, record: &BookRecord) -> bool {
    let first = |tag: &str| tag.split(['-', '_']).next().unwrap_or(tag).to_lowercase();
    let both = said.language.as_deref().zip(record.language.as_deref());
    both.is_some_and(|(ours, theirs)| first(ours) != first(theirs))
}

fn numbers_differ(said: &Said, record: &BookRecord) -> bool {
    let Some((series, number)) = said.series.as_deref().zip(said.number) else {
        return false;
    };
    let places = record
        .series
        .iter()
        .filter(|place| title_key(&place.name) == title_key(series));
    let mut numbers = places.filter_map(|place| place.number.as_deref()?.trim().parse::<f64>().ok());
    numbers.any(|theirs| (theirs - number).abs() > f64::EPSILON)
}

pub(super) fn may_be(said: &Said, record: &BookRecord) -> bool {
    let title = titles(&said.title, record).filter(|_| !said.named_after_file);
    title != Some(Alike::Different) && authors(&said.authors, record) != Some(false)
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Picked {
    One(Box<BookRecord>),
    Several(Vec<BookRecord>),
    Nothing,
}

impl Picked {
    fn several(mut records: Vec<BookRecord>) -> Self {
        records.truncate(MOST_OFFERED);
        if records.is_empty() {
            Self::Nothing
        } else {
            Self::Several(records)
        }
    }
}

pub(super) fn read(said: &Said, asked: &Identifier, sure: bool, records: Vec<BookRecord>) -> Picked {
    let mut about: Vec<BookRecord> = records
        .into_iter()
        .filter(|record| record.identifiers.iter().any(|number| same_number(asked, number)))
        .collect();
    let fits: Vec<usize> = (0_usize..)
        .zip(&about)
        .filter(|(_, record)| sure || may_be(said, record))
        .map(|(at, _)| at)
        .collect();
    match fits.as_slice() {
        [only] => Picked::One(Box::new(about.swap_remove(*only))),
        _ => Picked::several(about),
    }
}

pub(super) fn advised(said: &Said, asked: &Identifier, mut records: Vec<BookRecord>) -> Picked {
    records.retain(|record| record.identifiers.iter().any(|number| same_number(asked, number)));
    match pick(said, records.clone()) {
        Picked::Nothing => {
            records.retain(|record| said.named_after_file || authors(&said.authors, record) == Some(true));
            Picked::several(records)
        }
        picked @ (Picked::One(_) | Picked::Several(_)) => picked,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    Clear,
    Possible,
}

fn fit(said: &Said, record: &BookRecord) -> Option<Fit> {
    let title = titles(&said.title, record)?;
    let author = authors(&said.authors, record);
    if title == Alike::Different || author == Some(false) {
        return None;
    }
    let clear = title == Alike::Same
        && author == Some(true)
        && !SAY_LITTLE.contains(&title_key(&said.title).as_str())
        && !languages_differ(said, record)
        && !numbers_differ(said, record);
    Some(if clear { Fit::Clear } else { Fit::Possible })
}

fn year(text: Option<&str>) -> Option<&str> {
    text?.get(..4)
}

pub(super) fn pick(said: &Said, records: Vec<BookRecord>) -> Picked {
    let (mut clear, mut possible) = (Vec::new(), Vec::new());
    for record in records {
        match fit(said, &record) {
            Some(Fit::Clear) => clear.push(record),
            Some(Fit::Possible) => possible.push(record),
            None => {}
        }
    }
    let other_year = |record: &BookRecord| {
        let both = year(said.published.as_deref()).zip(year(record.published.as_deref()));
        both.is_none_or(|(ours, theirs)| ours != theirs)
    };
    for found in [&mut clear, &mut possible] {
        found.sort_by_cached_key(|record| (other_year(record), record.id.clone()));
        found.dedup_by(|one, other| one.id == other.id);
    }
    let one_book = clear
        .split_first()
        .is_some_and(|(first, rest)| rest.iter().all(|other| share_a_number(first, other)));
    if one_book {
        return Picked::One(Box::new(clear.swap_remove(0)));
    }
    Picked::several(if clear.is_empty() { possible } else { clear })
}

#[cfg(test)]
mod tests {
    use wordperch_sources_api::records::{Contributor, Level, SeriesPlace};

    use super::*;

    fn said(title: &str, authors: &[&str]) -> Said {
        Said {
            title: title.to_owned(),
            authors: authors.iter().map(|name| (*name).to_owned()).collect(),
            ..Said::default()
        }
    }

    fn record(id: &str, title: &str, author: &str) -> BookRecord {
        BookRecord {
            id: id.to_owned(),
            title: Some(title.to_owned()),
            authors: vec![Contributor {
                name: author.to_owned(),
                ..Contributor::default()
            }],
            identifiers: vec![number("shelf", id)],
            ..BookRecord::default()
        }
    }

    fn number(kind: &str, value: &str) -> BookIdentifier {
        BookIdentifier {
            kind: kind.to_owned(),
            value: value.to_owned(),
            level: Level::Edition,
        }
    }

    fn told(picked: Picked) -> (bool, Vec<String>) {
        match picked {
            Picked::One(one) => (true, vec![one.id]),
            Picked::Several(several) => (false, several.into_iter().map(|one| one.id).collect()),
            Picked::Nothing => (false, Vec::new()),
        }
    }

    fn sure(id: &str) -> (bool, Vec<String>) {
        (true, vec![id.to_owned()])
    }

    fn asks(ids: &[&str]) -> (bool, Vec<String>) {
        (false, ids.iter().map(|id| (*id).to_owned()).collect())
    }

    #[test]
    fn only_the_same_title_by_the_same_author_is_taken_without_asking() {
        let ours = said("The Lantern Road", &["Ellison, Mara"]);
        let same = record("a", "Lantern Road", "Mara Ellison");
        let namesake = record("b", "The Lantern Road", "Otto Brandt");
        assert_eq!(told(pick(&ours, vec![namesake.clone(), same.clone()])), sure("a"));
        assert_eq!(told(pick(&ours, vec![namesake])), asks(&[]));
        assert_eq!(told(pick(&said("The Lantern Road", &[]), vec![same])), asks(&["a"]));
        let guide = record("c", "The Lantern Road: A Reader's Guide", "Mara Ellison");
        assert_eq!(told(pick(&ours, vec![guide])), asks(&["c"]));
        let poems = record("d", "Selected Poems", "Mara Ellison");
        assert_eq!(
            told(pick(&said("Selected Poems", &["Mara Ellison"]), vec![poems])),
            asks(&["d"])
        );
    }

    #[test]
    fn a_subtitle_the_file_does_not_have_leaves_a_doubt_unless_it_says_nothing() {
        let ours = said("The Lantern Road", &["Mara Ellison"]);
        let with = |subtitle: &str| BookRecord {
            subtitle: Some(subtitle.to_owned()),
            ..record("a", "The Lantern Road", "Mara Ellison")
        };
        assert_eq!(told(pick(&ours, vec![with("A Novel")])), sure("a"));
        assert_eq!(told(pick(&ours, vec![with("The making of the film")])), asks(&["a"]));
        let whole = said("The Lantern Road: The making of the film", &["Mara Ellison"]);
        assert_eq!(told(pick(&whole, vec![with("The making of the film")])), sure("a"));
    }

    #[test]
    fn another_language_or_another_number_in_the_series_is_asked_about() {
        let ours = Said {
            language: Some("en-GB".to_owned()),
            series: Some("The River Gate".to_owned()),
            number: Some(3.0),
            ..said("The Lantern Road", &["Mara Ellison"])
        };
        let in_language = |language: &str| BookRecord {
            language: Some(language.to_owned()),
            ..record("a", "The Lantern Road", "Mara Ellison")
        };
        let numbered = |number: &str| BookRecord {
            series: vec![SeriesPlace {
                name: "River Gate".to_owned(),
                number: Some(number.to_owned()),
                ..SeriesPlace::default()
            }],
            ..record("a", "The Lantern Road", "Mara Ellison")
        };
        assert_eq!(told(pick(&ours, vec![in_language("en")])), sure("a"));
        assert_eq!(told(pick(&ours, vec![in_language("de")])), asks(&["a"]));
        assert_eq!(told(pick(&ours, vec![numbered("3")])), sure("a"));
        assert_eq!(told(pick(&ours, vec![numbered("4")])), asks(&["a"]));
    }

    #[test]
    fn two_that_fit_are_one_only_when_they_share_a_number_and_their_order_changes_nothing() {
        let ours = Said {
            published: Some("1922-05-01".to_owned()),
            ..said("The Lantern Road", &["Mara Ellison"])
        };
        let one = record("a", "The Lantern Road", "Mara Ellison");
        let mut other = record("b", "The Lantern Road", "Mara Ellison");
        for order in [[one.clone(), other.clone()], [other.clone(), one.clone()]] {
            assert_eq!(told(pick(&ours, order.to_vec())), asks(&["a", "b"]));
        }
        other.published = Some("1922".to_owned());
        other.identifiers.push(number("shelf", "a"));
        for order in [[one.clone(), other.clone()], [other, one]] {
            assert_eq!(told(pick(&ours, order.to_vec())), sure("b"));
        }
    }

    #[test]
    fn a_slip_in_one_word_is_asked_about_but_the_next_volume_is_another_book() {
        let by_mara = |title: &str| record("a", title, "Mara Ellison");
        let asked = |ours: &str, theirs: &str| told(pick(&said(ours, &["Mara Ellison"]), vec![by_mara(theirs)]));
        assert_eq!(asked("The Lantren Road", "The Lantern Road"), asks(&["a"]));
        assert_eq!(asked("The Lantern Rod", "The Lantern Road"), asks(&[]));
        assert_eq!(
            asked("The Lantern Road, Part II", "The Lantern Road, Part III"),
            asks(&[])
        );
        assert_eq!(asked("Lantern Road 1922", "Lantern Road 1923"), asks(&[]));
        assert_eq!(asked("The Lantren Rode", "The Lantern Road"), asks(&[]));
        let namesake = record("a", "The Lantern Road", "Otto Brandt");
        assert_eq!(
            told(pick(&said("The Lantren Road", &["Mara Ellison"]), vec![namesake])),
            asks(&[])
        );
    }

    #[test]
    fn a_number_from_the_file_is_checked_against_what_the_file_says() {
        let isbn = Identifier {
            kind: ISBN.to_owned(),
            value: "0-306-40615-2".to_owned(),
        };
        let numbered = |title: &str, author: &str| BookRecord {
            identifiers: vec![number(ISBN, "9780306406157")],
            ..record("a", title, author)
        };
        let ours = said("The Lantern Road", &["Mara Ellison"]);
        let read = |ours: &Said, record: BookRecord| told(read(ours, &isbn, false, vec![record]));
        assert_eq!(read(&ours, numbered("Lantern Road", "M. Ellison")), sure("a"));
        assert_eq!(read(&ours, numbered("The Lantren Road", "Mara Ellison")), sure("a"));
        assert_eq!(read(&ours, numbered("The Salt Door", "Mara Ellison")), asks(&["a"]));
        assert_eq!(read(&ours, numbered("The Lantern Road", "Otto Brandt")), asks(&["a"]));
        assert_eq!(read(&ours, numbered("Cooking for Two", "Otto Brandt")), asks(&["a"]));
        let nameless = Said {
            named_after_file: true,
            ..said("scan_0017", &[])
        };
        assert_eq!(read(&nameless, numbered("The Lantern Road", "Mara Ellison")), sure("a"));
        let unasked = record("b", "The Lantern Road", "Mara Ellison");
        assert_eq!(read(&ours, unasked), asks(&[]));
    }

    #[test]
    fn a_number_an_ai_names_is_held_to_what_the_file_says() {
        let isbn = Identifier {
            kind: ISBN.to_owned(),
            value: "9780306406157".to_owned(),
        };
        let numbered = |title: &str, author: &str| BookRecord {
            identifiers: vec![number(ISBN, "0-306-40615-2")],
            ..record("a", title, author)
        };
        let ours = said("The Lantern Road", &["Mara Ellison"]);
        let nameless = Said {
            named_after_file: true,
            ..said("scan_0017", &[])
        };
        let judge = |ours: &Said, record: BookRecord| told(advised(ours, &isbn, vec![record]));
        assert_eq!(judge(&ours, numbered("Lantern Road", "Ellison, Mara")), sure("a"));
        assert_eq!(judge(&ours, numbered("The Salt Door", "Mara Ellison")), asks(&["a"]));
        assert_eq!(judge(&ours, numbered("The Lantern Road", "Otto Brandt")), asks(&[]));
        assert_eq!(judge(&ours, numbered("Cooking for Two", "Otto Brandt")), asks(&[]));
        assert_eq!(
            judge(&nameless, numbered("The Lantern Road", "Mara Ellison")),
            asks(&["a"])
        );
        let unnumbered = record("a", "The Lantern Road", "Mara Ellison");
        assert_eq!(judge(&ours, unnumbered), asks(&[]));
    }
}
