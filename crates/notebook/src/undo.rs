use wordperch_contract::types::{NotePageKept, NotePageUndone};
use wordperch_store::{Connection, Error, Result};

use crate::model::{self, Block, Page, blocks, clip, kept_page};
use crate::plan::{Before, chapter};
use crate::record::{self, Touch};
use crate::{order, read};

const WORDS: usize = 200;

struct Undoing<'a> {
    change: &'a str,
    again: bool,
    page: Page,
    blocks: Vec<Block>,
    dirty: Vec<String>,
    removed: Vec<String>,
    kept: Vec<NotePageKept>,
    turned: bool,
}

impl Undoing<'_> {
    fn keep(&mut self, what: &str, block: Option<&str>) {
        if block.is_some() && self.kept.iter().any(|kept| kept.block.as_deref() == block) {
            return;
        }
        let text = match (what, block) {
            ("layout", _) => self.page.layout.clone(),
            ("kind", _) => self.page.kind.clone(),
            (_, None) => self.page.title.clone(),
            (_, Some(id)) => self
                .blocks
                .iter()
                .find(|block| block.id == id)
                .map_or_else(String::new, |block| clip(&block.content.text, WORDS)),
        };
        self.kept.push(NotePageKept {
            page: self.page.id.clone(),
            title: self.page.title.clone(),
            what: what.to_owned(),
            block: block.map(str::to_owned),
            text,
        });
    }

    fn find(&mut self, id: &str) -> Option<&mut Block> {
        self.blocks.iter_mut().find(|block| block.id == id)
    }

    fn wrote(&mut self, id: &str) {
        self.turned = true;
        if !self.dirty.iter().any(|known| known == id) {
            self.dirty.push(id.to_owned());
        }
    }

    fn untouched(&self) -> bool {
        let page = &self.page;
        [&page.title_change, &page.layout_change, &page.state_change]
            .iter()
            .all(|change| *change == self.change)
            && self
                .blocks
                .iter()
                .all(|block| block.content_change == self.change && block.order_change == self.change)
    }

    fn still(&self, before: &Before) -> bool {
        before.kind.as_ref().is_none_or(|was| was.became == self.page.kind)
    }

    fn unmake(&mut self, before: &Before, now: i64) -> bool {
        if !self.untouched() || !self.still(before) {
            self.keep("page", None);
            return false;
        }
        self.page.deleted_at = Some(now);
        self.turned = true;
        true
    }

    fn undelete(&mut self, before: &str) {
        self.page.deleted_at = None;
        before.clone_into(&mut self.page.state_change);
        self.turned = true;
    }

    fn page_parts(&mut self, before: &Before) {
        if let Some(was) = &before.title {
            if self.page.title_change == self.change {
                self.page.title.clone_from(&was.title);
                self.page.title_by = was.by;
                self.page.title_places.clone_from(&was.places);
                self.page.title_change.clone_from(&was.change);
                self.page.title_revision = self.page.revision + 1;
                self.turned = true;
            } else {
                self.keep("title", None);
            }
        }
        if let Some(was) = &before.layout {
            if self.page.layout_change == self.change {
                self.page.layout.clone_from(&was.layout);
                self.page.layout_by = was.by;
                self.page.layout_change.clone_from(&was.change);
                self.turned = true;
            } else {
                self.keep("layout", None);
            }
        }
        if let Some(was) = before.kind.as_ref().and_then(|was| was.kind.as_ref()) {
            if self.still(before) {
                self.page.kind.clone_from(was);
                self.turned = true;
            } else {
                self.keep("kind", None);
            }
        }
    }

    fn take_out(&mut self, added: &[String]) {
        for id in added {
            let Some(at) = self.blocks.iter().position(|block| block.id == *id) else {
                continue;
            };
            let own = self
                .blocks
                .get(at)
                .is_some_and(|block| block.content_change == self.change && block.order_change == self.change);
            if own {
                self.blocks.remove(at);
                self.removed.push(id.clone());
                self.turned = true;
            } else {
                self.keep("block", Some(id));
            }
        }
    }

    fn put_back(&mut self, db: &Connection, removed: &[Block], revision: i64) -> Result<()> {
        for was in removed {
            let here = self.blocks.iter().any(|block| block.id == was.id);
            if here || record::removed_later(db, &self.page.id, revision, &was.id)? {
                self.keep("block", Some(&was.id));
                continue;
            }
            self.set_down(was.clone());
        }
        Ok(())
    }

    fn free(&self, sort: &str) -> String {
        let at = self.blocks.partition_point(|other| other.sort.as_str() < sort);
        let taken = self.blocks.get(at).filter(|other| other.sort == sort);
        if taken.is_none() {
            return sort.to_owned();
        }
        let low = at.checked_sub(1).and_then(|before| self.blocks.get(before));
        order::between(low.map(|block| block.sort.as_str()), Some(sort))
    }

    fn contents(&mut self, changed: &[Block]) {
        for was in changed {
            let change = self.change;
            match self.find(&was.id) {
                Some(block) if block.content_change == change => {
                    block.content = was.content.clone();
                    block.content_change.clone_from(&was.content_change);
                    self.wrote(&was.id);
                }
                _ => self.keep("block", Some(&was.id)),
            }
        }
    }

    fn lift(&mut self, before: &Before) -> Vec<Block> {
        let mut lifted = Vec::new();
        for was in &before.moved {
            let own = |block: &Block| block.id == was.id && block.order_change == self.change;
            let Some(at) = self.blocks.iter().position(own) else {
                self.keep("block", Some(&was.id));
                continue;
            };
            let mut block = self.blocks.remove(at);
            block.sort.clone_from(&was.sort);
            block.order_change.clone_from(&was.change);
            lifted.push(block);
        }
        lifted
    }

    fn set_down(&mut self, mut block: Block) {
        block.sort = self.free(&block.sort);
        let at = self.blocks.partition_point(|other| other.sort < block.sort);
        self.wrote(&block.id);
        self.blocks.insert(at, block);
    }

    fn run(&mut self, db: &Connection, touch: &Touch, now: i64) -> Result<()> {
        let before = &touch.before;
        if self.page.deleted_at.is_some() {
            match &before.deleted {
                Some(was) if self.page.state_change == self.change => self.undelete(was),
                _ if before.made || before.deleted.is_some() => {}
                _ => self.keep("page", None),
            }
            return Ok(());
        }
        if before.made && self.unmake(before, now) {
            return Ok(());
        }
        self.page_parts(before);
        self.take_out(&before.added);
        let lifted = self.lift(before);
        if !self.again {
            self.put_back(db, &before.removed, touch.revision)?;
        }
        for block in lifted {
            self.set_down(block);
        }
        self.contents(&before.changed);
        Ok(())
    }

    fn save(&mut self, db: &Connection, reader: &str, now: i64) -> Result<()> {
        self.page.revision += 1;
        self.page.updated_at = now;
        self.page.chapter = chapter(&self.blocks);
        model::save_page(db, reader, &self.page)?;
        for id in &self.removed {
            model::remove_block(db, &self.page.id, id)?;
        }
        for block in &mut self.blocks {
            if self.dirty.contains(&block.id) {
                block.revision = self.page.revision;
                model::save_block(db, &self.page.id, block)?;
            }
        }
        Ok(())
    }
}

