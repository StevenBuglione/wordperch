use std::collections::{BTreeMap, HashMap, HashSet};

use wordperch_creations_api::run::Change;
use wordperch_helpers_api::{Allowed, Helpers as _, Outcome, Settle, Settled, Shelved};
use wordperch_library_api::shelves::{BooksChange, MAX_BOOKS, Shelves as _};
use wordperch_store::{Connection, Result};

use crate::Services;

type Books = BTreeMap<String, Vec<String>>;

const AT_ONCE: usize = 500;

fn only_new<S: Services>(db: &Connection, outcome: &mut Outcome) -> Result<Books> {
    let mut new = Books::new();
    let Outcome::Ran(changes) = outcome else {
        return Ok(new);
    };
    let mut held: HashMap<String, HashSet<String>> = HashMap::new();
    let mut kept = Vec::with_capacity(changes.len());
    for change in changes.drain(..) {
        if let Change::Shelve { shelf, book } = &change {
            if !held.contains_key(shelf) {
                let books = S::LibraryShelves::books(db, shelf)?;
                held.insert(shelf.clone(), books.into_iter().collect());
            }
            let books = held.entry(shelf.clone()).or_default();
            if books.len() >= MAX_BOOKS || !books.insert(book.clone()) {
                continue;
            }
            new.entry(shelf.clone()).or_default().push(book.clone());
        }
        kept.push(change);
    }
    *changes = kept;
    Ok(new)
}

fn change<S: Services>(
    db: &Connection,
    principal: &str,
    books: &Books,
    now: i64,
    how: impl Fn(Vec<String>) -> BooksChange,
) -> Result<()> {
    for (shelf, books) in books {
        for some in books.chunks(AT_ONCE) {
            S::LibraryShelves::change_books(db, principal, shelf, &how(some.to_vec()), now)?;
        }
    }
    Ok(())
}

pub(super) fn settle<S: Services>(db: &Connection, mut settle: Settle<'_>) -> Result<Allowed<Settled>> {
    let new = only_new::<S>(db, &mut settle.outcome)?;
    let settled = S::Helpers::settle(db, &settle)?;
    if matches!(settled, Ok(Settled::Now { .. })) {
        change::<S>(db, settle.principal, &new, settle.now, |add| BooksChange {
            add,
            remove: Vec::new(),
        })?;
    }
    Ok(settled)
}

pub(super) fn take_out<S: Services>(db: &Connection, principal: &str, shelved: Vec<Shelved>, now: i64) -> Result<()> {
    let mut books = Books::new();
    for one in shelved {
        books.entry(one.shelf).or_default().push(one.book);
    }
    change::<S>(db, principal, &books, now, |remove| BooksChange {
        add: Vec::new(),
        remove,
    })
}
