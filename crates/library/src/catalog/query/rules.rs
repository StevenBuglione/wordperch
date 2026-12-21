use wordperch_core::numeric::{Approx, Saturate};
use wordperch_core::utf16;

use super::{Condition, Key, marks, resolve};
use crate::catalog::sync::sql_list;

fn any_of(ids: &[String], connection: &str, args: &mut Vec<Key>, each: &str) -> String {
    let ids = ids.iter().filter_map(|id| resolve(connection, id)).collect::<Vec<_>>();
    if ids.is_empty() {
        return "0".into();
    }
    let all: Vec<&str> = ids
        .iter()
        .map(|(source, id)| {
            args.push(Key::Text(source.clone()));
            args.push(Key::Text((*id).to_owned()));
            each
        })
        .collect();
    format!("({})", all.join(" OR "))
}

fn genres(wanted: &[String], args: &mut Vec<Key>) -> String {
    let mut names: Vec<String> = Vec::new();
    for genre in wanted {
        let name = utf16::trim(utf16::trim(genre).trim_start_matches('#')).to_lowercase();
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    let list = if names.is_empty() {
        "NULL".to_owned()
    } else {
        marks(names.len())
    };
    args.extend(names.into_iter().map(Key::Text));
    format!("EXISTS (SELECT 1 FROM json_each(b.genres) g WHERE lower(g.value) IN ({list}))")
}

fn ratings(wanted: &[String], reader: &str, args: &mut Vec<Key>) -> String {
    let text = |s: &str| Key::Text(s.to_owned());
    let given: Vec<&String> = wanted.iter().filter(|r| *r != "unrated").collect();
    let mut any: Vec<String> = Vec::new();
    if !given.is_empty() {
        any.push(format!("EXISTS (SELECT 1 FROM reader_book_rating r WHERE r.principal_id=? AND r.book_id=b.book_id AND r.rating IN ({}))", marks(given.len())));
        args.push(text(reader));
        args.extend(given.iter().map(|g| text(g)));
    }
    if wanted.iter().any(|r| r == "unrated") {
        any.push(
            "NOT EXISTS (SELECT 1 FROM reader_book_rating r WHERE r.principal_id=? AND r.book_id=b.book_id)".into(),
        );
        args.push(text(reader));
    }
    format!("({})", any.join(" OR "))
}

fn libraries(wanted: &[String], connection: &str) -> String {
    let filters = wanted
        .iter()
        .filter_map(|id| {
            let (source, section) = resolve(connection, id)?;
            let source = if id.starts_with("member-") {
                "native-folders".to_owned()
            } else {
                source
            };
            Some(format!(
                "(b.connection_id={} AND s.library_id={})",
                sql_list(&[source]),
                sql_list(&[section.to_owned()])
            ))
        })
        .collect::<Vec<_>>();
    if filters.is_empty() {
        "0".to_owned()
    } else {
        format!("({})", filters.join(" OR "))
    }
}

fn hours(rules: &crate::shelves::Rules, wpm: i64, parts: &mut Vec<String>, args: &mut Vec<Key>) {
    let per_hour: f64 = (60 * wpm).approx();
    let words = |hours: f64| {
        let whole: i64 = (hours * per_hour).saturate();
        Key::Int(whole.min(i64::from(i32::MAX)))
    };
    if let Some(min) = rules.min_hours {
        parts.push("b.word_count > 0 AND b.word_count >= ?".into());
        args.push(words(min.0));
    }
    if let Some(max) = rules.max_hours {
        parts.push("b.word_count > 0 AND b.word_count <= ?".into());
        args.push(words(max.0));
    }
}

pub fn rule_condition(
    rules: &crate::shelves::Rules,
    connection: &str,
    reader: &str,
    wpm: i64,
    today: i64,
) -> Condition {
    let mut parts: Vec<String> = Vec::new();
    let mut args: Vec<Key> = Vec::new();
    if !rules.authors.is_empty() {
        let people = &rules.authors;
        parts.push(any_of(people, connection, &mut args, "(b.connection_id=? AND EXISTS (SELECT 1 FROM catalog_writer w WHERE w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter AND w.person_id=?))"));
    }
    if !rules.series.is_empty() {
        let series = &rules.series;
        parts.push(any_of(
            series,
            connection,
            &mut args,
            "(b.connection_id=? AND b.upstream_series=?)",
        ));
    }
    if !rules.genres.is_empty() {
        parts.push(genres(&rules.genres, &mut args));
    }
    if !rules.formats.is_empty() {
        parts.push(format!("b.format IN ({})", marks(rules.formats.len())));
        args.extend(rules.formats.iter().map(|f| Key::Text(f.to_owned())));
    }
    if !rules.ratings.is_empty() {
        parts.push(ratings(&rules.ratings, reader, &mut args));
    }
    if let Some(days) = rules.added_within_days {
        parts.push("substr(b.added_at, 1, 10) >= ?".into());
        args.push(Key::Text(wordperch_core::java::local_date(today - i64::from(days))));
    }
    hours(rules, wpm, &mut parts, &mut args);
    if !rules.libraries.is_empty() {
        parts.push(libraries(&rules.libraries, connection));
    }
    if parts.is_empty() {
        parts.push("1".into());
    }
    Condition {
        sql: parts.join(" AND "),
        args,
    }
}
