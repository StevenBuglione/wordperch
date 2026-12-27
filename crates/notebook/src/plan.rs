use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use wordperch_contract::types::{NoteAuthor, NoteBlockInput, NoteChangeBlock, NoteOperation, NotePageChangeOrigin};
use wordperch_core::utf16;
use wordperch_notebook_api::{NewPage, Operation, Place};
use wordperch_store::{Error, Result};

use crate::check::{self, INVALID};
use crate::model::{Block, Page};
use crate::order;
use crate::printed;

const READERS: Error = Error::Failure("notebook_written_by_reader");
const FULL: Error = Error::Failure("notebook_page_full");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct TitleWas {
    pub(crate) title: String,
    pub(crate) by: NoteAuthor,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) places: Vec<Place>,
    pub(crate) change: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct LayoutWas {
    pub(crate) layout: String,
    pub(crate) by: NoteAuthor,
    pub(crate) change: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct KindWas {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) kind: Option<String>,
    pub(crate) became: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Moved {
    pub(crate) id: String,
    pub(crate) sort: String,
    pub(crate) change: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Before {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) made: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) deleted: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) title: Option<TitleWas>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) layout: Option<LayoutWas>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) kind: Option<KindWas>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) added: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) removed: Vec<Block>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) changed: Vec<Block>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) moved: Vec<Moved>,
}

impl Before {
    pub(crate) fn recast(&self) -> bool {
        self.kind.as_ref().is_some_and(|was| was.kind.is_some())
    }
}

#[derive(Debug, Default)]
pub(crate) struct Clash {
    pub(crate) title: bool,
    pub(crate) blocks: Vec<String>,
    pub(crate) gone: Vec<String>,
}

impl Clash {
    pub(crate) const fn any(&self) -> bool {
        self.title || !self.blocks.is_empty() || !self.gone.is_empty()
    }

    fn block(&mut self, id: &str) {
        if !self.blocks.iter().any(|known| known == id) {
            self.blocks.push(id.to_owned());
        }
    }

    fn missing(&mut self, id: &str) {
        if !self.gone.iter().any(|known| known == id) {
            self.gone.push(id.to_owned());
        }
    }
}

pub(crate) struct Plan {
    pub(crate) page: Page,
    pub(crate) blocks: Vec<Block>,
    pub(crate) clash: Clash,
    was: Option<(Page, Vec<Block>)>,
    base: i64,
    origin: NotePageChangeOrigin,
}

pub(crate) struct Finished {
    pub(crate) page: Page,
    pub(crate) before: Before,
    pub(crate) written: Vec<Block>,
}

pub(crate) fn units(blocks: &[Block]) -> usize {
    let one = |block: &Block| {
        let words = |value: &serde_json::Value| value.to_string().len();
        utf16::utf16_len(&block.content.text) + block.content.fields.values().map(words).sum::<usize>()
    };
    blocks.iter().map(one).sum()
}

impl Plan {
    pub(crate) fn make(
        db: &Connection,
        page: &NewPage,
        book: Option<String>,
        origin: NotePageChangeOrigin,
        now: i64,
    ) -> Result<Self> {
        let author = check::author(origin);
        let mut title_places = Vec::new();
        check::placed(
            &mut title_places,
            &page.places,
            check::by_agent(origin) && book.is_some(),
        )?;
        let mut plan = Self {
            page: Page {
                id: check::page_id(page.id.as_deref())?,
                book,
                kind: check::kind(page.kind.as_deref())?,
                author,
                title: check::title(&page.title)?,
                title_by: author,
                title_places,
                title_revision: 0,
                title_change: String::new(),
                layout: check::layout(page.layout.as_deref().unwrap_or("plain"))?,
                layout_by: author,
                layout_change: String::new(),
                chapter: None,
                revision: 0,
                created_at: now,
                updated_at: now,
                deleted_at: None,
                state_change: String::new(),
            },
            blocks: Vec::new(),
            clash: Clash::default(),
            was: None,
            base: 0,
            origin,
        };
        for draft in &page.blocks {
            plan.insert(db, &draft.block, None, None, &draft.places)?;
        }
        if plan.clash.any() {
            return Err(INVALID);
        }
        Ok(plan)
    }

    pub(crate) fn edit(page: Page, blocks: Vec<Block>, base: i64, origin: NotePageChangeOrigin) -> Result<Self> {
        if base > page.revision {
            return Err(INVALID);
        }
        Ok(Self {
            was: Some((page.clone(), blocks.clone())),
            page,
            blocks,
            clash: Clash::default(),
            base,
            origin,
        })
    }

    fn tidying(&self) -> bool {
        self.origin == NotePageChangeOrigin::Tidy
    }

    pub(crate) fn delete(&mut self, now: i64) -> Result<()> {
        let readers = |by: NoteAuthor| by == NoteAuthor::Reader;
        let theirs = readers(self.page.author)
            || readers(self.page.title_by)
            || readers(self.page.layout_by)
            || self.blocks.iter().any(|block| readers(block.content.author));
        if self.tidying() && theirs {
            return Err(READERS);
        }
        self.page.deleted_at = Some(now);
        Ok(())
    }

