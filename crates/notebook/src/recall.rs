use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use rusqlite::Row;
use serde_json::Value;
use wordperch_contract::types::NoteAuthor;
use wordperch_core::utf16;
use wordperch_notebook_api::{Place, Ports, Recall, Recalled};
use wordperch_store::{Connection, Result, Sqlite};

use crate::fence::Fence;
use crate::model::{self, Block, block_row, blocks, clip, json, written};
use crate::read::{books_with_pages, line_with};

const WORDS: usize = 12;
const LINES: usize = 120;
const TITLES: usize = 24;
const OF_ONE_PAGE: usize = 3;
const MOST: usize = 6;
const LINE: usize = 240;
const SHARED: usize = 2;
const RELATED: usize = 12;

fn stem(word: &str) -> &str {
    let long = |rest: &&str| rest.chars().count() >= 4;
    let endings = ["ing", "ed", "es", "s"];
    let cut = endings.iter().find_map(|end| word.strip_suffix(end).filter(long));
    cut.unwrap_or(word)
}

fn stems(words: &[String]) -> Vec<String> {
    let mut stems: Vec<String> = Vec::new();
    for word in words {
        let word = word.to_lowercase();
        let word = stem(&word);
        if word.chars().count() >= 3 && !stems.iter().any(|known| known == word) {
            stems.push(word.to_owned());
        }
    }
    stems.truncate(WORDS);
    stems
}

fn any_of(stems: &[String]) -> String {
    let quoted = stems.iter().map(|word| format!("\"{}\"", word.replace('"', "\"\"")));
    quoted.collect::<Vec<_>>().join(" OR ")
}

fn starts_a_word(text: &str, stem: &str) -> bool {
    text.match_indices(stem).any(|(at, _)| {
        let before = text.get(..at).and_then(|text| text.chars().next_back());
        !before.is_some_and(char::is_alphanumeric)
    })
}

fn words_of(block: &Block) -> Option<Cow<'_, str>> {
    let text = utf16::trim(&block.content.text);
    let answer = block.content.fields.get("answer").and_then(Value::as_str);
    match answer.map(utf16::trim).filter(|answer| !answer.is_empty()) {
        Some(answer) if block.content.kind == "prompt" => Some(format!("{text} {answer}").into()),
        _ if text.is_empty() || text.ends_with('?') => None,
        _ => Some(text.into()),
    }
}

struct Page {
    id: String,
    book: Option<String>,
    title: String,
    title_places: Vec<Place>,
    updated_at: i64,
}

const PAGE: &str = "p.id, p.book_id, p.title, p.title_places, p.updated_at";
const OPEN: &str = "(p.book_id IS NULL OR p.book_id NOT IN (SELECT value FROM json_each(?)))";
const PAGE_AFTER_BLOCK: usize = 13;

fn page_row(r: &Row<'_>, from: usize) -> rusqlite::Result<Page> {
    Ok(Page {
        id: r.get(from)?,
        book: r.get(from + 1)?,
        title: r.get(from + 2)?,
        title_places: json(r, from + 3)?,
        updated_at: r.get(from + 4)?,
    })
}

struct Asked<'a, P> {
    stems: Vec<String>,
    work: Option<String>,
    shut: String,
    least: usize,
    fence: Fence<'a>,
    sources: HashMap<String, Option<Rc<Source>>>,
    db: &'a Connection,
    ports: std::marker::PhantomData<P>,
}

struct Source {
    page: Page,
    title: String,
    own: bool,
}

struct Found {
    line: Recalled,
    order: (Reverse<usize>, bool, Reverse<usize>, Reverse<i64>, String, String),
}

