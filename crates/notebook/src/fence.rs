use std::collections::HashMap;

use wordperch_contract::types::{NotePage, NotePageLink};
use wordperch_notebook_api::{Place, Ports, Spot};
use wordperch_store::{Connection, Error, Result, Sqlite};

use crate::model::{Block, blocks, kept_page, live_page};
use crate::read;

pub(crate) struct Fence<'a> {
    db: &'a Connection,
    reader: &'a str,
    private: HashMap<String, bool>,
    here: HashMap<String, Option<Place>>,
    carried: HashMap<Place, Option<Spot>>,
}

impl<'a> Fence<'a> {
    pub(crate) fn new(db: &'a Connection, reader: &'a str) -> Self {
        Self {
            db,
            reader,
            private: HashMap::new(),
            here: HashMap::new(),
            carried: HashMap::new(),
        }
    }

    pub(crate) fn private<P: Ports<Sqlite>>(&mut self, book: &str) -> Result<bool> {
        if let Some(known) = self.private.get(book) {
            return Ok(*known);
        }
        let private = P::private(self.db, self.reader, book)?;
        self.private.insert(book.to_owned(), private);
        Ok(private)
    }

    fn here<P: Ports<Sqlite>>(&mut self, book: &str) -> Result<Option<Place>> {
        if let Some(known) = self.here.get(book) {
            return Ok(known.clone());
        }
        let here = P::here(self.db, self.reader, book)?;
        self.here.insert(book.to_owned(), here.clone());
        Ok(here)
    }

    fn reached<P: Ports<Sqlite>>(&mut self, place: &Place) -> Result<bool> {
        if self.private::<P>(&place.book)? {
            return Ok(false);
        }
        let Some(here) = self.here::<P>(&place.book)? else {
            return Ok(false);
        };
        if here.edition == place.edition {
            return Ok(place.spot() <= here.spot());
        }
        let carried = if let Some(known) = self.carried.get(place) {
            *known
        } else {
            let found = P::carried(self.db, place, &here.edition)?;
            self.carried.insert(place.clone(), found);
            found
        };
        Ok(carried.is_some_and(|spot| spot <= here.spot()))
    }

    pub(crate) fn open<P: Ports<Sqlite>>(&mut self, places: &[Place]) -> Result<bool> {
        for place in places {
            if !self.reached::<P>(place)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(crate) fn shown<P: Ports<Sqlite>>(&mut self, block: &Block) -> Result<bool> {
        for source in &block.content.sources {
            if let Some(book) = &source.book
                && self.private::<P>(book)?
            {
                return Ok(false);
            }
        }
        self.open::<P>(&block.content.places)
    }

    fn titled<P: Ports<Sqlite>>(&mut self, link: &NotePageLink) -> Result<bool> {
        if let Some(book) = &link.book
            && self.private::<P>(book)?
        {
            return Ok(false);
        }
        let page = kept_page(self.db, self.reader, &link.page)?;
        page.map_or(Ok(false), |page| self.open::<P>(&page.title_places))
    }

    fn said<P: Ports<Sqlite>>(&mut self, link: &NotePageLink) -> Result<bool> {
        if !self.titled::<P>(link)? {
            return Ok(false);
        }
        let held = blocks(self.db, &link.page)?;
        held.iter()
            .find(|block| block.id == link.block)
            .map_or(Ok(false), |block| self.shown::<P>(block))
    }
}

pub(crate) fn reaches<P: Ports<Sqlite>>(db: &Connection, reader: &str, place: &Place) -> Result<bool> {
    Fence::new(db, reader).reached::<P>(place)
}

pub(crate) fn readable<P: Ports<Sqlite>>(db: &Connection, reader: &str, id: &str) -> Result<NotePage> {
    let mut fence = Fence::new(db, reader);
    let page = live_page(db, reader, id)?;
    if let Some(book) = &page.book
        && fence.private::<P>(book)?
    {
        return Err(Error::Failure("intelligence_book_private"));
    }
    let mut shown = Vec::new();
    for block in blocks(db, id)? {
        if fence.shown::<P>(&block)? {
            shown.push(block);
        }
    }
    let whole = read::page(db, reader, id)?;
    let mut card = read::bare(&page);
    card.chapter = crate::plan::chapter(&shown);
    card.preview = read::previewed(shown.iter().map(|block| block.content.text.as_str()));
    if !fence.open::<P>(&page.title_places)? {
        card.title.clear();
    }
    let (mut links, mut linked_from) = (Vec::new(), Vec::new());
    for link in whole.links {
        if shown.iter().any(|block| block.id == link.block) && fence.titled::<P>(&link)? {
            links.push(link);
        }
    }
    for link in whole.linked_from {
        if fence.said::<P>(&link)? {
            linked_from.push(link);
        }
    }
    Ok(NotePage {
        page: card,
        chapter_titles: Vec::new(),
        pairs: Vec::new(),
        blocks: shown.iter().map(Block::wire).collect(),
        links,
        linked_from,
        shown_as: whole.shown_as,
    })
}
