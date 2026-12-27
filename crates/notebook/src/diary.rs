use wordperch_contract::types::{NoteBlockInput, NoteInsertBlock, NoteOperation, NotePageChangeOrigin, NoteSource};
use wordperch_core::utf16;
use wordperch_notebook_api::{
    Diary, DiaryEntry, DiaryKept, DiaryLine, DiaryState, DiaryWish, Edits, NewPage, Operation, Outcome, PageEdit,
    Place, Ports, Step,
};
use wordperch_store::{Connection, Error, Result, Sqlite};

use crate::apply::{room, weighed};
use crate::check;
use crate::model::{Block, blocks, kept_page, live_page};
use crate::record::{self, Weighed};
use crate::undo;

const LINE: usize = 20_000;
const SPARE_BLOCKS: usize = 5;
const SPARE_UNITS: usize = 200_000;
const PARTS: [&str; 5] = ["-title", "-day", "-line-1", "-line-2", "-line-3"];
const ENTRY: usize = 36;

fn entry_of(block: &str) -> Option<&str> {
    let mut ids = PARTS.iter().filter_map(|part| block.strip_suffix(part));
    ids.find(|id| id.len() == ENTRY)
}

fn state(db: &Connection, reader: &str, page: &str) -> Result<(DiaryState, Vec<Block>)> {
    let live = kept_page(db, reader, page)?.is_some_and(|page| page.deleted_at.is_none());
    if !live {
        return Ok((DiaryState::Gone, Vec::new()));
    }
    let held = blocks(db, page)?;
    let full = held.len() + SPARE_BLOCKS > check::BLOCKS || crate::plan::units(&held) + SPARE_UNITS > check::PAGE_UNITS;
    Ok((if full { DiaryState::Full } else { DiaryState::Open }, held))
}

pub(crate) fn diary(db: &Connection, reader: &str, page: &str) -> Result<Diary> {
    let (state, held) = state(db, reader, page)?;
    let mut entries: Vec<DiaryKept> = Vec::new();
    for block in &held {
        let Some(id) = entry_of(&block.id) else {
            continue;
        };
        if !entries.iter().any(|entry| entry.id == id) {
            entries.push(DiaryKept {
                id: id.to_owned(),
                lines: Vec::new(),
            });
        }
        if block.id.contains("-line-")
            && let Some(entry) = entries.iter_mut().find(|entry| entry.id == id)
        {
            entry.lines.push(block.content.text.clone());
        }
    }
    Ok(Diary { state, entries })
}

struct Writing<'a> {
    entry: &'a DiaryEntry,
    work: String,
    beginning: Place,
    before: Option<String>,
}

impl Writing<'_> {
    fn part(&self, part: &str, kind: &str, text: &str, sources: Option<Vec<NoteSource>>, place: Place) -> Operation {
        let block = NoteBlockInput {
            id: Some(format!("{}{part}", self.entry.id)),
            kind: kind.to_owned(),
            text: utf16::take(text, LINE).into_owned(),
            depth: None,
            fields: None,
            spans: None,
            sources,
        };
        Operation {
            operation: NoteOperation::Insert(NoteInsertBlock {
                r#type: "insert".to_owned(),
                block,
                after: None,
                before: self.before.clone(),
            }),
            places: vec![place],
        }
    }

    fn line(&self, part: &str, line: &DiaryLine) -> Operation {
        let Some(at) = &line.place else {
            return self.part(part, "passage", &line.text, None, self.beginning.clone());
        };
        let source = NoteSource {
            kind: "passage".to_owned(),
            id: None,
            thread: None,
            book: Some(self.work.clone()),
            edition: Some(at.edition.clone()),
            href: Some(at.href.clone()),
            start: Some(i64::from(at.start)),
            end: Some(i64::from(at.end)),
            chapter: at.chapter,
        };
        let place = Place {
            book: self.work.clone(),
            edition: at.edition.clone(),
            section: at.section,
            offset: at.end,
        };
        self.part(part, "passage", &line.text, Some(vec![source]), place)
    }

    fn operations(&self) -> Vec<Operation> {
        let [title, day, lines @ ..] = PARTS;
        let mut all = vec![
            self.part(title, "heading", &self.entry.title, None, self.beginning.clone()),
            self.part(day, "paragraph", &self.entry.day, None, self.beginning.clone()),
        ];
        let lines = lines.iter().zip(&self.entry.lines);
        all.extend(lines.map(|(part, line)| self.line(part, line)));
        all
    }
}

