use std::collections::{BTreeSet, HashMap};

use serde_json::{Value, json};

use super::library::{Book, Library, Series};
use super::names::GENRES;
use super::server::Reader;
use crate::library::data::epub;

pub(super) struct Reply {
    pub(super) status: u16,
    pub(super) kind: &'static str,
    pub(super) body: Vec<u8>,
    pub(super) pagination: Option<String>,
}

pub(super) struct Asked {
    pub(super) route: String,
    pub(super) query: HashMap<String, String>,
    pub(super) body: Value,
}

impl Asked {
    pub(super) fn number(&self, name: &str) -> Option<i32> {
        self.query.get(name)?.parse().ok()
    }
}

pub(super) fn json(value: &Value) -> Reply {
    Reply {
        status: 200,
        kind: "application/json",
        body: value.to_string().into_bytes(),
        pagination: None,
    }
}

pub(super) fn status(code: u16) -> Reply {
    Reply {
        status: code,
        kind: "application/json",
        body: b"{}".to_vec(),
        pagination: None,
    }
}

fn file(kind: &'static str, body: Vec<u8>) -> Reply {
    Reply {
        status: 200,
        kind,
        body,
        pagination: None,
    }
}

struct Shown<'a> {
    reader: Reader,
    library: &'a Library,
}

impl<'a> Shown<'a> {
    fn sees(&self, series: &Series) -> bool {
        self.reader.sections.contains(&series.section) && series.books.iter().all(|b| self.reader.may_read(b.age))
    }

    fn all(&self) -> impl Iterator<Item = &'a Series> {
        self.library.listed().filter(|s| self.sees(s))
    }

    fn series(&self, asked: &Asked) -> Option<&'a Series> {
        self.library.series(asked.number("seriesId")?).filter(|s| self.sees(s))
    }

    fn book(&self, asked: &Asked) -> Option<(&'a Series, &'a Book)> {
        let (series, book) = self.library.series_of(asked.number("chapterId")?)?;
        self.sees(series).then_some((series, book))
    }

    fn chapter(&self, book: &Book) -> Value {
        let read = self.reader.pages_read(book);
        let genre = |n: i32| GENRES.get(usize::try_from(n).unwrap_or(0) % GENRES.len());
        let mut out = json!({
            "id": book.id, "title": book.id.to_string(), "titleName": book.title, "pages": book.pages,
            "pagesRead": read, "ageRating": book.age, "language": "en", "wordCount": book.pages * 280,
            "releaseDate": format!("{}-06-01T00:00:00", 1950 + book.id % 70),
            "summary": "A synthetic book about a lantern, a river and the people who keep both.",
            "genres": [{"title": genre(book.id)}, {"title": genre(book.id / 7)}], "tags": [],
            "writers": [{"id": book.writer + 1, "name": self.library.writers.get(book.writer)}],
            "files": [{"extension": ".epub"}], "minNumber": book.number.unwrap_or(0),
        });
        if read > 0
            && let Some(map) = out.as_object_mut()
        {
            map.insert("lastReadingProgressUtc".into(), json!(Reader::read_at(book)));
        }
        out
    }

    fn listed(&self, series: &'a Series) -> Value {
        let books = &series.books;
        let last = books
            .iter()
            .filter(|b| self.reader.pages_read(b) > 0)
            .map(Reader::read_at)
            .max();
        json!({
            "id": series.id, "libraryId": series.section, "name": series.name, "sortName": series.name,
            "created": series.created, "lastChapterAdded": series.changed, "lastFolderScanned": series.created,
            "wordCount": books.iter().map(|b| b.pages * 280).sum::<i32>(),
            "pages": books.iter().map(|b| b.pages).sum::<i32>(),
            "pagesRead": books.iter().map(|b| self.reader.pages_read(b)).sum::<i32>(), "latestReadDate": last,
        })
    }

    fn page(&self, asked: &Asked) -> Reply {
        let mut all: Vec<&Series> = self.all().collect();
        if asked.body.pointer("/sortOptions/sortField").and_then(Value::as_i64) == Some(2) {
            all.sort_by(|a, b| b.created.cmp(&a.created));
        }
        let number = |name, otherwise| {
            usize::try_from(asked.number(name).unwrap_or(otherwise))
                .unwrap_or(1)
                .max(1)
        };
        let (page, size) = (number("PageNumber", 1), number("PageSize", 200));
        let rows: Vec<Value> = all
            .iter()
            .skip((page - 1) * size)
            .take(size)
            .map(|s| self.listed(s))
            .collect();
        let pagination = json!({"currentPage": page, "itemsPerPage": size, "totalItems": all.len(),
            "totalPages": all.len().div_ceil(size)});
        Reply {
            pagination: Some(pagination.to_string()),
            ..json(&Value::from(rows))
        }
    }

    fn detail(&self, series: &'a Series) -> Reply {
        let (mut volumes, mut loose) = (Vec::new(), Vec::new());
        for book in &series.books {
            match book.number {
                Some(n) => {
                    volumes.push(json!({"name": n.to_string(), "minNumber": n, "chapters": [self.chapter(book)]}));
                }
                None => loose.push(self.chapter(book)),
            }
        }
        json(&json!({"volumes": volumes, "chapters": loose, "specials": [], "storylineChapters": []}))
    }

    fn volumes(series: &'a Series) -> Reply {
        let volumes: Vec<Value> = series
            .books
            .iter()
            .map(|b| {
                json!({"name": "", "minNumber": b.number.unwrap_or(0),
                    "chapters": [{"id": b.id, "titleName": b.title, "title": b.id.to_string()}]})
            })
            .collect();
        json(&Value::from(volumes))
    }

    fn people(&self) -> Reply {
        let known: BTreeSet<usize> = self.all().flat_map(|s| &s.books).map(|b| b.writer).collect();
        let people: Vec<Value> = known
            .iter()
            .map(|n| json!({"id": n + 1, "name": self.library.writers.get(*n)}))
            .collect();
        json(&Value::from(people))
    }

    fn search(&self, asked: &Asked) -> Reply {
        let words = asked.query.get("queryString").map_or_default(|q| q.to_lowercase());
        let found: Vec<Value> = self
            .all()
            .filter(|s| s.name.to_lowercase().contains(&words))
            .take(50)
            .map(|s| json!({"seriesId": s.id, "libraryId": s.section, "name": s.name}))
            .collect();
        json(&json!({ "series": found }))
    }

    fn sections(&self) -> Reply {
        let names: Vec<Value> = [(1, "Stories"), (2, "Archive")]
            .iter()
            .filter(|(id, _)| self.reader.sections.contains(id))
            .map(|(id, name)| json!({"id": id, "name": name}))
            .collect();
        json(&Value::from(names))
    }

    fn metadata(&self, series: &'a Series) -> Reply {
        let writer = series.books.first().and_then(|b| self.library.writers.get(b.writer));
        json(
            &json!({"summary": "A synthetic series.", "genres": [], "releaseYear": 2001,
            "writers": [{"name": writer}], "totalCount": series.books.len()}),
        )
    }

    fn place(&self, asked: &Asked) -> Reply {
        let Some((_, book)) = self.book(asked) else {
            return status(404);
        };
        let read = self.reader.pages_read(book);
        json(
            &json!({"chapterId": if read > 0 { book.id } else { 0 }, "pageNum": i32::from(read > 0),
            "lastModifiedUtc": Reader::read_at(book)}),
        )
    }
}

