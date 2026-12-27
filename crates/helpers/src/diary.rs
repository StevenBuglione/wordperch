use std::collections::BTreeSet;

use rusqlite::{Connection, params};
use wordperch_creations_api::library::{Row, Value};
use wordperch_creations_api::run::{Before, Kept, Swapped};
use wordperch_helpers_api::{Diary, Noted, Wrote, limits};
use wordperch_store::Result;

pub(crate) const PAGE: &str = "~page";
pub(crate) const NOTED: &str = "~diary";

fn text<'a>(row: &'a Row, name: &str) -> Option<&'a str> {
    match row.values.get(name)? {
        Value::Text(text) => Some(text),
        Value::Number(_) | Value::Day(_) | Value::YesNo(_) | Value::Book(_) => None,
    }
}

fn paged(page: &str) -> Row {
    let mut row = Row::default();
    row.values.insert("page".to_owned(), Value::Text(page.to_owned()));
    row
}

fn row(noted: &Noted) -> Row {
    let mut row = Row::default();
    let place = noted.place.clone().map(|place| ("place", Value::Text(place)));
    let all = [
        ("entry", Value::Text(noted.entry.clone())),
        ("book", Value::Book(noted.book.clone())),
        ("day", Value::Day(noted.day)),
        ("at", Value::Number(noted.at)),
    ];
    for (name, value) in all.into_iter().chain(place) {
        row.values.insert(name.to_owned(), value);
    }
    row
}

fn noted(row: &Row) -> Option<Noted> {
    let (Value::Book(book), Value::Day(day), Value::Number(at)) =
        (row.values.get("book")?, row.values.get("day")?, row.values.get("at")?)
    else {
        return None;
    };
    Some(Noted {
        entry: text(row, "entry")?.to_owned(),
        book: book.clone(),
        day: *day,
        at: *at,
        place: text(row, "place").map(str::to_owned),
    })
}

pub(crate) fn diary(kept: &Kept) -> Diary {
    let rows = |list: &str| kept.get(list).map_or(&[][..], Vec::as_slice);
    Diary {
        page: rows(PAGE).first().and_then(|row| text(row, "page")).map(str::to_owned),
        noted: rows(NOTED).iter().rev().filter_map(noted).collect(),
    }
}

pub(crate) fn write(kept: &mut Kept, before: &mut Before, changed: &mut BTreeSet<String>, wrote: &Wrote) {
    if diary(kept).page.as_ref() != Some(&wrote.page) {
        kept.insert(PAGE.to_owned(), vec![paged(&wrote.page)]);
        changed.insert(PAGE.to_owned());
    }
    let rows = kept.entry(NOTED.to_owned()).or_default();
    let row = row(&wrote.noted);
    rows.push(row.clone());
    let over = rows.len().saturating_sub(limits::NOTED);
    rows.drain(..over);
    before.rows.push(Swapped {
        list: NOTED.to_owned(),
        before: None,
        after: Some(row),
    });
    changed.insert(NOTED.to_owned());
}

pub(crate) fn entries(before: &Before) -> Vec<String> {
    let ours = before.rows.iter().filter(|swapped| swapped.list == NOTED);
    let entry = |swapped: &Swapped| text(swapped.after.as_ref()?, "entry").map(str::to_owned);
    ours.filter_map(entry).collect()
}

pub(crate) fn leave_page(db: &Connection, principal: &str, helper: &str) -> Result<()> {
    db.execute(
        "DELETE FROM helper_row WHERE helper_id=? AND principal_id=? AND list=?",
        params![helper, principal, PAGE],
    )?;
    Ok(())
}