fn edits(operation: String, summary: Option<String>, step: Step) -> Edits {
    Edits {
        operation,
        origin: NotePageChangeOrigin::Tidy,
        summary,
        notice: None,
        steps: vec![step],
    }
}

fn applied(outcome: &Outcome) -> Result<()> {
    match outcome {
        Outcome::Applied(_) => Ok(()),
        Outcome::Conflict(_) => Err(Error::Internal("a diary entry met itself")),
    }
}

pub(crate) fn write<P: Ports<Sqlite>>(db: &Connection, reader: &str, wish: &DiaryWish<'_>, now: i64) -> Result<()> {
    let helped = Weighed {
        helped: true,
        ..Weighed::default()
    };
    if kept_page(db, reader, wish.page)?.is_none() {
        let page = NewPage {
            id: Some(wish.page.to_owned()),
            title: utf16::take(wish.name, 200).into_owned(),
            kind: None,
            book: None,
            layout: None,
            blocks: Vec::new(),
            places: Vec::new(),
        };
        let made = edits(format!("{}-page", wish.entry.id), None, Step::Make(page));
        applied(&weighed::<P>(db, reader, &made, helped, now)?)?;
    }
    let page = live_page(db, reader, wish.page)?;
    let work = P::work(db, &wish.entry.book)?;
    let here = P::here(db, reader, &work)?;
    let writing = Writing {
        entry: wish.entry,
        beginning: Place {
            book: work.clone(),
            edition: here.map_or_else(String::new, |here| here.edition),
            section: 0,
            offset: 0,
        },
        work,
        before: blocks(db, &page.id)?
            .into_iter()
            .map(|block| block.id)
            .find(|id| entry_of(id).is_some()),
    };
    let edit = PageEdit {
        page: page.id,
        revision: page.revision,
        operations: writing.operations(),
    };
    let summary = utf16::take(wish.summary, 500).into_owned();
    let about = Weighed {
        book: Some(&writing.work),
        ..helped
    };
    let added = edits(wish.entry.id.clone(), Some(summary), Step::Edit(edit));
    applied(&weighed::<P>(db, reader, &added, about, now)?)
}

pub(crate) fn has_room(db: &Connection, reader: &str) -> Result<bool> {
    room(db, reader, 1)
}

fn as_written(held: &[Block], entry: &str, change: &str, added: usize) -> bool {
    let ours = |block: &&Block| entry_of(&block.id) == Some(entry);
    let untouched = |block: &Block| block.content_change == change && block.order_change == change;
    let mut rest = held.iter().skip_while(|block| !ours(block)).peekable();
    let mut whole = 0;
    while let Some(block) = rest.next_if(ours) {
        if !untouched(block) {
            return false;
        }
        whole += 1;
    }
    whole == added && rest.peek().is_none_or(|next| entry_of(&next.id).is_some())
}

pub(crate) fn take_back(db: &Connection, reader: &str, entry: &str, now: i64) -> Result<bool> {
    let Some((change, _)) = record::asked_before(db, reader, entry)? else {
        return Ok(true);
    };
    for touch in record::touches(db, &change)? {
        let (state, held) = state(db, reader, &touch.page)?;
        let left = held.iter().any(|block| entry_of(&block.id) == Some(entry));
        if state == DiaryState::Gone || !left {
            continue;
        }
        if !as_written(&held, entry, &change, touch.before.added.len()) {
            return Ok(false);
        }
        undo::undo(db, reader, &change, now)?;
    }
    Ok(true)
}