pub(crate) fn undo(db: &Connection, reader: &str, change: &str, now: i64) -> Result<NotePageUndone> {
    let missing = || Error::Failure("notebook_change_not_found");
    let again = record::one(db, reader, change)?
        .ok_or_else(missing)?
        .undone_at
        .is_some();
    let touches = record::touches(db, change)?;
    let mut kept = Vec::new();
    let mut turned = false;
    for touch in &touches {
        let Some(page) = kept_page(db, reader, &touch.page)? else {
            continue;
        };
        let mut undoing = Undoing {
            change,
            again,
            blocks: blocks(db, &page.id)?,
            page,
            dirty: Vec::new(),
            removed: Vec::new(),
            kept: Vec::new(),
            turned: false,
        };
        undoing.run(db, touch, now)?;
        if undoing.turned {
            undoing.save(db, reader, now)?;
        }
        turned |= undoing.turned;
        kept.append(&mut undoing.kept);
    }
    if turned || !again {
        record::undone(db, change, &kept, now)?;
    } else {
        kept = record::kept(db, change)?;
    }
    let (mut pages, mut removed) = (Vec::new(), Vec::new());
    for touch in &touches {
        match kept_page(db, reader, &touch.page)? {
            Some(page) if page.deleted_at.is_none() => pages.push(read::card(db, &page)?),
            Some(page) => removed.push(page.id),
            None => {}
        }
    }
    Ok(NotePageUndone {
        change: record::one(db, reader, change)?.ok_or_else(missing)?,
        pages,
        removed,
        kept,
    })
}
