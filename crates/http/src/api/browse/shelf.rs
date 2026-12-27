use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::recordings::Recordings as _;
use wordperch_library_api::shelves::Shelves as _;

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use wordperch_core::utf16;
use wordperch_library_api::catalog::query::{BY_LETTER, Book, Key, Query, View};
use wordperch_library_api::catalog::states::BookState;
use wordperch_library_api::catalog::sync::Arriving;
use wordperch_library_api::shelves;
use wordperch_store::{Error, now};

use super::super::catalog::Reader;
use super::ask::LISTENING;
use super::cursor::Cursor;
use super::{Ask, ShelfBook, add_own_facts, shelf_book};
use crate::Services;

pub(in crate::api) const DEFAULT_WPM: i64 = 250;

#[derive(Debug, Serialize)]
pub(super) struct Counts {
    pub(super) all: i64,
    pub(super) reading: i64,
    pub(super) unread: i64,
    pub(super) finished: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) listening: Option<i64>,
}

#[derive(Debug, Serialize)]
pub(super) struct LetterAt {
    letter: char,
    at: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Shelf {
    pub(super) libraries: Vec<String>,
    pub(super) books: Vec<ShelfBook>,
    pub(super) next_cursor: Option<String>,
    pub(super) total: Option<i64>,
    pub(super) counts: Option<Counts>,
    pub(super) syncing: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) arriving: Option<Arriving>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) arriving_from: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) silent_for_a_while: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) letters: Option<Vec<LetterAt>>,
}

pub(super) fn names(libraries: &[(String, String)]) -> Vec<String> {
    let mut names: Vec<String> = libraries.iter().map(|(_, n)| n.clone()).collect();
    names.sort_by(|a, b| utf16::compare(a, b));
    names
}

pub(super) fn split(states: &HashMap<String, BookState>) -> (Vec<String>, Vec<String>) {
    let of = |status: &str| {
        states
            .iter()
            .filter(|(_, s)| s.status == status)
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>()
    };
    (of("reading"), of("finished"))
}

#[derive(Clone, Copy)]
pub(super) struct Shelving<'a> {
    pub(super) view: &'a View,
    pub(super) libraries: &'a [(String, String)],
    pub(super) ask: &'a Ask,
}

#[derive(Clone, Copy)]
pub(super) struct Owner<'a> {
    pub(super) principal: &'a str,
    pub(super) connection: &'a str,
}

#[derive(Clone, Copy)]
pub(super) struct Lists<'a> {
    pub(super) reading: &'a [String],
    pub(super) finished: &'a [String],
    pub(super) recorded: &'a [String],
}

#[derive(Clone, Copy)]
struct Paging<'a> {
    principal: &'a str,
    wanted: &'a str,
    at: Option<&'a Cursor>,
    total: i64,
    size: i64,
    start: i64,
}

struct Found {
    books: Vec<Book>,
    next: Option<Cursor>,
    letters: Option<Vec<LetterAt>>,
}

impl From<(Vec<Book>, Option<Cursor>)> for Found {
    fn from((books, next): (Vec<Book>, Option<Cursor>)) -> Self {
        Self {
            books,
            next,
            letters: None,
        }
    }
}

fn asked<S: Services>(db: &Connection, ask: &Ask) -> rusqlite::Result<Query> {
    let speed = ask.wpm.unwrap_or(DEFAULT_WPM);
    let genres = match &ask.genre {
        Some(genre) => Some(S::LibraryCatalogQuery::genre_spellings(db, genre)?),
        None => None,
    };
    Ok(Query {
        genres,
        least_words: ask.minutes.least.map(|minutes| minutes * speed),
        most_words: ask.minutes.most.map(|minutes| minutes * speed),
        text: Some(ask.query.clone()),
        author: ask.author.clone(),
        series: ask.series.clone(),
        sort: ask.sort.clone(),
        ..Query::default()
    })
}

impl Counts {
    fn of(&self, wanted: &str) -> i64 {
        match wanted {
            "reading" => self.reading,
            "finished" => self.finished,
            "unread" => self.unread,
            LISTENING => self.listening.unwrap_or(0),
            _ => self.all,
        }
    }
}

