use serde_json::{Value, json};
use wordperch_plugin_library::test_host::{Asked, Reply};

pub(crate) const OWNER: &str = "owner-key";
pub(crate) const READER: &str = "reader-key";

struct Shelf {
    id: &'static str,
    name: &'static str,
    author: &'static str,
    book: &'static str,
    owner_only: bool,
}

const SHELVES: [Shelf; 2] = [
    Shelf {
        id: "lantern keeper",
        name: "The Lantern & Keeper",
        author: "ada",
        book: "lantern-1",
        owner_only: false,
    },
    Shelf {
        id: "vault",
        name: "The Vault",
        author: "bo",
        book: "vault-1",
        owner_only: true,
    },
];

impl Shelf {
    fn row(&self) -> Value {
        json!({ "id": self.id, "section": "novels", "name": self.name })
    }

    fn listing(&self) -> Value {
        json!({
            "id": self.id, "section": "novels", "name": self.name, "sortName": null,
            "createdAt": "2026-01-01T00:00:00Z", "revision": "1", "wordCount": 90000, "pages": 300, "pagesRead": 0,
            "lastReadAt": null,
        })
    }

    fn book(&self) -> Value {
        json!({
            "id": self.book, "number": 1.0, "volumeName": null, "title": "Book One", "titleName": null, "range": null,
            "special": false, "pages": 300, "pagesRead": 0, "lastReadAt": null, "summary": "Lights on the coast.",
            "writers": [{ "id": self.author, "name": self.author }], "genres": ["Sea stories"], "ageRating": 0,
            "releaseDate": "1987-05-01", "language": "en", "isbn": null, "wordCount": 90000, "formats": [".epub"],
            "createdAt": null,
        })
    }
}

fn account(owner: bool) -> Value {
    json!({
        "id": if owner { "1" } else { "2" }, "name": if owner { "Olive" } else { "Rowan" },
        "createdAt": "2026-01-01T00:00:00Z", "canDownload": true,
        "ageLimit": if owner { Value::Null } else { json!({ "rating": 12, "includeUnrated": true }) },
    })
}

fn paged(asked: &Asked, rows: &[Value]) -> Value {
    let number = |name| {
        asked
            .param(name)
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(1)
    };
    let (page, size) = (number("page"), number("size"));
    let before = (page - 1) * size;
    let shown: Vec<_> = rows.iter().skip(before).take(size).collect();
    json!({ "rows": shown, "hasMore": rows.len() > before + size, "total": rows.len() })
}

fn of_series(shelf: &Shelf, rest: &[&str]) -> Reply {
    match rest {
        [] => Reply::json(&shelf.row()),
        ["books"] => Reply::json(&json!([shelf.book()])),
        ["reading-order"] => Reply::json(&json!([{ "id": shelf.book, "title": "Book One" }])),
        ["metadata"] => Reply::json(&json!({
            "summary": "Lights on the coast.", "genres": ["Sea stories"], "releaseYear": 1987, "writers": ["Ada"],
            "totalCount": 1,
        })),
        ["cover"] => Reply::file("image/png", b"\x89PNG a small picture"),
        _ => Reply::status(404),
    }
}

fn of_book(shelf: &Shelf, rest: &[&str]) -> Reply {
    match rest {
        ["content"] => Reply::file("application/epub+zip", b"PK\x03\x04 an invented book"),
        ["progress"] => Reply::json(&json!({ "book": shelf.book, "section": 3, "fraction": 0.25 })),
        _ => Reply::status(404),
    }
}

pub(crate) fn answer(asked: &Asked) -> Reply {
    if !asked.bearer || !matches!(asked.key.as_str(), OWNER | READER) {
        return Reply::status(401);
    }
    let owner = asked.key == OWNER;
    let seen: Vec<&Shelf> = SHELVES.iter().filter(|shelf| owner || !shelf.owner_only).collect();
    let rows = |keep: &dyn Fn(&Shelf) -> bool| -> Vec<Value> {
        seen.iter()
            .filter(|shelf| keep(shelf))
            .map(|shelf| shelf.row())
            .collect()
    };
    let parts = asked.parts();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let found = match parts.as_slice() {
        ["v1", "installation"] => json!({
            "installId": owner.then_some("home"), "version": "1.0", "administrator": owner,
        }),
        ["v1", "account"] => account(owner),
        ["v1", "sections"] => json!([{ "id": "novels", "name": "Novels" }]),
        ["v1", "catalog"] => paged(asked, &seen.iter().map(|shelf| shelf.listing()).collect::<Vec<_>>()),
        ["v1", "series"] => {
            let author = asked.param("author");
            paged(
                asked,
                &rows(&|shelf| author.is_none_or(|author| shelf.author == author)),
            )
        }
        ["v1", "search"] => {
            let words = asked.param("q").unwrap_or_default();
            json!(rows(&|shelf| shelf.name.contains(words)))
        }
        ["v1", "authors"] => json!(
            seen.iter()
                .map(|shelf| json!({ "id": shelf.author, "name": shelf.author }))
                .collect::<Vec<_>>()
        ),
        ["v1", "collections"] => json!([{ "id": "coast", "title": "By the sea", "itemCount": 1 }]),
        ["v1", "series", id, rest @ ..] => {
            let shelf = seen.iter().find(|shelf| shelf.id == *id);
            return shelf.map_or_else(|| Reply::status(404), |shelf| of_series(shelf, rest));
        }
        ["v1", "books", id, rest @ ..] => {
            let shelf = seen.iter().find(|shelf| shelf.book == *id);
            return shelf.map_or_else(|| Reply::status(404), |shelf| of_book(shelf, rest));
        }
        _ => return Reply::status(404),
    };
    Reply::json(&found)
}
