use rusqlite::types::{Value, ValueRef};
use wordperch_library_api::catalog::query::{Key, Query};

pub(super) const COPY: &str = "b.copy_id";
pub(super) const ON_AN_AUTHORS_PAGE: [&str; 7] = [
    "(s.book_count <= 1)",
    "CASE WHEN s.book_count > 1 THEN filed(s.sort_name) ELSE '' END",
    "(s.book_count > 1 AND b.number IS NULL)",
    "CASE WHEN s.book_count > 1 THEN COALESCE(b.number, 0) ELSE 0 END",
    "CASE WHEN s.book_count > 1 THEN b.position ELSE 0 END",
    TITLE,
    "b.book_id",
];
const PLACE: &str = "b.position";
pub(super) const TITLE: &str = "filed(b.sort_title)";
const NOW_AT: &str = "COALESCE((SELECT l.position FROM catalog_book l WHERE l.copy_id=? AND l.connection_id=b.connection_id AND l.upstream_series=b.upstream_series), ?-1)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    Up,
    Down,
}

fn key_value(this: &Key) -> Value {
    match this {
        Key::Int(n) => Value::Integer(*n),
        Key::Real(n) => Value::Real(*n),
        Key::Text(t) => Value::Text(t.clone()),
    }
}

pub(super) fn key_read(value: ValueRef<'_>) -> rusqlite::Result<Key> {
    Ok(match value {
        ValueRef::Integer(n) => Key::Int(n),
        ValueRef::Real(n) => Key::Real(n),
        ValueRef::Text(t) => Key::Text(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Null | ValueRef::Blob(_) => {
            return Err(rusqlite::Error::InvalidColumnType(
                0,
                "an order key".into(),
                value.data_type(),
            ));
        }
    })
}

#[derive(Debug, Default, Clone)]
pub(super) struct Sql {
    pub(super) text: String,
    pub(super) args: Vec<Value>,
}

impl Sql {
    pub(super) fn add(&mut self, sql: &str, values: impl IntoIterator<Item = Key>) -> &mut Self {
        self.text.push_str(sql);
        self.args.extend(values.into_iter().map(|k| key_value(&k)));
        self
    }

    pub(super) fn text(&mut self, sql: &str) -> &mut Self {
        self.add(sql, [])
    }

    pub(super) fn part(&mut self, p: &Part) -> &mut Self {
        self.add(&p.sql, p.args.iter().cloned())
    }

    pub(super) fn after(&mut self, parts: &[Part], after: &[Key]) {
        let last = after.get(parts.len());
        self.text(" AND (");
        for (i, p) in parts.iter().enumerate() {
            if i > 0 {
                self.text(" OR ");
            }
            self.text("(");
            for (j, prior) in parts.iter().enumerate().take(i) {
                self.part(prior).text(" IS ").key(prior, after.get(j), last);
                self.text(" AND ");
            }
            self.part(p)
                .text(if p.direction == Direction::Down { " < " } else { " > " })
                .key(p, after.get(i), last);
            self.text(")");
        }
        self.text(")");
    }

    fn key(&mut self, part: &Part, key: Option<&Key>, last: Option<&Key>) -> &mut Self {
        match last.filter(|_| part.sql == PLACE) {
            Some(copy) => self.add(NOW_AT, [copy.clone()].into_iter().chain(key.cloned())),
            None => self.add("?", key.cloned()),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Part {
    pub(super) sql: String,
    pub(super) direction: Direction,
    pub(super) args: Vec<Key>,
}

fn part(sql: &str) -> Part {
    Part {
        sql: sql.to_owned(),
        direction: Direction::Up,
        args: Vec::new(),
    }
}

const AUTHOR: &str = "COALESCE(CASE WHEN EXISTS (SELECT 1 FROM told) THEN
    (SELECT min(t.filed) FROM told t WHERE t.author=b.connection_id||' '||b.author_key) END, filed_person(b.author_key), '')";

pub(super) fn select(query: &Query) -> String {
    if query.sort != "author" {
        return "SELECT".to_owned();
    }
    format!(
        "WITH told AS MATERIALIZED (
            SELECT connection_id||' '||name AS author, filed(text) AS filed FROM (
                SELECT d.connection_id, CASE d.outcome WHEN 'value' THEN d.text END AS text,
                    (SELECT substr(lower(w.name), 1, 60) FROM catalog_writer w
                     WHERE w.connection_id=d.connection_id AND w.person_id=d.person_id LIMIT 1) AS name,
                    row_number() OVER (PARTITION BY d.connection_id, d.person_id ORDER BY {}) AS nth
                FROM person_detail d WHERE d.field='sort_name' AND d.outcome<>'nothing')
            WHERE nth=1 AND text IS NOT NULL)
         SELECT",
        crate::people::PREFERRED
    )
}

fn down(sql: &str) -> Part {
    Part {
        direction: Direction::Down,
        ..part(sql)
    }
}

pub(super) fn order_of(query: &Query, rank: Option<Part>) -> Vec<Part> {
    let place = || {
        vec![
            part("length(b.upstream_series)"),
            part("b.upstream_series"),
            part(PLACE),
            part("b.connection_id"),
        ]
    };
    let parts = match query.sort.as_str() {
        "title" => [vec![part(TITLE)], place()].concat(),
        "author" => [
            vec![
                part("(b.author_key IS NULL)"),
                part(AUTHOR),
                part(TITLE),
            ],
            place(),
        ]
        .concat(),
        "series" if query.series.is_some() => vec![
            part("(b.number IS NULL)"),
            part("COALESCE(b.number, 0)"),
            part(PLACE),
            part("b.connection_id"),
            part("b.upstream_series"),
        ],
        "series" => vec![
            part(PLACE),
            part("COALESCE(b.number, 0)"),
            part("b.connection_id"),
            part("b.upstream_series"),
        ],
        "length" => [
            vec![part("(b.word_count <= 0)"), part("b.word_count"), part(TITLE)],
            place(),
        ]
        .concat(),
        "author-page" => [
            ON_AN_AUTHORS_PAGE.map(part).to_vec(),
            vec![part("b.connection_id")],
        ]
        .concat(),
        "shelf" => vec![
            Part {
                sql: "COALESCE((SELECT k.position FROM reader_shelf_book k WHERE k.shelf_id=? AND k.book_id=b.book_id), 2147483647)".into(),
                direction: Direction::Up,
                args: vec![Key::Text(query.collection.clone().unwrap_or_default())],
            },
            part("b.book_id"),
            part("b.connection_id"),
        ],
        _ => vec![
            down("s.added_at"),
            down("length(b.upstream_series)"),
            down("b.upstream_series"),
            part(PLACE),
            part("b.connection_id"),
        ],
    };
    rank.into_iter().chain(parts).collect()
}

#[cfg(test)]
mod tests;
