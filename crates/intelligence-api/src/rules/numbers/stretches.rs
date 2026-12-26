use std::sync::LazyLock;

use regex::Regex;
use wordperch_reading_api::printed::{Begins, Stretch, chapters_leave_files};

use super::names::Names;
use super::printed::part;
use super::{At, Division, Numbers};
use crate::rules::text::int;

static BESIDE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let named = "prologue|epilogue|interlude|pr[oó]logo|ep[ií]logo|interl[uú]dio|prolog|epilog|[eé]pilogue|\
                 proloog|epiloog|пролог|эпилог";
    Regex::new(&format!(r"(?i)^(?:{named})\b")).ok()
});

#[derive(Debug, Clone, Copy)]
pub struct Size<'a> {
    pub href: &'a str,
    pub length: i32,
    pub words: i64,
}

struct Row<'a> {
    offset: i32,
    division: Option<&'a Division>,
    starts: bool,
}

fn share(size: &Size<'_>, upto: i32) -> i64 {
    match i64::from(size.length) {
        0 => 0,
        length => size.words * i64::from(upto.clamp(0, size.length)) / length,
    }
}

pub(super) fn beside(title: &str) -> bool {
    BESIDE.as_ref().is_some_and(|beside| beside.is_match(title.trim()))
}

fn rows(divisions: &[Division], section: usize) -> Vec<Row<'_>> {
    let after = divisions.partition_point(|division| division.at.0 < section);
    let own = divisions
        .iter()
        .skip(after)
        .take_while(|division| division.at.0 == section);
    let mut rows: Vec<Row<'_>> = own
        .map(|division| Row {
            offset: int(division.at.1),
            division: Some(division),
            starts: true,
        })
        .collect();
    if rows.first().is_none_or(|first| first.offset > 0) {
        let going_on = Row {
            offset: 0,
            division: after.checked_sub(1).and_then(|at| divisions.get(at)),
            starts: false,
        };
        rows.insert(0, going_on);
    }
    rows
}

fn opened_by_parts(divisions: &[Division]) -> Vec<Division> {
    let mut opening: Option<At> = None;
    let mut found = Vec::with_capacity(divisions.len());
    for division in divisions {
        if !division.listed && division.chapter.is_none() && part(&division.title) {
            opening = opening.or(Some(division.at));
            continue;
        }
        let at = opening.take().unwrap_or(division.at);
        found.push(Division { at, ..division.clone() });
    }
    found
}

fn number(division: Option<&Division>) -> Option<i32> {
    Some(division?.chapter.as_ref()?.number)
}

impl Numbers<'_> {
    fn sections(&self) -> &[String] {
        self.contents.map_or(&[], |contents| contents.sections())
    }

    pub fn chapters(&self) -> Vec<Begins> {
        if self.is_empty() {
            return Vec::new();
        }
        let sections = self.sections().iter().enumerate();
        let begins = sections.flat_map(|(section, href)| {
            rows(&self.divisions, section).into_iter().map(|row| Begins {
                href: href.clone(),
                offset: row.offset,
                number: number(row.division),
            })
        });
        begins.collect()
    }

    pub fn stretches(&self, book: &str, sizes: &[Size<'_>]) -> Vec<Stretch> {
        let counted = !self.is_empty();
        let named = Names::of(self.contents.filter(|_| !counted), book).places.divisions;
        let divisions = if counted { &self.divisions } else { &named };
        let found = self.along(divisions, counted, sizes);
        if chapters_leave_files(&found) {
            self.along(&opened_by_parts(divisions), counted, sizes)
        } else {
            found
        }
    }

    fn along(&self, divisions: &[Division], counted: bool, sizes: &[Size<'_>]) -> Vec<Stretch> {
        let mut found = Vec::new();
        if divisions.is_empty() {
            return found;
        }
        for (section, href) in self.sections().iter().enumerate() {
            let size = sizes.iter().find(|size| size.href == href);
            let size = size.copied().unwrap_or(Size {
                href,
                length: 0,
                words: 0,
            });
            let rows = rows(divisions, section);
            let ends = rows.iter().skip(1).map(|row| row.offset);
            let ends: Vec<i32> = ends.chain([size.length]).collect();
            found.extend(rows.into_iter().zip(ends).map(|(row, ends)| Stretch {
                href: href.clone(),
                offset: row.offset,
                ends: ends.max(row.offset),
                number: number(row.division).filter(|_| counted),
                title: row.division.map(|division| division.title.clone()),
                starts: row.starts,
                listed: row.division.is_some_and(|division| division.listed),
                words: share(&size, ends) - share(&size, row.offset),
            }));
        }
        found
    }
}
