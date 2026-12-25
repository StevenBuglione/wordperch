use rusqlite::Connection;
use wordperch_core::names::{Filed, OTHER_LETTER, filed_as, fold, letter_of};
use wordperch_library_api::catalog::query::{Key, Query};

use super::JOINED;
use super::order::Sql;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    in_no_letter: bool,
    filed: String,
    title: String,
    series_length: usize,
    series: String,
    position: i64,
    connection: String,
    copy: String,
}

impl Place {
    fn letter(&self) -> char {
        letter_of(&self.filed)
    }

    fn of(title: String, series: String, position: i64, connection: String, copy: String) -> Self {
        let Filed { key, letter } = filed_as(fold(&title));
        Self {
            in_no_letter: letter == OTHER_LETTER,
            filed: key,
            title,
            series_length: series.chars().count(),
            series,
            position,
            connection,
            copy,
        }
    }

    fn read(keys: &[Key]) -> Option<Self> {
        match keys {
            [
                Key::Text(title),
                Key::Text(series),
                Key::Int(position),
                Key::Text(connection),
                Key::Text(copy),
            ] => Some(Self::of(
                title.clone(),
                series.clone(),
                *position,
                connection.clone(),
                copy.clone(),
            )),
            _ => None,
        }
    }

    fn keys(&self) -> Vec<Key> {
        vec![
            Key::Text(self.title.clone()),
            Key::Text(self.series.clone()),
            Key::Int(self.position),
            Key::Text(self.connection.clone()),
            Key::Text(self.copy.clone()),
        ]
    }
}

#[derive(Debug, Default)]
pub(super) struct Lettered {
    pub(super) keys: Vec<(i64, Vec<Key>)>,
    pub(super) letters: Vec<(char, i64)>,
}

fn letters(all: &[(Place, i64)]) -> Vec<(char, i64)> {
    let mut found: Vec<(char, i64)> = Vec::new();
    for ((place, _), at) in all.iter().zip(0_i64..) {
        let letter = place.letter();
        if found.last().is_none_or(|(last, _)| *last != letter) {
            found.push((letter, at));
        }
    }
    found
}

fn start(all: &[(Place, i64)], query: &Query) -> usize {
    let Some(after) = &query.after else {
        return usize::try_from(query.offset).unwrap_or(usize::MAX);
    };
    let Some(last) = Place::read(after) else {
        return all.len();
    };
    all.iter()
        .position(|(place, _)| place.copy == last.copy && place.title == last.title)
        .map_or_else(|| all.partition_point(|(place, _)| *place <= last), |at| at + 1)
}

pub(super) fn lettered(db: &Connection, condition: &Sql, query: &Query) -> rusqlite::Result<Lettered> {
    let sql = format!(
        "SELECT b.sort_title, b.upstream_series, b.position, b.connection_id, b.copy_id, b.rowid {JOINED} WHERE {}",
        condition.text
    );
    let mut all = db
        .prepare_cached(&sql)?
        .query_map(rusqlite::params_from_iter(&condition.args), |r| {
            Ok((
                Place::of(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?),
                r.get(5)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<(Place, i64)>>>()?;
    all.sort_unstable();
    let first = query.after.is_none() && query.offset == 0;
    let limit = usize::try_from(query.limit).unwrap_or(0);
    Ok(Lettered {
        letters: if first { letters(&all) } else { Vec::new() },
        keys: all
            .iter()
            .skip(start(&all, query))
            .take(limit)
            .map(|(place, row)| (*row, place.keys()))
            .collect(),
    })
}