fn counted<S: Services>(
    db: &Connection,
    view: &View,
    base: &Query,
    lists: Lists<'_>,
) -> wordperch_store::Result<Counts> {
    let groups = [lists.reading, lists.finished, lists.recorded];
    let asked = if lists.recorded.is_empty() {
        groups.get(..2).unwrap_or(&groups)
    } else {
        &groups
    };
    let n = S::LibraryCatalogQuery::view_counts(view, db, base, asked)?;
    let recorded = n.get(3).copied().unwrap_or(0);
    let &[all, reading, finished, ..] = n.as_slice() else {
        return Err(Error::Internal(
            "the catalog counted fewer groups than it was asked for",
        ));
    };
    Ok(Counts {
        all,
        reading,
        unread: (all - reading - finished).max(0),
        finished,
        listening: Some(recorded).filter(|recorded| *recorded > 0),
    })
}

pub(super) fn shelf_page<S: Services>(
    db: &Connection,
    reader: &Reader,
    shelving: Shelving<'_>,
    at: Option<&Cursor>,
    size: i64,
) -> wordperch_store::Result<(Shelf, Option<Cursor>)> {
    let Shelving { view, libraries, ask } = shelving;
    if !super::super::prepare::still::<S>(db, reader)? {
        return Err(Error::Failure("sign_in_required"));
    }
    let (grant, connection) = (&reader.grant, reader.connection.as_str());
    let states = S::LibraryCatalogStates::reading_states(db, &grant.id, view.limit())?;
    let (reading, finished) = split(&states);
    let recorded = S::LibraryRecordings::recorded(db, view)?;
    let lists = Lists {
        reading: &reading,
        finished: &finished,
        recorded: &recorded,
    };
    let owner = Owner {
        principal: &grant.id,
        connection,
    };
    let asked = asked::<S>(db, ask)?;
    let base = match &ask.shelf {
        Some(id) => shelf_query::<S>(db, owner, id, asked, lists, ask.wpm)?,
        None => asked,
    };
    let by_letter = at.map_or_else(|| ask.by_letter(), |at| at.by_letter);
    let base = if by_letter {
        Query {
            sort: BY_LETTER.into(),
            ..base
        }
    } else {
        base
    };
    let wanted = if ask.shelf.is_some() {
        "all"
    } else {
        ask.status.as_str()
    };
    let counts = if at.is_some() {
        None
    } else {
        Some(counted::<S>(db, view, &base, lists)?)
    };
    let total = at.map_or_else(|| counts.as_ref().map_or(0, |counts| counts.of(wanted)), |a| a.total);
    let start = ask.at.unwrap_or(0);
    let paging = Paging {
        principal: &grant.id,
        wanted,
        at,
        total,
        size,
        start,
    };
    let Found {
        books: rows,
        next,
        letters,
    } = rows::<S>(db, view, &states, base, paging, lists)?;
    let mut books: Vec<ShelfBook> = rows
        .iter()
        .map(|b| shelf_book(b, libraries, states.get(&b.id)))
        .collect();
    add_own_facts::<S>(db, view, &grant.id, &mut books)?;
    let shelf = Shelf {
        libraries: names(libraries),
        books,
        next_cursor: None,
        total: Some(total),
        counts,
        syncing: None,
        arriving: None,
        arriving_from: Vec::new(),
        silent_for_a_while: false,
        letters: letters.filter(|_| ask.letters && at.is_none() && start == 0),
    };
    Ok((shelf, next))
}

