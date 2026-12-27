use std::sync::LazyLock;

use regex::Regex;
use wordperch_reading_api::printed::{Begins, Stretch, chapters_are_printed};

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

fn rows<'a>(divisions: &'a [Division], going_on: &[At], section: usize) -> Vec<Row<'a>> {
    let after = divisions.partition_point(|division| division.at.0 < section);
    let own = divisions
        .iter()
        .skip(after)
        .take_while(|division| division.at.0 == section);
    let mut rows: Vec<Row<'a>> = own
        .map(|division| Row {
            offset: int(division.at.1),
            division: Some(division),
            starts: !going_on.contains(&division.at),
        })
        .collect();
    if rows.first().is_none_or(|first| first.offset > 0) {
        let before = Row {
            offset: 0,
            division: after.checked_sub(1).and_then(|at| divisions.get(at)),
            starts: false,
        };
        rows.insert(0, before);
    }
    rows
}

fn opened_by_parts(divisions: &[Division]) -> (Vec<Division>, Vec<At>) {
    let mut found: Vec<Division> = Vec::with_capacity(divisions.len());
    let mut going_on = Vec::new();
    let mut opening = 0;
    for division in divisions {
        if !division.listed && division.chapter.is_none() && part(&division.title) {
            opening += 1;
        } else {
            let first = found.len() - opening;
            for page in found.iter_mut().skip(first) {
                page.listed = division.listed;
            }
            going_on.extend(found.iter().skip(first + 1).map(|page| page.at));
            going_on.extend((opening > 0).then_some(division.at));
            opening = 0;
        }
        found.push(division.clone());
    }
    (found, going_on)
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
            rows(&self.divisions, &[], section).into_iter().map(|row| Begins {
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
        let found = self.along(divisions, &[], counted, sizes);
        if chapters_are_printed(&found) {
            let (divisions, going_on) = opened_by_parts(divisions);
            self.along(&divisions, &going_on, counted, sizes)
        } else {
            found
        }
    }

    fn along(&self, divisions: &[Division], going_on: &[At], counted: bool, sizes: &[Size<'_>]) -> Vec<Stretch> {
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
            let rows = rows(divisions, going_on, section);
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

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use wordperch_content::contents::{Contents, PageMark};

    use super::*;

    fn text<'a>(row: &'a Value, name: &str) -> &'a str {
        row[name].as_str().unwrap()
    }

    fn whole(row: &Value, name: &str) -> i64 {
        row[name].as_i64().unwrap()
    }

    fn contents(files: &[Value], rows: &[Value]) -> Contents {
        let file = |href: &str| files.iter().position(|file| text(file, "href") == href).unwrap();
        let offset = |row: &Value| usize::try_from(whole(row, "offset")).unwrap();
        let mut places: Vec<(String, usize)> = files.iter().map(|file| (text(file, "href").to_owned(), 0)).collect();
        places.extend(rows.iter().map(|row| (text(row, "href").to_owned(), offset(row))));
        places.sort_by_key(|(href, offset)| (file(href), *offset));
        let mut above: Vec<usize> = Vec::new();
        let marks = rows.iter().enumerate().map(|(at, row)| {
            above.truncate(usize::try_from(whole(row, "depth")).unwrap());
            let parent = above.last().copied();
            above.push(at);
            let own = (text(row, "href").to_owned(), offset(row));
            PageMark {
                title: text(row, "title").to_owned(),
                parent,
                page: places.iter().position(|place| *place == own),
            }
        });
        Contents::paged(&places, marks.collect())
    }

    #[test]
    fn every_case_the_app_shares_has_these_chapters() {
        let cases: Vec<Value> =
            serde_json::from_str(include_str!("../../../../../tests/fixtures/printed-chapters.json")).unwrap();
        assert!(cases.len() > 10);
        for case in cases {
            let files = case["files"].as_array().unwrap();
            let contents = contents(files, case["contents"].as_array().unwrap());
            let sizes = files.iter().map(|file| Size {
                href: text(file, "href"),
                length: i32::try_from(whole(file, "length")).unwrap(),
                words: whole(file, "words"),
            });
            let sizes: Vec<_> = sizes.collect();
            let found = Numbers::of(Some(&contents)).stretches("The Ferry", &sizes);
            let words: i64 = found.iter().map(|one| one.words).sum();
            assert!(found.is_empty() || words == sizes.iter().map(|size| size.words).sum::<i64>());
            let printed = chapters_are_printed(&found);
            let row = |one: &Stretch| {
                json!({"href": one.href, "offset": one.offset, "ends": one.ends, "number": one.number,
                    "title": one.title, "starts": one.starts, "listed": one.listed, "words": one.words})
            };
            let rows: Vec<Value> = found.iter().map(row).collect();
            let found = json!({"printed": printed, "chapters": rows});
            let expected = json!({"printed": case["printed"], "chapters": case["chapters"]});
            assert_eq!(found, expected, "{}", case["name"]);
        }
    }
}
