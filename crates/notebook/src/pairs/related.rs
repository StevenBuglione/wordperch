use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use wordperch_contract::types::{NoteScrap, NoteSource};
use wordperch_core::utf16;
use wordperch_notebook_api::{OtherLine, Place, Ports, Recalled, Side};
use wordperch_store::{Connection, Result, Sqlite};

use crate::journal;
use crate::model::{Block, blocks, clip, kept_page};
use crate::recall;
use crate::tidy::scrap_source;

const ASKED: usize = 6;
const MOST: usize = 4;
const SHORTEST: usize = 5;
const PASSAGE: usize = 1_000;
const APART: [&str; 2] = ["story", "book"];

fn longest_words(scrap: &NoteScrap) -> Vec<String> {
    let text = format!("{} {}", scrap.text, scrap.quote);
    let mut words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= SHORTEST)
        .map(str::to_lowercase)
        .collect();
    words.sort_by_key(|word| Reverse(word.chars().count()));
    words.dedup();
    words
}

fn placed(source: &NoteSource) -> bool {
    source.href.is_some() && source.start.is_some() && source.end.is_some()
}

fn said_there(block: &Block) -> Option<(NoteSource, String)> {
    let source = block.content.sources.iter().find(|source| placed(source))?;
    (block.content.kind == "passage").then(|| (source.clone(), block.content.text.clone()))
}

struct Passages<'a> {
    db: &'a Connection,
    reader: &'a str,
    marked: HashMap<String, Vec<NoteScrap>>,
}

impl Passages<'_> {
    fn marked<P: Ports<Sqlite>>(&mut self, book: &str, block: &Block) -> Result<Option<(NoteSource, String)>> {
        if !self.marked.contains_key(book) {
            let scraps = journal::reached::<P>(self.db, self.reader, book)?;
            self.marked.insert(book.to_owned(), scraps);
        }
        let scraps = self.marked.get(book).into_iter().flatten();
        let used = |scrap: &&NoteScrap| {
            let mut sources = block.content.sources.iter();
            sources.any(|source| source.id.as_ref() == Some(&scrap.id) && placed(source))
        };
        let found = scraps.filter(used).find(|scrap| !utf16::is_blank(&scrap.quote));
        Ok(found.and_then(|scrap| {
            let sources = &block.content.sources;
            let source = sources.iter().find(|source| source.id.as_ref() == Some(&scrap.id))?;
            let edition = source.edition.as_deref()?;
            Some((scrap_source(book, edition, scrap), scrap.quote.clone()))
        }))
    }

    fn line<P: Ports<Sqlite>>(&mut self, found: &Recalled) -> Result<Option<OtherLine>> {
        let Some(book) = found.book.clone().filter(|book| found.rests_on == [book.clone()]) else {
            return Ok(None);
        };
        let page = kept_page(self.db, self.reader, &found.page)?;
        if page.is_none_or(|page| APART.contains(&page.kind.as_str())) {
            return Ok(None);
        }
        let held = blocks(self.db, &found.page)?;
        let Some(at) = held.iter().position(|block| block.id == found.block) else {
            return Ok(None);
        };
        let (Some(block), next) = (held.get(at), held.get(at + 1)) else {
            return Ok(None);
        };
        let passage = match said_there(block).or_else(|| next.and_then(said_there)) {
            Some(passage) => Some(passage),
            None => self.marked::<P>(&book, block)?,
        };
        let places: Vec<Place> = block.content.places.clone();
        let Some((source, quote)) = passage.filter(|_| !places.is_empty()) else {
            return Ok(None);
        };
        let own_words = block.content.kind != "passage";
        Ok(Some(OtherLine {
            title: P::title(self.db, &book)?,
            text: if own_words { found.text.clone() } else { String::new() },
            side: Side {
                page: found.page.clone(),
                block: found.block.clone(),
                book,
                source,
                quote: clip(&quote, PASSAGE),
            },
            places,
        }))
    }
}

pub(crate) fn related<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    ours: &[String],
    scraps: &[NoteScrap],
) -> Result<Vec<OtherLine>> {
    let mut passages = Passages {
        db,
        reader,
        marked: HashMap::new(),
    };
    let (mut lines, mut pages) = (Vec::new(), HashSet::new());
    let newest = scraps
        .iter()
        .rev()
        .filter(|scrap| !utf16::is_blank(&scrap.quote))
        .take(ASKED);
    for scrap in newest {
        for found in recall::related::<P>(db, reader, ours, &longest_words(scrap))? {
            if lines.len() == MOST {
                return Ok(lines);
            }
            if pages.contains(&found.page) {
                continue;
            }
            if let Some(line) = passages.line::<P>(&found)? {
                pages.insert(found.page);
                lines.push(line);
            }
        }
    }
    Ok(lines)
}
