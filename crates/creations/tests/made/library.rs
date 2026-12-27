use std::cell::RefCell;
use std::collections::BTreeMap;

use wordperch_creations_api::format::{Ask, ChoiceKind, Source};
use wordperch_creations_api::library::{Assistant, Drafted, Library, Reached, Row, Value, Wanted};
use wordperch_creations_api::run::{Asked, Because, Kept, Language, Pressed, Screen};

pub(crate) const SUNDAY: i64 = 20_814;

pub(crate) fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

pub(crate) fn row(values: &[(&str, Value)], reached: &[(&str, u32)]) -> Row {
    Row {
        values: values
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
        reached: reached
            .iter()
            .map(|(book, at)| Reached {
                book: (*book).to_owned(),
                at: *at,
            })
            .collect(),
    }
}

pub(crate) fn book(id: &str, title: &str, author: &str, minutes: i64, state: &str) -> Row {
    row(
        &[
            ("book", Value::Book(id.to_owned())),
            ("title", text(title)),
            ("author", text(author)),
            ("title-key", text(&title.to_lowercase())),
            ("author-key", text(&author.to_lowercase())),
            ("format", text("epub")),
            ("pages", Value::Number(minutes)),
            ("minutes", Value::Number(minutes)),
            ("state", text(state)),
        ],
        &[],
    )
}

#[derive(Debug, Default)]
pub(crate) struct MadeUp {
    pub(crate) books: Vec<Row>,
    pub(crate) shelves: BTreeMap<String, Vec<String>>,
    pub(crate) inside: Vec<(Source, Row)>,
    pub(crate) reach: BTreeMap<String, u32>,
    pub(crate) gone: Vec<Value>,
}

impl MadeUp {
    pub(crate) fn evening() -> Self {
        Self {
            books: vec![
                book("b1", "The Time Machine", "H. G. Wells", 170, "not-started"),
                book("b2", "Middlemarch", "George Eliot", 1_900, "not-started"),
                book("b3", "The Turn of the Screw", "Henry James", 175, "not-started"),
                book("b4", "Carmilla", "Sheridan Le Fanu", 120, "finished"),
                book(
                    "b5",
                    "The Yellow Wallpaper",
                    "Charlotte Perkins Gilman",
                    40,
                    "not-started",
                ),
            ],
            ..Self::default()
        }
    }

    pub(crate) fn moonstone(reach: u32) -> Self {
        let passage = |chapter: i64, at: u32, words: &str| {
            let values = [
                ("text", text(words)),
                ("chapter", Value::Number(chapter)),
                ("book", Value::Book("m1".to_owned())),
            ];
            (Source::Passages, row(&values, &[("m1", at)]))
        };
        Self {
            books: vec![book("m1", "The Moonstone", "Wilkie Collins", 1_200, "reading")],
            inside: vec![
                passage(1, 100, "The gardener said he had been in the greenhouse until dark."),
                passage(2, 200, "The cousin swore she never left the drawing room."),
                passage(3, 300, "The doctor admitted he had walked alone by the sands."),
            ],
            reach: BTreeMap::from([("m1".to_owned(), reach)]),
            ..Self::default()
        }
    }
}

impl Library for MadeUp {
    fn rows(&self, wanted: &Wanted<'_>) -> Vec<Row> {
        if *wanted.source == Source::Books {
            let on = wanted.shelf.as_ref().and_then(|shelf| self.shelves.get(shelf));
            let here =
                |row: &&Row| on.is_none_or(|ids| matches!(row.get("book"), Some(Value::Book(id)) if ids.contains(id)));
            return self.books.iter().filter(here).cloned().collect();
        }
        let fits = |row: &Row| {
            let book = wanted.book.clone().map(Value::Book);
            let chapter = wanted.chapter.map(Value::Number);
            book.is_none_or(|book| row.get("book") == Some(&book))
                && chapter.is_none_or(|chapter| row.get("chapter") == Some(&chapter))
        };
        let of = self
            .inside
            .iter()
            .filter(|(source, row)| source == wanted.source && fits(row));
        of.map(|(_, row)| row.clone()).collect()
    }

    fn reach(&self, book: &str) -> u32 {
        self.reach.get(book).copied().unwrap_or(0)
    }

    fn still_there(&self, _: ChoiceKind, chosen: &Value) -> bool {
        !self.gone.contains(chosen)
    }
}

#[derive(Debug, Default)]
pub(crate) struct Stand {
    pub(crate) answers: Vec<Vec<(&'static str, &'static str)>>,
    pub(crate) unsure: Vec<&'static str>,
    pub(crate) given: RefCell<Vec<String>>,
}

impl Assistant for Stand {
    fn carried(&self, _: &Ask, rows: &[Drafted]) -> Result<Vec<bool>, String> {
        let sure = |row: &Drafted| {
            row.get("claim")
                .is_some_and(|claim| !self.unsure.contains(&claim.as_str()))
        };
        Ok(rows.iter().map(sure).collect())
    }

    fn rows(&self, _: &Ask, about: &[String]) -> Result<Vec<Drafted>, String> {
        self.given.borrow_mut().extend_from_slice(about);
        let drafted = self.answers.iter().map(|answer| {
            let fields = answer
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
            fields.collect()
        });
        Ok(drafted.collect())
    }
}

pub(crate) fn asked<'a>(chosen: &'a BTreeMap<String, Value>, kept: &'a Kept, because: Because) -> Asked<'a> {
    Asked {
        today: SUNDAY,
        language: Language::English,
        chosen,
        kept,
        because,
        open_book: None,
        screen: Screen::Own,
    }
}

pub(crate) fn pressed(row: Option<Row>, typed: &[(&str, &str)]) -> Because {
    Because::Press(Pressed {
        row,
        typed: typed
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
    })
}