pub(super) fn answer(reader: Reader, library: &Library, asked: &Asked) -> Reply {
    let shown = Shown { reader, library };
    let of_series = |make: &dyn Fn(&Series) -> Reply| shown.series(asked).map_or_else(|| status(404), make);
    match asked.route.as_str() {
        "Account" => json(&reader.account()),
        "Library/libraries" => shown.sections(),
        "Series/v2" => shown.page(asked),
        "Series/series-detail" => shown.series(asked).map_or_else(|| status(404), |s| shown.detail(s)),
        "Series/volumes" => shown.series(asked).map_or_else(|| status(404), Shown::volumes),
        "Series/metadata" => shown.series(asked).map_or_else(|| status(404), |s| shown.metadata(s)),
        "Metadata/people-by-role" => shown.people(),
        "Search/search" => shown.search(asked),
        "Download/chapter" => shown.book(asked).map_or_else(
            || status(404),
            |(_, b)| {
                let title = b.title.replace('&', "and").replace('<', "");
                file(
                    "application/epub+zip",
                    epub(b.id, &format!("{title}, printing {}", b.revision + 1)),
                )
            },
        ),
        "Image/series-cover" => of_series(&|s| cover(s)),
        "Image/chapter-cover" => shown.book(asked).map_or_else(|| status(404), |(s, _)| cover(s)),
        "Reader/get-progress" => shown.place(asked),
        "Collection" | "ReadingList/lists" | "ReadingList/items" => json(&json!([])),
        route => route
            .strip_prefix("Series/")
            .and_then(|id| library.series(id.parse().ok()?))
            .filter(|s| shown.sees(s))
            .map_or_else(
                || status(404),
                |s| json(&json!({"id": s.id, "libraryId": s.section, "name": s.name})),
            ),
    }
}

fn cover(series: &Series) -> Reply {
    if series.cover {
        file(
            "image/png",
            [b"\x89PNG\r\n\x1a\n".as_slice(), series.id.to_string().as_bytes()].concat(),
        )
    } else {
        status(404)
    }
}
