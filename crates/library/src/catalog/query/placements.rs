use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rusqlite::{Connection, Row};
use wordperch_core::names::{self, Filed};
use wordperch_library_api::catalog::query::scoped;

use crate::catalog::spot::{Spot, in_a_series};

use super::{Book, Group, Page, Placed, Series, View, view_visible};

pub(super) type Place = (String, String);

struct Member {
    row: i64,
    book: String,
    title: String,
    number: Option<f64>,
    position: i64,
    year: Option<i32>,
    own: Place,
    chosen: Option<Place>,
    settled: Option<Held>,
}

#[derive(Default)]
struct Held {
    name: String,
    sort_name: String,
    author: Option<String>,
    expected: Option<i32>,
    members: Vec<Member>,
}

impl Held {
    fn read(row: &Row<'_>, at: usize) -> rusqlite::Result<Self> {
        Ok(Self {
            name: row.get(at)?,
            sort_name: row.get(at + 1)?,
            author: row.get(at + 2)?,
            expected: row.get(at + 3)?,
            members: Vec::new(),
        })
    }

    fn books(&self) -> i64 {
        let distinct: HashSet<&str> = self.members.iter().map(|member| member.book.as_str()).collect();
        i64::try_from(distinct.len()).unwrap_or(i64::MAX)
    }

    fn places(&self) -> HashMap<&str, usize> {
        let members = self.members.iter().enumerate().rev();
        members.map(|(at, member)| (member.book.as_str(), at)).collect()
    }

    fn in_order(&mut self) {
        in_a_series(&mut self.members, |member| Spot {
            from: [&member.own.0, &member.own.1],
            number: member.number,
            title: &member.title,
            position: member.position,
            book: &member.book,
        });
    }
}

#[derive(Default)]
pub(crate) struct Placements {
    held: BTreeMap<Place, Held>,
    places: HashMap<i64, Place>,
}

pub(crate) fn placements(this: &View, db: &Connection) -> rusqlite::Result<Placements> {
    let sql = format!(
        "WITH near(source, series) AS (
             SELECT connection_id, upstream_series FROM shown_series
             UNION SELECT c.connection_id, c.upstream_series FROM shown_series p CROSS JOIN library_copy c ON c.id=p.copy_id
         )
         SELECT b.rowid, b.book_id, b.number, b.position, b.release_year, b.connection_id, b.upstream_series,
             p.connection_id, p.upstream_series, s.name, s.sort_name, s.author, s.total_count,
             t.name, t.sort_name, t.author, t.total_count, b.title
         FROM near CROSS JOIN catalog_series s ON s.connection_id=near.source AND s.upstream_id=near.series
         CROSS JOIN catalog_book b ON b.connection_id=s.connection_id AND b.upstream_series=s.upstream_id
         LEFT JOIN shown_series p ON p.copy_id=b.copy_id
         LEFT JOIN catalog_series t ON t.connection_id=p.connection_id AND t.upstream_id=p.upstream_series
             AND EXISTS (SELECT 1 FROM own_detail o WHERE o.copy_id=b.copy_id AND o.field='series')
         WHERE {}",
        view_visible(this)
    );
    let mut found: BTreeMap<Place, Held> = BTreeMap::new();
    let mut statement = db.prepare_cached(&sql)?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let own: Place = (row.get(5)?, row.get(6)?);
        let chosen: Option<Place> = row.get::<_, Option<String>>(7)?.zip(row.get::<_, Option<String>>(8)?);
        if !found.contains_key(&own) {
            found.insert(own.clone(), Held::read(row, 9)?);
        }
        let member = Member {
            row: row.get(0)?,
            book: row.get(1)?,
            title: row.get(17)?,
            number: row.get(2)?,
            position: row.get(3)?,
            year: row.get(4)?,
            chosen: chosen.filter(|chosen| *chosen != own),
            own: own.clone(),
            settled: row
                .get::<_, Option<String>>(13)?
                .map(|_| Held::read(row, 13))
                .transpose()?,
        };
        if let Some(held) = found.get_mut(&own) {
            held.members.push(member);
        }
    }
    Ok(moved(found))
}

