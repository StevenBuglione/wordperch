use wordperch_creations_api::format::{Creation, List};
use wordperch_creations_api::library::{Library, Row};
use wordperch_creations_api::run::{Before, Change, Kept, Swapped};

fn same(list: &List, one: &Row, other: &Row) -> bool {
    !list.once.is_empty() && list.once.iter().all(|field| one.get(field) == other.get(field))
}

pub(crate) fn within<L: Library>(row: &Row, library: &L) -> bool {
    row.reached.iter().all(|place| place.at <= library.reach(&place.book))
}

fn furthest(row: &Row) -> u32 {
    row.reached.iter().map(|place| place.at).max().unwrap_or(0)
}

pub(crate) fn visible<L: Library>(list: &List, rows: &[Row], library: &L) -> Vec<Row> {
    let mut shown: Vec<Row> = Vec::new();
    for row in rows.iter().filter(|row| within(row, library)) {
        match shown.iter_mut().find(|other| same(list, row, other)) {
            Some(other) if furthest(row) >= furthest(other) => *other = row.clone(),
            Some(_) => {}
            None => shown.push(row.clone()),
        }
    }
    shown
}

fn put(list: &List, rows: &mut Vec<Row>, row: &Row, before: &mut Before) {
    let swapped = |before: Option<Row>, after: Option<Row>| Swapped {
        list: list.id.clone(),
        before,
        after,
    };
    let replaced = rows
        .iter()
        .position(|old| same(list, old, row) && old.reached == row.reached);
    let old = replaced.map(|index| rows.remove(index));
    rows.push(row.clone());
    before.rows.push(swapped(old, Some(row.clone())));
    if rows.len() > list.most {
        before.rows.push(swapped(Some(rows.remove(0)), None));
    }
}

pub(crate) fn keep(creation: &Creation, kept: &mut Kept, changes: &[Change]) -> Before {
    let mut before = Before::default();
    for change in changes {
        match change {
            Change::Put { list, row } => {
                if let Some(list) = creation.list(list) {
                    put(list, kept.entry(list.id.clone()).or_default(), row, &mut before);
                }
            }
            Change::Set {
                list,
                before: old,
                after,
            } => {
                let found = kept
                    .get_mut(list)
                    .and_then(|rows| rows.iter_mut().find(|row| *row == old));
                if let Some(row) = found {
                    *row = after.clone();
                    before.rows.push(Swapped {
                        list: list.clone(),
                        before: Some(old.clone()),
                        after: Some(after.clone()),
                    });
                }
            }
            Change::Message { .. }
            | Change::Join { .. }
            | Change::Shelve { .. }
            | Change::Write { .. }
            | Change::Send { .. } => {}
        }
    }
    before
}

pub(crate) fn undo(kept: &mut Kept, before: Before) -> Vec<String> {
    let mut left = Vec::new();
    for swapped in before.rows.into_iter().rev() {
        let rows = kept.entry(swapped.list.clone()).or_default();
        let place = match &swapped.after {
            Some(after) => rows.iter().position(|row| row == after),
            None => Some(0),
        };
        match (place, swapped.after, swapped.before) {
            (None, ..) => left.push(swapped.list),
            (Some(at), Some(_), Some(old)) => {
                if let Some(row) = rows.get_mut(at) {
                    *row = old;
                }
            }
            (Some(at), Some(_), None) => {
                rows.remove(at);
            }
            (Some(at), None, Some(old)) => rows.insert(at, old),
            (Some(_), None, None) => {}
        }
    }
    left
}