impl<P: Ports<Sqlite>> Asked<'_, P> {
    fn source(&mut self, page: Page) -> Result<Option<Rc<Source>>> {
        if let Some(known) = self.sources.get(&page.id) {
            return Ok(known.clone());
        }
        let id = page.id.clone();
        let source = self.opened(page)?.map(Rc::new);
        self.sources.insert(id, source.clone());
        Ok(source)
    }

    fn opened(&mut self, page: Page) -> Result<Option<Source>> {
        if let Some(book) = &page.book
            && self.fence.private::<P>(book)?
        {
            return Ok(None);
        }
        let of = page.book.as_ref().map(|book| P::work(self.db, book)).transpose()?;
        let own = of == self.work;
        let told = (own || !page.title_places.is_empty()) && self.fence.open::<P>(&page.title_places)?;
        let title = if told { page.title.clone() } else { String::new() };
        Ok(Some(Source { page, title, own }))
    }

    fn under_a_title(&mut self, reader: &str, wanted: &str, found: &mut Vec<Found>) -> Result<()> {
        let mut statement = self.db.prepare_cached(&format!(
            "SELECT {PAGE} FROM notebook_page_search s CROSS JOIN notebook_page p ON p.row=s.rowid
             WHERE notebook_page_search MATCH ? AND p.principal_id=? AND p.deleted_at IS NULL AND {OPEN}
             ORDER BY s.rank"
        ))?;
        let mut rows = statement.query([wanted, reader, &self.shut])?;
        let mut seen = 0;
        while seen < TITLES
            && let Some(r) = rows.next()?
        {
            let Some(source) = self.source(page_row(r, 0)?)? else {
                continue;
            };
            if source.title.is_empty() {
                continue;
            }
            seen += 1;
            self.of_the_page(&source, found)?;
        }
        Ok(())
    }

    fn of_the_page(&mut self, source: &Rc<Source>, found: &mut Vec<Found>) -> Result<()> {
        for block in blocks(self.db, &source.page.id)? {
            if self.may_show(source, &block)? {
                found.extend(self.matched(source, &block));
            }
        }
        Ok(())
    }

    fn in_a_line(&mut self, reader: &str, wanted: &str, found: &mut Vec<Found>) -> Result<()> {
        let mut statement = self.db.prepare_cached(&format!(
            "SELECT {}, {PAGE} FROM notebook_block_search s CROSS JOIN notebook_block b ON b.row=s.rowid
             CROSS JOIN notebook_page p ON p.id=b.page_id
             WHERE notebook_block_search MATCH ? AND p.principal_id=? AND p.deleted_at IS NULL AND {OPEN}
             ORDER BY s.rank",
            model::BLOCK
        ))?;
        let mut rows = statement.query([wanted, reader, &self.shut])?;
        let mut seen = 0;
        while seen < LINES
            && let Some(r) = rows.next()?
        {
            let Some(source) = self.source(page_row(r, PAGE_AFTER_BLOCK)?)? else {
                continue;
            };
            let block = block_row(r)?;
            if self.may_show(&source, &block)? {
                seen += 1;
                found.extend(self.matched(&source, &block));
            }
        }
        Ok(())
    }

    fn may_show(&mut self, source: &Source, block: &Block) -> Result<bool> {
        let may_leave_its_book = source.own || !block.content.places.is_empty();
        Ok(may_leave_its_book && self.fence.shown::<P>(block)?)
    }

    fn matched(&self, source: &Source, block: &Block) -> Option<Found> {
        let text = words_of(block)?;
        let (title, low) = (source.title.to_lowercase(), text.to_lowercase());
        let said = |stem: &&String| starts_a_word(&low, stem);
        let named = |stem: &&String| said(stem) || starts_a_word(&title, stem);
        let (in_text, in_all) = (
            self.stems.iter().filter(said).count(),
            self.stems.iter().filter(named).count(),
        );
        if in_all < self.least {
            return None;
        }
        let mut rests_on: BTreeSet<String> = source.page.book.iter().cloned().collect();
        rests_on.extend(block.content.places.iter().map(|place| place.book.clone()));
        rests_on.extend(block.content.sources.iter().filter_map(|source| source.book.clone()));
        let page = &source.page;
        Some(Found {
            line: Recalled {
                page: page.id.clone(),
                title: source.title.clone(),
                block: block.id.clone(),
                text: line_with(&text, &self.stems).unwrap_or_else(|| clip(&text, LINE)),
                by_reader: block.content.author == NoteAuthor::Reader,
                book: page.book.clone(),
                chapter: block.content.chapter(),
                rests_on: rests_on.into_iter().collect(),
            },
            order: (
                Reverse(in_all),
                !source.own,
                Reverse(in_text),
                Reverse(page.updated_at),
                page.id.clone(),
                block.sort.clone(),
            ),
        })
    }
}

struct Within<'a> {
    work: Option<String>,
    shut: &'a [String],
    least: usize,
}

fn search<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    stems: Vec<String>,
    within: Within<'_>,
) -> Result<Vec<Found>> {
    if stems.is_empty() {
        return Ok(Vec::new());
    }
    let wanted = any_of(&stems);
    let mut fence = Fence::new(db, reader);
    let mut shut = within.shut.to_vec();
    for book in books_with_pages(db, reader)? {
        if fence.private::<P>(&book)? {
            shut.push(book);
        }
    }
    let mut asked = Asked::<P> {
        least: within.least,
        stems,
        work: within.work,
        shut: written(&shut)?,
        fence,
        sources: HashMap::new(),
        db,
        ports: std::marker::PhantomData,
    };
    let mut found = Vec::new();
    asked.under_a_title(reader, &wanted, &mut found)?;
    asked.in_a_line(reader, &wanted, &mut found)?;
    found.sort_by(|a, b| a.order.cmp(&b.order));
    found.dedup_by(|a, b| a.order == b.order && a.line.block == b.line.block);
    let mut of_page: HashMap<String, usize> = HashMap::new();
    found.retain(|found| {
        let held = of_page.entry(found.line.page.clone()).or_default();
        *held += 1;
        *held <= OF_ONE_PAGE
    });
    Ok(found)
}

fn lines(found: Vec<Found>, most: usize) -> Vec<Recalled> {
    found.into_iter().take(most).map(|found| found.line).collect()
}

pub(crate) fn recalled<P: Ports<Sqlite>>(db: &Connection, reader: &str, recall: &Recall) -> Result<Vec<Recalled>> {
    let stems = stems(&recall.words);
    let within = Within {
        work: recall.book.as_ref().map(|book| P::work(db, book)).transpose()?,
        shut: &[],
        least: stems.len().div_ceil(2),
    };
    Ok(lines(search::<P>(db, reader, stems, within)?, MOST))
}

pub(crate) fn related<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    ours: &[String],
    words: &[String],
) -> Result<Vec<Recalled>> {
    let within = Within {
        work: None,
        shut: ours,
        least: SHARED,
    };
    Ok(lines(search::<P>(db, reader, stems(words), within)?, RELATED))
}
