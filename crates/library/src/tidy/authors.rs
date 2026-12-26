use std::collections::{BTreeMap, BTreeSet, HashMap};

use rusqlite::Connection;
use wordperch_core::names::filed;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::tidy::{About, Certainty, MOST_COVERS, Place, Reason, Recorded, Side, Suggestion};
use wordperch_store::Result;

use super::decisions::credited;
use super::{Apart, are_apart, suggestion};
use crate::catalog::query::JOINED;
use crate::fitting::{INITIAL, MIDDLE_LEFT_OUT, Spelled, TURNED_AROUND, shared};

struct Written {
    copy: String,
    own: Place,
    name: String,
    book: String,
    title: String,
    library: String,
}

#[derive(Debug)]
pub(super) struct Shelved {
    pub(super) side: Side,
    pub(super) libraries: BTreeSet<Place>,
}

fn written(db: &Connection, view: &View) -> rusqlite::Result<Vec<Written>> {
    db.prepare_cached(&format!(
        "SELECT b.copy_id,w.connection_id,w.person_id,w.name,b.book_id,b.title,
            CAST(s.library_id AS TEXT) {JOINED} JOIN catalog_writer w
            ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series
            AND w.upstream_chapter=b.upstream_chapter
         WHERE {} ORDER BY b.book_id,b.copy_id",
        shared(view)
    ))?
    .query_map([], |r| {
        Ok(Written {
            copy: r.get(0)?,
            own: Place {
                connection: r.get(1)?,
                id: r.get(2)?,
            },
            name: r.get(3)?,
            book: r.get(4)?,
            title: r.get(5)?,
            library: r.get(6)?,
        })
    })?
    .collect()
}

fn side(place: &Place, name: &str, books: &BTreeMap<&str, &str>) -> Side {
    Side {
        name: name.to_owned(),
        place: place.clone(),
        books: books.len(),
        covers: books.keys().take(MOST_COVERS).map(|id| (*id).to_owned()).collect(),
        titles: books
            .values()
            .take(MOST_COVERS)
            .map(|title| (*title).to_owned())
            .collect(),
    }
}

pub(super) fn shelved(db: &Connection, view: &View) -> Result<Vec<Shelved>> {
    let written = written(db, view)?;
    let credited = credited(db)?;
    let names: HashMap<&Place, &str> = written.iter().map(|one| (&one.own, one.name.as_str())).collect();
    let mut found: BTreeMap<&Place, (BTreeMap<&str, &str>, BTreeSet<Place>)> = BTreeMap::new();
    for one in &written {
        let elsewhere = credited.get(&(one.copy.clone(), one.own.id.clone()));
        let place = elsewhere.filter(|place| names.contains_key(place)).unwrap_or(&one.own);
        let (books, libraries) = found.entry(place).or_default();
        books.entry(&one.book).or_insert(&one.title);
        libraries.insert(Place {
            connection: one.own.connection.clone(),
            id: one.library.clone(),
        });
    }
    Ok(found
        .into_iter()
        .map(|(place, (books, libraries))| Shelved {
            side: side(place, names.get(place).copied().unwrap_or_default(), &books),
            libraries,
        })
        .collect())
}

pub(super) fn shown(db: &Connection, view: &View) -> Result<Vec<Side>> {
    Ok(shelved(db, view)?.into_iter().map(|author| author.side).collect())
}

pub(super) struct Records<'a>(HashMap<&'a Place, HashMap<&'a str, &'a str>>);

impl<'a> Records<'a> {
    pub(super) fn new(recorded: &'a [Recorded]) -> Self {
        let mut found: HashMap<&Place, HashMap<&str, &str>> = HashMap::new();
        for one in recorded {
            found.entry(&one.place).or_default().insert(&one.source, &one.record);
        }
        Self(found)
    }

    pub(super) fn compare(&self, a: &Place, b: &Place) -> (Vec<&'a str>, bool) {
        let (Some(a), Some(b)) = (self.0.get(a), self.0.get(b)) else {
            return (Vec::new(), false);
        };
        let both = |source: &&'a str| a.get(source).zip(b.get(source));
        let mut same: Vec<&str> = a
            .keys()
            .filter(|source| both(source).is_some_and(|(a, b)| a == b))
            .copied()
            .collect();
        same.sort_unstable();
        let differ = a.keys().any(|source| both(source).is_some_and(|(a, b)| a != b));
        (same, differ)
    }
}

pub(super) fn well_written(name: &str) -> bool {
    !name.contains(',') && name.chars().any(char::is_lowercase)
}

fn accents(name: &str) -> usize {
    name.chars().filter(|c| c.is_alphabetic() && !c.is_ascii()).count()
}

struct Shelf<'a> {
    sides: &'a [Side],
    records: Records<'a>,
    apart: &'a Apart,
}