fn rows<S: Services>(
    db: &Connection,
    view: &View,
    states: &HashMap<String, BookState>,
    base: Query,
    paging: Paging<'_>,
    lists: Lists<'_>,
) -> rusqlite::Result<Found> {
    let Paging {
        wanted,
        at,
        total,
        size,
        start,
        ..
    } = paging;
    let Lists {
        reading,
        finished,
        recorded,
    } = lists;
    let take = usize::try_from(size).unwrap_or(30);
    if wanted == "reading" && !matches!(base.sort.as_str(), "length" | BY_LETTER) {
        let query = Query {
            only: Some(reading.to_vec()),
            limit: 1000,
            ..base
        };
        return Ok(reading_rows::<S>(db, view, states, &query, paging)?.into());
    }
    let query = match wanted {
        "reading" => Query {
            only: Some(reading.to_vec()),
            ..base
        },
        "finished" => Query {
            only: Some(finished.to_vec()),
            ..base
        },
        LISTENING => Query {
            only: Some(recorded.to_vec()),
            ..base
        },
        "unread" => Query {
            except: Some([reading, finished].concat()),
            ..base
        },
        _ => base,
    };
    if query.sort == "opened" {
        return Ok(opened_rows::<S>(db, view, query, paging)?.into());
    }
    let by_letter = query.sort == BY_LETTER;
    let found = S::LibraryCatalogQuery::view_books(
        view,
        db,
        &Query {
            after: at.and_then(|a| a.after.clone()),
            limit: size + 1,
            offset: start,
            ..query
        },
    )?;
    let more = found.rows.len() > take;
    let next = more.then(|| Cursor {
        page: at.map_or(1, |a| a.page) + 1,
        total,
        after: found.keys.get(take - 1).cloned(),
        by_letter,
    });
    let letters = found.letters.into_iter().map(|(letter, at)| LetterAt { letter, at });
    Ok(Found {
        letters: by_letter.then(|| letters.collect()),
        books: found.rows.into_iter().take(take).collect(),
        next,
    })
}

fn reading_rows<S: Services>(
    db: &Connection,
    view: &View,
    states: &HashMap<String, BookState>,
    query: &Query,
    paging: Paging<'_>,
) -> rusqlite::Result<(Vec<Book>, Option<Cursor>)> {
    let Paging { at, total, size, .. } = paging;
    let take = usize::try_from(size).unwrap_or(30);
    let recency = |b: &Book| states.get(&b.id).map_or(0, |s| s.recency);
    let left = match at.and_then(|a| a.after.as_deref()) {
        Some([Key::Int(last), place @ ..]) => {
            let tied = Query {
                after: Some(place.to_vec()),
                ..query.clone()
            };
            let behind: HashSet<String> = S::LibraryCatalogQuery::view_books(view, db, &tied)?
                .rows
                .into_iter()
                .map(|b| b.id)
                .collect();
            Some((*last, behind))
        }
        _ => None,
    };
    let found = S::LibraryCatalogQuery::view_books(view, db, query)?;
    let mut all: Vec<(Book, Vec<Key>)> = found.rows.into_iter().zip(found.keys).collect();
    all.sort_by_key(|(b, _)| std::cmp::Reverse(recency(b)));
    if let Some((last, behind)) = left {
        all.retain(|(b, _)| recency(b) < last || (recency(b) == last && behind.contains(&b.id)));
    }
    let more = all.len() > take;
    all.truncate(take);
    let next = all.last().filter(|_| more).map(|(book, place)| Cursor {
        page: at.map_or(1, |a| a.page) + 1,
        total,
        after: Some(
            std::iter::once(Key::Int(recency(book)))
                .chain(place.iter().cloned())
                .collect(),
        ),
        by_letter: false,
    });
    Ok((all.into_iter().map(|(b, _)| b).collect(), next))
}