fn moved(mut found: BTreeMap<Place, Held>) -> Placements {
    let settled: Vec<(Place, Held)> = found
        .values_mut()
        .flat_map(|held| &mut held.members)
        .filter_map(|member| member.chosen.clone().zip(member.settled.take()))
        .collect();
    let mut open: HashSet<Place> = found
        .iter()
        .filter(|(_, held)| held.members.iter().any(|member| member.chosen.is_none()))
        .map(|(place, _)| place.clone())
        .collect();
    for (place, held) in settled {
        open.insert(place.clone());
        found.entry(place).or_insert(held);
    }
    let mut placements = Placements::default();
    let mut touched: BTreeSet<Place> = BTreeSet::new();
    let mut moving: Vec<(Place, Member)> = Vec::new();
    for held in found.values_mut() {
        let (leaving, staying) = std::mem::take(&mut held.members)
            .into_iter()
            .partition(|member| member.chosen.as_ref().is_some_and(|chosen| open.contains(chosen)));
        held.members = staying;
        for mut member in leaving {
            if let Some(place) = member.chosen.take() {
                moving.push((place, member));
            }
        }
    }
    for (place, member) in moving {
        touched.insert(member.own.clone());
        touched.insert(place.clone());
        placements.places.insert(member.row, place.clone());
        if let Some(held) = found.get_mut(&place) {
            held.members.push(member);
        }
    }
    found.retain(|place, _| touched.contains(place));
    for held in found.values_mut() {
        held.in_order();
    }
    placements.held = found;
    placements
}

impl Placements {
    pub(super) fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    pub(super) fn rows(&self, place: &Place) -> Option<Vec<i64>> {
        let held = self.held.get(place)?;
        Some(held.members.iter().map(|member| member.row).collect())
    }

    pub(super) fn moved(&self, row: i64) -> bool {
        self.places.contains_key(&row)
    }

    pub(super) fn series_at(&self, row: i64, own: &Place, books: i64) -> Option<Place> {
        let place = self.places.get(&row).unwrap_or(own);
        let books = self.held.get(place).map_or(books, Held::books);
        (books > 1).then(|| place.clone())
    }

    pub(super) fn series_of(&self, row: i64) -> Option<String> {
        self.places.get(&row).map(|(source, series)| scoped(source, series))
    }

    pub(super) fn show(&self, row: i64, own: &Place, book: &mut Book) {
        let place = self.places.get(&row).unwrap_or(own);
        let Some(held) = self.held.get(place) else { return };
        book.upstream_series = scoped(&place.0, &place.1);
        book.series_books = held.books();
        book.series_name = (book.series_books > 1).then(|| held.name.clone());
    }

    pub(super) fn arrange_each(&self, rows: &mut [Book]) {
        for (place, held) in &self.held {
            let id = scoped(&place.0, &place.1);
            let at = held.places();
            rows.chunk_by_mut(|a, b| a.upstream_series == b.upstream_series)
                .filter(|run| run.first().is_some_and(|book| book.upstream_series == id))
                .for_each(|run| run.sort_by_key(|book| at.get(book.id.as_str()).copied()));
        }
    }

    pub(super) fn arrange(&self, place: &Place, page: &mut Page) {
        let Some(held) = self.held.get(place) else { return };
        let at = held.places();
        page.rows.sort_by_key(|book| at.get(book.id.as_str()).copied());
    }

    pub(super) fn series(&self, series: &mut Vec<(Filed, Series)>, matched: Option<&HashSet<i64>>) {
        let changed: HashSet<String> = self.held.keys().map(|place| scoped(&place.0, &place.1)).collect();
        series.retain(|(_, known)| !changed.contains(&known.id));
        for ((source, id), held) in &self.held {
            let found = matched.is_none_or(|rows| held.members.iter().any(|member| rows.contains(&member.row)));
            if held.books() < 2 || !found {
                continue;
            }
            let filed = names::filed_as(names::fold(&held.sort_name));
            let years = || held.members.iter().filter_map(|member| member.year);
            let shown = Series {
                id: scoped(source, id),
                name: held.name.clone(),
                books: held.books(),
                author: held.author.clone(),
                first_year: years().min(),
                last_year: years().max(),
                first_book: held.members.first().map(|member| member.book.clone()),
                letter: filed.letter,
            };
            series.push((filed, shown));
        }
    }

    pub(super) fn groups(&self, groups: &mut Vec<Group>, wanted: Option<&HashSet<Place>>) {
        let changed: HashSet<String> = self.held.keys().map(|place| scoped(&place.0, &place.1)).collect();
        groups.retain(|group| !changed.contains(&group.id));
        for (place, held) in &self.held {
            if held.books() < 2 || wanted.is_some_and(|wanted| !wanted.contains(place)) {
                continue;
            }
            let mut books: Vec<Placed> = held
                .members
                .iter()
                .map(|member| Placed {
                    id: member.book.clone(),
                    number: member.number,
                })
                .collect();
            let mut seen = HashSet::new();
            books.retain(|book| seen.insert(book.id.clone()));
            groups.push(Group {
                id: scoped(&place.0, &place.1),
                books,
                expected: held.expected,
            });
        }
    }

    pub(crate) fn books(&self) -> impl Iterator<Item = (String, Vec<&str>)> {
        self.held.iter().map(|(place, held)| {
            let books = if held.books() > 1 {
                held.members.iter().map(|member| member.book.as_str()).collect()
            } else {
                Vec::new()
            };
            (scoped(&place.0, &place.1), books)
        })
    }
}