    pub(crate) fn run(&mut self, db: &Connection, operation: &Operation) -> Result<()> {
        let places = operation.places.as_slice();
        match &operation.operation {
            NoteOperation::Insert(op) => self.insert(db, &op.block, op.after.as_deref(), op.before.as_deref(), places),
            NoteOperation::Change(op) => self.change(db, op, places),
            NoteOperation::Move(op) => self.shift(&op.block, op.after.as_deref(), op.before.as_deref()),
            NoteOperation::Remove(op) => {
                if let Some(at) = self.open(&op.block)? {
                    self.blocks.remove(at);
                }
                Ok(())
            }
            NoteOperation::Title(op) => self.title(&op.title, places),
            NoteOperation::Layout(op) => self.layout(&op.layout),
            NoteOperation::Kind(op) => self.recast(&op.kind),
        }
    }

    fn at(&self, id: &str) -> Option<usize> {
        self.blocks.iter().position(|block| block.id == id)
    }

    fn open(&mut self, id: &str) -> Result<Option<usize>> {
        let Some((at, block)) = self.blocks.iter().enumerate().find(|(_, block)| block.id == id) else {
            self.clash.missing(id);
            return Ok(None);
        };
        if self.tidying() && block.content.author == NoteAuthor::Reader {
            return Err(READERS);
        }
        if block.revision > self.base {
            self.clash.block(id);
            return Ok(None);
        }
        Ok(Some(at))
    }

    fn slot(&mut self, after: Option<&str>, before: Option<&str>) -> Result<Option<usize>> {
        let (anchor, past) = match (after, before) {
            (Some(_), Some(_)) => return Err(INVALID),
            (None, None) => return Ok(Some(self.blocks.len())),
            (Some(after), None) => (after, 1),
            (None, Some(before)) => (before, 0),
        };
        let found = self.at(anchor);
        if found.is_none() {
            self.clash.missing(anchor);
        }
        Ok(found.map(|at| at + past))
    }

    fn key(&self, slot: usize) -> String {
        let low = slot.checked_sub(1).and_then(|before| self.blocks.get(before));
        let high = self.blocks.get(slot);
        order::between(low.map(|b| b.sort.as_str()), high.map(|b| b.sort.as_str()))
    }

    fn needs_place(&self, sources: &[wordperch_contract::types::NoteSource]) -> bool {
        check::by_agent(self.origin) && (self.page.book.is_some() || sources.iter().any(|s| s.book.is_some()))
    }

    fn insert(
        &mut self,
        db: &Connection,
        input: &NoteBlockInput,
        after: Option<&str>,
        before: Option<&str>,
        places: &[Place],
    ) -> Result<()> {
        let id = check::block_id(input.id.as_deref())?;
        let mut content = check::drafted(input, check::author(self.origin))?;
        printed::content(db, &mut content)?;
        let needed = self.needs_place(&content.sources);
        check::placed(&mut content.places, places, needed)?;
        if self.at(&id).is_some() {
            self.clash.block(&id);
            return Ok(());
        }
        let Some(slot) = self.slot(after, before)? else {
            return Ok(());
        };
        let sort = self.key(slot);
        self.blocks.insert(
            slot,
            Block {
                id,
                sort,
                content,
                revision: 0,
                content_change: String::new(),
                order_change: String::new(),
            },
        );
        Ok(())
    }

    fn change(&mut self, db: &Connection, op: &NoteChangeBlock, places: &[Place]) -> Result<()> {
        let Some(at) = self.open(&op.block)? else {
            return Ok(());
        };
        let Some(was) = self.blocks.get(at).map(|block| block.content.clone()) else {
            return Ok(());
        };
        let mut content = was.clone();
        if let Some(kind) = &op.kind {
            kind.clone_into(&mut content.kind);
        }
        if let Some(text) = &op.text {
            text.clone_into(&mut content.text);
            content.spans.clear();
        }
        if let Some(depth) = op.depth {
            content.depth = depth;
        }
        if op.fields.is_some() {
            content.fields = check::fields(op.fields.as_ref());
        }
        if let Some(spans) = &op.spans {
            spans.clone_into(&mut content.spans);
        }
        if let Some(sources) = &op.sources {
            sources.clone_into(&mut content.sources);
        }
        let mut content = check::settled(content)?;
        printed::content(db, &mut content)?;
        let needed = self.needs_place(&content.sources);
        check::placed(&mut content.places, places, needed)?;
        if content != was && !check::by_agent(self.origin) {
            content.author = NoteAuthor::Reader;
        }
        if let Some(block) = self.blocks.get_mut(at) {
            block.content = content;
        }
        Ok(())
    }

    fn shift(&mut self, id: &str, after: Option<&str>, before: Option<&str>) -> Result<()> {
        if after == Some(id) || before == Some(id) {
            return Err(INVALID);
        }
        let Some(at) = self.open(id)? else {
            return Ok(());
        };
        let mut block = self.blocks.remove(at);
        let slot = self.slot(after, before)?;
        if slot.is_some_and(|slot| slot != at) {
            block.sort = self.key(slot.unwrap_or(at));
        }
        self.blocks.insert(slot.unwrap_or(at), block);
        Ok(())
    }