impl<'a> Shelf<'a> {
    fn may_be_one(&self, a: &Side, b: &Side) -> bool {
        !are_apart(self.apart, &a.place, &b.place) && !self.records.compare(&a.place, &b.place).1
    }

    fn spelled(&self) -> (Vec<&'a Side>, Vec<Suggestion>) {
        let mut groups: BTreeMap<String, Vec<&Side>> = BTreeMap::new();
        for side in self.sides {
            groups.entry(filed(&side.name).key).or_default().push(side);
        }
        let (mut first, mut found) = (Vec::new(), Vec::new());
        for mut group in groups.into_values() {
            group.sort_by_key(|side| std::cmp::Reverse((well_written(&side.name), accents(&side.name), side.books)));
            let Some(best) = group.first().copied() else { continue };
            first.push(best);
            group.retain(|side| side.place == best.place || self.may_be_one(best, side));
            if let Some(one) = spelling(&group) {
                found.push(one);
            }
        }
        (first, found)
    }

    fn close(&self, sides: &[&'a Side]) -> Vec<Suggestion> {
        let pairs = self.pairs(sides);
        let mut fitting: HashMap<&Place, usize> = HashMap::new();
        for (a, b, score) in &pairs {
            if *score < MIDDLE_LEFT_OUT {
                *fitting.entry(&a.place).or_default() += 1;
                *fitting.entry(&b.place).or_default() += 1;
            }
        }
        let only = |side: &Side| fitting.get(&side.place).copied().unwrap_or_default() < 2;
        pairs
            .iter()
            .filter_map(|(a, b, score)| {
                let (same, _) = self.records.compare(&a.place, &b.place);
                let mut why: Vec<Reason> = same.iter().map(|source| Reason::Source((*source).to_owned())).collect();
                let certainty = if !why.is_empty() || *score >= MIDDLE_LEFT_OUT {
                    Certainty::Likely
                } else if only(a) && only(b) {
                    Certainty::Guess
                } else {
                    return None;
                };
                why.extend(match *score {
                    TURNED_AROUND => Some(Reason::Turned),
                    INITIAL.. => Some(Reason::Shortened),
                    _ => None,
                });
                let sides = vec![(*a).clone(), (*b).clone()];
                let stays = |side: &Side| (well_written(&side.name), side.books);
                Some(suggestion(About::Author, certainty, sides, stays, why))
            })
            .collect()
    }

    fn pairs(&self, sides: &[&'a Side]) -> Vec<(&'a Side, &'a Side, u32)> {
        let spelled: Vec<Spelled> = sides.iter().map(|side| Spelled::new(&side.name)).collect();
        let mut near: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (at, (side, spelled)) in sides.iter().zip(&spelled).enumerate() {
            near.entry(format!("surname {}", spelled.parts.surname))
                .or_default()
                .push(at);
            near.entry(format!("words {}", spelled.words.join(" ")))
                .or_default()
                .push(at);
            for (source, record) in self.records.0.get(&side.place).into_iter().flatten() {
                near.entry(format!("record {source} {record}")).or_default().push(at);
            }
        }
        let together: BTreeSet<(usize, usize)> = near
            .values()
            .flat_map(|group| {
                let from = |(at, one): (usize, &usize)| {
                    let one = *one;
                    group
                        .iter()
                        .skip(at + 1)
                        .map(move |other| (one.min(*other), one.max(*other)))
                };
                group.iter().enumerate().flat_map(from).collect::<Vec<_>>()
            })
            .collect();
        together
            .into_iter()
            .filter(|(a, b)| a != b)
            .filter_map(|(a, b)| {
                let score = spelled.get(a)?.compare(spelled.get(b)?);
                Some((*sides.get(a)?, *sides.get(b)?, score))
            })
            .filter(|(a, b, score)| *score >= INITIAL || !self.records.compare(&a.place, &b.place).0.is_empty())
            .filter(|(a, b, _)| self.may_be_one(a, b))
            .collect()
    }
}

fn spelling(group: &[&Side]) -> Option<Suggestion> {
    let first = group.first()?;
    let mut others = group.iter().skip(1).peekable();
    others.peek()?;
    let one_library = |side: &&&Side| side.place.connection == first.place.connection && side.name == first.name;
    if others.clone().any(|side| one_library(&side)) {
        return None;
    }
    let same_name = others.all(|side| side.name == first.name);
    let (certainty, why) = if same_name {
        (Certainty::Likely, Reason::Name)
    } else {
        (Certainty::Spelling, Reason::Spelling)
    };
    let sides = group.iter().map(|side| (*side).clone()).collect();
    Some(suggestion(About::Author, certainty, sides, |_| (true, 0), vec![why]))
}

pub(super) fn suggest(sides: &[Side], recorded: &[Recorded], apart: &Apart) -> Vec<Suggestion> {
    let shelf = Shelf {
        sides,
        records: Records::new(recorded),
        apart,
    };
    let (first, mut found) = shelf.spelled();
    found.extend(shelf.close(&first));
    found
}
