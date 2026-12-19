use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use serde::{Deserialize, Serialize, Serializer};
use wordperch_core::utf16;
use wordperch_store::{Error, Result};

pub const MAX_SHELVES: i64 = 200;
pub const MAX_BOOKS: usize = 5000;
pub const MAX_VALUES: usize = 50;
pub const COLLECTION: &str = "collection";
pub const SMART: &str = "smart";
const FORMATS: [&str; 3] = ["epub", "pdf", "comic"];
const STATES: [&str; 3] = ["unread", "reading", "finished"];
const RATINGS: [&str; 4] = ["loved", "liked", "not", "unrated"];
const SORTS: [&str; 3] = ["added", "title", "author"];

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct JavaDouble(pub f64);

impl Serialize for JavaDouble {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let raw = serde_json::value::RawValue::from_string(wordperch_core::java::double_to_string(self.0))
            .map_err(serde::ser::Error::custom)?;
        raw.serialize(serializer)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Rules {
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub series: Vec<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub formats: Vec<String>,
    #[serde(default)]
    pub states: Vec<String>,
    #[serde(default)]
    pub ratings: Vec<String>,
    #[serde(default)]
    pub added_within_days: Option<i32>,
    #[serde(default)]
    pub min_hours: Option<JavaDouble>,
    #[serde(default)]
    pub max_hours: Option<JavaDouble>,
    #[serde(default)]
    pub libraries: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stored<'a> {
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    authors: &'a [String],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    series: &'a [String],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    genres: &'a [String],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    formats: &'a [String],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    states: &'a [String],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    ratings: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    added_within_days: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_hours: Option<JavaDouble>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_hours: Option<JavaDouble>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    libraries: &'a [String],
}

fn listed(values: &[String]) -> bool {
    let distinct: HashSet<&String> = values.iter().collect();
    values.len() <= MAX_VALUES
        && values.iter().all(|v| !utf16::is_blank(v) && utf16::utf16_len(v) <= 200)
        && distinct.len() == values.len()
}

fn hours(value: Option<JavaDouble>) -> bool {
    value.is_none_or(|JavaDouble(h)| (0.0..=10_000.0).contains(&h))
}

pub fn rules_valid(this: &Rules) -> bool {
    let lists = [
        &this.authors,
        &this.series,
        &this.genres,
        &this.formats,
        &this.states,
        &this.ratings,
        &this.libraries,
    ];
    lists.iter().all(|list| listed(list))
        && this.formats.iter().all(|f| FORMATS.contains(&f.as_str()))
        && this.states.iter().all(|s| STATES.contains(&s.as_str()))
        && this.ratings.iter().all(|r| RATINGS.contains(&r.as_str()))
        && this.added_within_days.is_none_or(|d| (1..=36_500).contains(&d))
        && hours(this.min_hours)
        && hours(this.max_hours)
        && match (this.min_hours, this.max_hours) {
            (Some(JavaDouble(min)), Some(JavaDouble(max))) => min <= max,
            _ => true,
        }
}

pub fn rules_stored(this: &Rules) -> Result<String> {
    serde_json::to_string(&Stored {
        authors: &this.authors,
        series: &this.series,
        genres: &this.genres,
        formats: &this.formats,
        states: &this.states,
        ratings: &this.ratings,
        added_within_days: this.added_within_days,
        min_hours: this.min_hours,
        max_hours: this.max_hours,
        libraries: &this.libraries,
    })
    .map_err(|_| Error::Internal("the shelf's rules could not be written"))
}

pub fn rules_read_stored(text: &str) -> Rules {
    let Ok(serde_json::Value::Object(mut fields)) = serde_json::from_str(text) else {
        return Rules::default();
    };
    let known = [
        "authors",
        "series",
        "genres",
        "formats",
        "states",
        "ratings",
        "addedWithinDays",
        "minHours",
        "maxHours",
        "libraries",
    ];
    fields.retain(|k, _| known.contains(&k.as_str()));
    serde_json::from_value(serde_json::Value::Object(fields)).unwrap_or_default()
}

fn collection() -> String {
    COLLECTION.to_owned()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    #[serde(default = "collection")]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub rules: Option<Rules>,
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub shared: bool,
    #[serde(default)]
    pub home: bool,
}

pub fn input_valid(this: &Input) -> bool {
    let smart = this.kind == SMART;
    let sorted = this
        .sort
        .as_deref()
        .is_none_or(|s| SORTS.contains(&s) || (!smart && s == "manual"));
    (this.kind == COLLECTION || smart)
        && (1..=80).contains(&utf16::utf16_len(utf16::trim(&this.name)))
        && !this.name.chars().any(utf16::is_iso_control)
        && this.description.as_deref().is_none_or(|d| utf16::utf16_len(d) <= 500)
        && sorted
        && smart == this.rules.is_some()
        && this.rules.as_ref().is_none_or(crate::shelves::rules_valid)
        && !(this.shared && smart)
}

fn input_sort(this: &Input) -> &str {
    this.sort
        .as_deref()
        .unwrap_or(if this.kind == SMART { "added" } else { "manual" })
}

fn input_description(this: &Input) -> Option<&str> {
    this.description.as_deref().map(utf16::trim).filter(|d| !d.is_empty())
}

fn input_stored_rules(this: &Input) -> Result<Option<String>> {
    this.rules.as_ref().map(crate::shelves::rules_stored).transpose()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BooksChange {
    #[serde(default)]
    pub add: Vec<String>,
    #[serde(default)]
    pub remove: Vec<String>,
}

impl BooksChange {
    pub fn valid(&self) -> bool {
        (1..=500).contains(&(self.add.len() + self.remove.len()))
            && self
                .add
                .iter()
                .chain(&self.remove)
                .all(|b| !utf16::is_blank(b) && utf16::utf16_len(b) <= 200)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub ids: Vec<String>,
}

impl Order {
    pub fn valid(&self) -> bool {
        (1..=MAX_BOOKS).contains(&self.ids.len())
            && self.set().len() == self.ids.len()
            && self
                .ids
                .iter()
                .all(|id| !utf16::is_blank(id) && utf16::utf16_len(id) <= 200)
    }

    fn set(&self) -> HashSet<&str> {
        self.ids.iter().map(String::as_str).collect()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shelf {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub description: Option<String>,
    pub rules: Option<Rules>,
    pub sort: String,
    pub shared: bool,
    pub home: bool,
    pub books: Option<i64>,
    pub mine: bool,
    pub owner: Option<String>,
    pub holds: Option<bool>,
    pub updated_at: i64,
}

impl Shelf {
    pub fn smart(&self) -> bool {
        self.kind == SMART
    }
}

#[derive(Debug, Clone)]
pub struct Listed {
    pub mine: Vec<Shelf>,
    pub shared: Vec<Shelf>,
}

const COLUMNS: &str = "s.id, s.kind, s.name, s.description, s.rules, s.sort, s.shared, s.home, s.updated_at, s.principal_id, \
    (SELECT count(*) FROM reader_shelf_book b WHERE b.shelf_id = s.id)";

fn shelf(
    r: &Row<'_>,
    viewer: &str,
    owner: Option<String>,
    holding: &HashSet<String>,
    ask: bool,
) -> rusqlite::Result<Shelf> {
    let id: String = r.get(0)?;
    let kind: String = r.get(1)?;
    let mine = r.get::<_, String>(9)? == viewer;
    let rules: Option<String> = r.get(4)?;
    let collection = kind == COLLECTION;
    Ok(Shelf {
        name: r.get(2)?,
        description: r.get(3)?,
        rules: rules.as_deref().map(crate::shelves::rules_read_stored),
        sort: r.get(5)?,
        shared: r.get::<_, i64>(6)? == 1,
        home: mine && r.get::<_, i64>(7)? == 1,
        books: if collection { Some(r.get(10)?) } else { None },
        mine,
        owner,
        holds: (ask && collection).then(|| holding.contains(&id)),
        updated_at: r.get(8)?,
        id,
        kind,
    })
}

pub fn list(db: &Connection, principal: &str, connection: &str, book: Option<&str>) -> rusqlite::Result<Listed> {
    let holding: HashSet<String> = match book {
        Some(book) => db
            .prepare("SELECT shelf_id FROM reader_shelf_book WHERE principal_id=? AND book_id=?")?
            .query_map(params![principal, book], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?,
        None => HashSet::new(),
    };
    let mine = db
        .prepare(&format!(
            "SELECT {COLUMNS} FROM reader_shelf s WHERE s.principal_id=? ORDER BY s.position, s.created_at"
        ))?
        .query_map([principal], |r| shelf(r, principal, None, &holding, book.is_some()))?
        .collect::<rusqlite::Result<_>>()?;
    let shared = db
        .prepare(&format!(
            "SELECT {COLUMNS}, r.name FROM reader_shelf s JOIN library_reader r ON r.id = s.principal_id
             WHERE s.shared = 1 AND s.principal_id <> ? AND r.connection_id = ? AND r.active = 1
             ORDER BY r.name COLLATE NOCASE, s.name COLLATE NOCASE, s.id"
        ))?
        .query_map(params![principal, connection], |r| {
            shelf(r, principal, r.get(11)?, &holding, false)
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Listed { mine, shared })
}

pub fn get(db: &Connection, principal: &str, connection: &str, id: &str) -> Result<Shelf> {
    db.query_row(
        &format!(
            "SELECT {COLUMNS}, r.name FROM reader_shelf s JOIN library_reader r ON r.id = s.principal_id
             WHERE s.id = ? AND (s.principal_id = ? OR (s.shared = 1 AND r.connection_id = ? AND r.active = 1))"
        ),
        params![id, principal, connection],
        |r| {
            let owner: Option<String> = r.get(11)?;
            let theirs = r.get::<_, String>(9)? != principal;
            shelf(r, principal, owner.filter(|_| theirs), &HashSet::new(), false)
        },
    )
    .optional()?
    .ok_or(Error::Failure("shelf_not_found"))
}

fn own(db: &Connection, principal: &str, id: &str) -> Result<Shelf> {
    db.query_row(
        &format!("SELECT {COLUMNS} FROM reader_shelf s WHERE s.id=? AND s.principal_id=?"),
        params![id, principal],
        |r| shelf(r, principal, None, &HashSet::new(), false),
    )
    .optional()?
    .ok_or(Error::Failure("shelf_not_found"))
}

pub fn create(db: &Connection, principal: &str, input: &Input, now: i64) -> Result<Shelf> {
    if !crate::shelves::input_valid(&input) {
        return Err(Error::Failure("invalid_shelf"));
    }
    let (count, last): (i64, i64) = db.query_row(
        "SELECT count(*), coalesce(max(position), -1) FROM reader_shelf WHERE principal_id=?",
        [principal],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if count >= MAX_SHELVES {
        return Err(Error::Failure("shelf_limit"));
    }
    let id = crate::random_id("shelf-")?;
    db.execute(
        "INSERT INTO reader_shelf(id, principal_id, kind, name, description, rules, sort, shared, home, position, created_at, updated_at)
         VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
        params![
            id,
            principal,
            input.kind,
            utf16::trim(&input.name),
            crate::shelves::input_description(&input),
            crate::shelves::input_stored_rules(&input)?,
            crate::shelves::input_sort(&input),
            i64::from(input.shared),
            i64::from(input.home),
            last + 1,
            now,
            now
        ],
    )?;
    own(db, principal, &id)
}

pub fn update(db: &Connection, principal: &str, id: &str, input: &Input, now: i64) -> Result<Shelf> {
    if !crate::shelves::input_valid(&input) {
        return Err(Error::Failure("invalid_shelf"));
    }
    let current = own(db, principal, id)?;
    if current.kind != input.kind {
        return Err(Error::Failure("invalid_shelf"));
    }
    db.execute(
        "UPDATE reader_shelf SET name=?, description=?, rules=?, sort=?, shared=?, home=?, updated_at=? WHERE id=? AND principal_id=?",
        params![
            utf16::trim(&input.name),
            crate::shelves::input_description(&input),
            crate::shelves::input_stored_rules(&input)?,
            crate::shelves::input_sort(&input),
            i64::from(input.shared),
            i64::from(input.home),
            now,
            id,
            principal
        ],
    )?;
    own(db, principal, id)
}

pub fn remove(db: &Connection, principal: &str, id: &str) -> Result<()> {
    own(db, principal, id)?;
    for sql in [
        "DELETE FROM reader_shelf_book WHERE shelf_id=? AND principal_id=?",
        "DELETE FROM reader_shelf WHERE id=? AND principal_id=?",
    ] {
        db.execute(sql, params![id, principal])?;
    }
    Ok(())
}

pub fn order(db: &Connection, principal: &str, order: &Order) -> Result<()> {
    let ids: HashSet<String> = db
        .prepare("SELECT id FROM reader_shelf WHERE principal_id=?")?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let wanted = order.set();
    if !order.valid() || wanted.len() != ids.len() || !ids.iter().all(|id| wanted.contains(id.as_str())) {
        return Err(Error::Failure("invalid_shelf_order"));
    }
    let mut update = db.prepare("UPDATE reader_shelf SET position=? WHERE id=? AND principal_id=?")?;
    for (i, id) in order.ids.iter().enumerate() {
        update.execute(params![i64::try_from(i).unwrap_or(i64::MAX), id, principal])?;
    }
    Ok(())
}

pub fn change_books(db: &Connection, principal: &str, id: &str, change: &BooksChange, now: i64) -> Result<Shelf> {
    if !change.valid() {
        return Err(Error::Failure("invalid_shelf"));
    }
    if own(db, principal, id)?.smart() {
        return Err(Error::Failure("invalid_shelf"));
    }
    if !change.remove.is_empty() {
        let mut delete =
            db.prepare("DELETE FROM reader_shelf_book WHERE shelf_id=? AND principal_id=? AND book_id=?")?;
        for book in &change.remove {
            delete.execute(params![id, principal, book])?;
        }
    }
    let held: HashSet<String> = books(db, id)?.into_iter().collect();
    let mut seen = HashSet::new();
    let added: Vec<&String> = change
        .add
        .iter()
        .filter(|b| seen.insert(b.as_str()))
        .filter(|b| !held.contains(*b) && !change.remove.contains(b))
        .collect();
    let leaving = change.remove.iter().filter(|b| held.contains(*b)).count();
    if (held.len() + added.len()).saturating_sub(leaving) > MAX_BOOKS {
        return Err(Error::Failure("shelf_full"));
    }
    if !added.is_empty() {
        let last: i64 = db.query_row(
            "SELECT coalesce(max(position), -1) FROM reader_shelf_book WHERE shelf_id=?",
            [id],
            |r| r.get(0),
        )?;
        let mut insert = db.prepare(
            "INSERT INTO reader_shelf_book(principal_id, shelf_id, book_id, position, added_at) VALUES(?,?,?,?,?)",
        )?;
        for (i, book) in added.iter().enumerate() {
            let position = last + 1 + i64::try_from(i).unwrap_or(i64::MAX);
            insert.execute(params![principal, id, book, position, now])?;
        }
    }
    touch(db, principal, id, now)?;
    own(db, principal, id)
}

pub fn order_books(db: &Connection, principal: &str, id: &str, order: &Order, now: i64) -> Result<()> {
    let shelf = own(db, principal, id)?;
    let held: HashSet<String> = books(db, id)?.into_iter().collect();
    let wanted = order.set();
    let same = wanted.len() == held.len() && held.iter().all(|b| wanted.contains(b.as_str()));
    if shelf.smart() || !order.valid() || !same {
        return Err(Error::Failure("invalid_shelf_order"));
    }
    let mut update = db.prepare("UPDATE reader_shelf_book SET position=? WHERE shelf_id=? AND book_id=?")?;
    for (i, book) in order.ids.iter().enumerate() {
        update.execute(params![i64::try_from(i).unwrap_or(i64::MAX), id, book])?;
    }
    touch(db, principal, id, now)?;
    Ok(())
}

pub fn books(db: &Connection, id: &str) -> rusqlite::Result<Vec<String>> {
    db.prepare("SELECT book_id FROM reader_shelf_book WHERE shelf_id=? ORDER BY position, book_id")?
        .query_map([id], |r| r.get(0))?
        .collect()
}

fn touch(db: &Connection, principal: &str, id: &str, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE reader_shelf SET updated_at=? WHERE id=? AND principal_id=?",
        params![now, id, principal],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_stored_without_defaults() {
        let rules = Rules {
            genres: vec!["Sci \"Fi\"".into()],
            min_hours: Some(JavaDouble(0.0001)),
            max_hours: Some(JavaDouble(2.0)),
            ..Rules::default()
        };
        assert_eq!(
            crate::shelves::rules_stored(&rules).unwrap(),
            r#"{"genres":["Sci \"Fi\""],"minHours":1.0E-4,"maxHours":2.0}"#
        );
        assert_eq!(crate::shelves::rules_stored(&Rules::default()).unwrap(), "{}");
        let reply = serde_json::to_string(&rules).unwrap();
        assert!(
            reply.contains(r#""addedWithinDays":null,"minHours":1.0E-4,"maxHours":2.0,"libraries":[]"#),
            "{reply}"
        );
        assert_eq!(
            crate::shelves::rules_read_stored(&crate::shelves::rules_stored(&rules).unwrap()),
            rules
        );
        assert_eq!(
            crate::shelves::rules_read_stored(r#"{"genres":["x"],"later":1}"#).genres,
            vec!["x".to_owned()]
        );
        assert_eq!(crate::shelves::rules_read_stored("not json"), Rules::default());
    }

    #[test]
    fn inputs_follow_the_shared_rules() {
        let input: Input = serde_json::from_str(r#"{"name":" Later "}"#).unwrap();
        assert!(crate::shelves::input_valid(&input));
        assert_eq!(crate::shelves::input_sort(&input), "manual");
        let smart: Input = serde_json::from_str(r#"{"kind":"smart","name":"S","rules":{},"sort":"manual"}"#).unwrap();
        assert!(!crate::shelves::input_valid(&smart));
        let shared: Input = serde_json::from_str(r#"{"kind":"smart","name":"S","rules":{},"shared":true}"#).unwrap();
        assert!(!crate::shelves::input_valid(&shared));
        assert!(serde_json::from_str::<Input>(r#"{"name":"x","other":1}"#).is_err());
        let rules: Rules = serde_json::from_str(r#"{"minHours":3,"maxHours":2}"#).unwrap();
        assert!(!crate::shelves::rules_valid(&rules));
        let order = Order {
            ids: vec!["a".into(), "a".into()],
        };
        assert!(!order.valid());
    }
}