    fn title(&mut self, title: &str, places: &[Place]) -> Result<()> {
        if self.tidying() && self.page.title_by == NoteAuthor::Reader {
            return Err(READERS);
        }
        let title = check::title(title)?;
        let needed = self.needs_place(&[]);
        check::placed(&mut self.page.title_places, places, needed)?;
        if self.page.title_revision > self.base {
            self.clash.title = true;
            return Ok(());
        }
        if title != self.page.title && !check::by_agent(self.origin) {
            self.page.title_by = NoteAuthor::Reader;
        }
        self.page.title = title;
        Ok(())
    }

    fn layout(&mut self, layout: &str) -> Result<()> {
        if self.tidying() && self.page.layout_by == NoteAuthor::Reader {
            return Err(READERS);
        }
        let layout = check::layout(layout)?;
        if layout != self.page.layout && !check::by_agent(self.origin) {
            self.page.layout_by = NoteAuthor::Reader;
        }
        self.page.layout = layout;
        Ok(())
    }

    fn recast(&mut self, kind: &str) -> Result<()> {
        if self.tidying() {
            return Err(READERS);
        }
        self.page.kind = check::recast(&self.page.kind, kind)?;
        Ok(())
    }

    fn check_size(&self) -> Result<()> {
        let was = self.was.as_ref().map_or(&[][..], |(_, blocks)| blocks);
        let count = self.blocks.len() > check::BLOCKS && self.blocks.len() > was.len();
        let now = units(&self.blocks);
        if count || (now > check::PAGE_UNITS && now > units(was)) {
            return Err(FULL);
        }
        Ok(())
    }

    pub(crate) fn finish(mut self, change: &str, now: i64) -> Result<Finished> {
        self.check_size()?;
        let revision = self.page.revision + 1;
        let (was, old) = self
            .was
            .take()
            .map_or_else(|| (None, Vec::new()), |(page, blocks)| (Some(page), blocks));
        let mut before = Before {
            made: was.is_none(),
            ..Before::default()
        };
        self.mark_page(was.as_ref(), &mut before, change, revision);
        let mut written = Vec::new();
        for block in &mut self.blocks {
            let old = old.iter().find(|old| old.id == block.id);
            if mark_block(block, old, &mut before, change) {
                block.revision = revision;
                written.push(block.clone());
            }
        }
        before.removed = old
            .into_iter()
            .filter(|old| !self.blocks.iter().any(|block| block.id == old.id))
            .collect();
        self.page.chapter = chapter(&self.blocks);
        self.page.revision = revision;
        self.page.updated_at = now;
        Ok(Finished {
            page: self.page,
            before,
            written,
        })
    }

    fn mark_page(&mut self, was: Option<&Page>, before: &mut Before, change: &str, revision: i64) {
        let page = &mut self.page;
        let titled = |was: &Page| {
            (&was.title, was.title_by, &was.title_places) != (&page.title, page.title_by, &page.title_places)
        };
        if was.is_none_or(titled) {
            before.title = was.map(|was| TitleWas {
                title: was.title.clone(),
                by: was.title_by,
                places: was.title_places.clone(),
                change: was.title_change.clone(),
            });
            change.clone_into(&mut page.title_change);
            page.title_revision = revision;
        }
        if was.is_none_or(|was| (&was.layout, was.layout_by) != (&page.layout, page.layout_by)) {
            before.layout = was.map(|was| LayoutWas {
                layout: was.layout.clone(),
                by: was.layout_by,
                change: was.layout_change.clone(),
            });
            change.clone_into(&mut page.layout_change);
        }
        if was.is_none_or(|was| was.kind != page.kind) {
            before.kind = Some(KindWas {
                kind: was.map(|was| was.kind.clone()),
                became: page.kind.clone(),
            });
        }
        if was.is_none_or(|was| was.deleted_at != page.deleted_at) {
            before.deleted = was.map(|was| was.state_change.clone());
            change.clone_into(&mut page.state_change);
        }
    }
}

pub(crate) fn chapter(blocks: &[Block]) -> Option<i64> {
    blocks.iter().filter_map(|block| block.content.chapter()).min()
}

fn mark_block(block: &mut Block, old: Option<&Block>, before: &mut Before, change: &str) -> bool {
    let Some(old) = old else {
        before.added.push(block.id.clone());
        change.clone_into(&mut block.content_change);
        change.clone_into(&mut block.order_change);
        return true;
    };
    old.content_change.clone_into(&mut block.content_change);
    old.order_change.clone_into(&mut block.order_change);
    block.revision = old.revision;
    let (changed, moved) = (old.content != block.content, old.sort != block.sort);
    if changed {
        before.changed.push(old.clone());
        change.clone_into(&mut block.content_change);
    }
    if moved {
        before.moved.push(Moved {
            id: old.id.clone(),
            sort: old.sort.clone(),
            change: old.order_change.clone(),
        });
        change.clone_into(&mut block.order_change);
    }
    changed || moved
}