fn opened_rows<S: Services>(
    db: &Connection,
    view: &View,
    query: Query,
    paging: Paging<'_>,
) -> rusqlite::Result<(Vec<Book>, Option<Cursor>)> {
    let Paging { at, total, size, .. } = paging;
    let take = usize::try_from(size).unwrap_or(30);
    let opened = S::LibraryCatalogStates::opened(db, paging.principal, view.limit())?;
    let after = at.and_then(|at| at.after.as_deref());
    let left: Vec<&(String, i64)> = match after {
        None => opened.iter().collect(),
        Some([Key::Int(last), Key::Text(book)]) => opened
            .iter()
            .filter(|(id, at)| (std::cmp::Reverse(*at), id) > (std::cmp::Reverse(*last), book))
            .collect(),
        Some(_) => Vec::new(),
    };
    let ids: HashSet<&String> = query.only.iter().flatten().collect();
    let within = |id: &String| query.only.is_none() || ids.contains(id);
    let asked = Query {
        only: Some(left.iter().map(|(id, _)| id).filter(|id| within(id)).cloned().collect()),
        limit: i64::try_from(left.len()).unwrap_or(i64::MAX),
        sort: "added".into(),
        ..query.clone()
    };
    let mut found: HashMap<String, Book> = S::LibraryCatalogQuery::view_books(view, db, &asked)?
        .rows
        .into_iter()
        .map(|book| (book.id.clone(), book))
        .collect();
    let mut rows: Vec<(Book, Vec<Key>)> = left
        .into_iter()
        .filter_map(|(id, at)| Some((found.remove(id)?, vec![Key::Int(*at), Key::Text(id.clone())])))
        .collect();
    if rows.len() <= take {
        let never = Query {
            except: Some(union(
                query.except.clone().unwrap_or_default(),
                opened.into_iter().map(|(id, _)| id).collect(),
            )),
            after: after.filter(|after| after.len() > 2).map(<[Key]>::to_vec),
            limit: size + 1,
            sort: "added".into(),
            ..query
        };
        let found = S::LibraryCatalogQuery::view_books(view, db, &never)?;
        rows.extend(found.rows.into_iter().zip(found.keys));
    }
    let more = rows.len() > take;
    rows.truncate(take);
    let next = rows.last().filter(|_| more).map(|(_, place)| Cursor {
        page: at.map_or(1, |at| at.page) + 1,
        total,
        after: Some(place.clone()),
        by_letter: false,
    });
    Ok((rows.into_iter().map(|(book, _)| book).collect(), next))
}

pub(super) fn shelf_query<S: Services>(
    db: &Connection,
    owner: Owner<'_>,
    id: &str,
    query: Query,
    lists: Lists<'_>,
    wpm: Option<i64>,
) -> wordperch_store::Result<Query> {
    let shelf = S::LibraryShelves::get(db, owner.principal, owner.connection, id)?;
    let sort = if query.sort == "shelf" {
        if shelf.sort == "manual" {
            "shelf".to_owned()
        } else {
            shelf.sort.clone()
        }
    } else {
        query.sort.clone()
    };
    if !shelf.smart() {
        return Ok(Query {
            only: Some(S::LibraryShelves::books(db, id)?),
            collection: Some(id.to_owned()),
            sort,
            ..query
        });
    }
    let rules = shelf.rules.clone().unwrap_or_default();
    Ok(rules_query::<S>(&rules, owner, Query { sort, ..query }, lists, wpm))
}

pub(super) fn rules_query<S: Services>(
    rules: &shelves::Rules,
    owner: Owner<'_>,
    query: Query,
    lists: Lists<'_>,
    wpm: Option<i64>,
) -> Query {
    let Owner { principal, connection } = owner;
    let Lists { reading, finished, .. } = lists;
    let states: HashSet<&str> = rules.states.iter().map(String::as_str).collect();
    let (mut only, mut except) = (None, None);
    if !states.is_empty() && states.len() < 3 {
        let pick = |state: &str, books: &[String]| {
            if states.contains(state) {
                books.to_vec()
            } else {
                Vec::new()
            }
        };
        if states.contains("unread") {
            let skip_reading = if states.contains("reading") {
                Vec::new()
            } else {
                reading.to_vec()
            };
            let skip_finished = if states.contains("finished") {
                Vec::new()
            } else {
                finished.to_vec()
            };
            except = Some(union(skip_reading, skip_finished));
        } else {
            only = Some(union(pick("reading", reading), pick("finished", finished)));
        }
    }
    let speed = wpm.filter(|w| (60..=2400).contains(w)).unwrap_or(DEFAULT_WPM);
    Query {
        only,
        except,
        rules: Some(S::LibraryCatalogQuery::rule_condition(
            rules,
            connection,
            principal,
            speed,
            now().div_euclid(86_400),
        )),
        ..query
    }
}

pub(super) fn union(mut a: Vec<String>, b: Vec<String>) -> Vec<String> {
    for id in b {
        if !a.contains(&id) {
            a.push(id);
        }
    }
    a
}
