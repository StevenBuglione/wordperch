use wordperch_contract::types as t;
use wordperch_creations_api::format::Deed;
use wordperch_creations_api::run::{Around, Change, Kept, Language};
use wordperch_creations_api::{Creation, Creations as _};
use wordperch_helpers_api::{Allowed, Cause, Diary, Helper, Helpers as _, Noted, Outcome, Settle, Settled, Wrote};
use wordperch_library_api::notes::Notes as _;
use wordperch_notebook_api::{DiaryEntry, DiaryLine, DiaryPlace, DiaryState, DiaryWish, Notebook as _, Ports as _};
use wordperch_reading_api::marks::MarksCalls as _;
use wordperch_reading_api::position::Position as _;
use wordperch_reading_api::stats::{Finish, StatsCalls as _};
use wordperch_store::{Connection, Error, Result, uuid};

use super::pages::zone;
use super::shelving;
use super::told::{Here, Said};
use crate::{Ports, Services};

const SHOWN: usize = 3;

pub(super) fn writes(creation: &Creation) -> bool {
    let mut thens = creation.rules.iter().flat_map(|rule| &rule.then);
    thens.any(|then| matches!(then.does, Deed::Write { .. }))
}

fn placed<S: Services>(db: &Connection, principal: &str, id: &str) -> Result<Option<DiaryPlace>> {
    let Some((note, edition)) = S::LibraryNotes::one(db, principal, id)? else {
        return Ok(None);
    };
    if note.placement.is_some() {
        return Ok(None);
    }
    let sections = S::ReadingPosition::section_hrefs(db, &edition)?;
    let section = sections.iter().position(|href| *href == note.href);
    Ok(section.and_then(|at| i32::try_from(at).ok()).map(|section| DiaryPlace {
        edition,
        section,
        href: note.href,
        start: note.start,
        end: note.end,
        chapter: note.chapter.map(i64::from),
    }))
}

fn lines<S: Services>(db: &Connection, principal: &str, book: &str, most: usize) -> Result<Vec<DiaryLine>> {
    if most == 0 {
        return Ok(Vec::new());
    }
    let mut notes = S::LibraryNotes::for_book(db, principal, book)?;
    notes.retain(|note| note.author.is_none() && !note.quote.trim().is_empty());
    notes.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
    let newest = notes.split_off(notes.len().saturating_sub(most));
    let line = |note: wordperch_library_api::notes::Note| {
        Ok(DiaryLine {
            place: placed::<S>(db, principal, &note.id)?,
            text: note.quote.trim().to_owned(),
        })
    };
    newest.into_iter().map(line).collect()
}

struct Wish {
    page: String,
    name: String,
    entry: DiaryEntry,
    summary: String,
}

struct Wanted {
    book: String,
    lines: usize,
    at: i64,
}

fn wanted(settle: &Settle<'_>) -> Option<Wanted> {
    let (Outcome::Ran(changes), Cause::Event(happened)) = (&settle.outcome, settle.cause) else {
        return None;
    };
    changes.iter().find_map(|change| match change {
        Change::Write { book, lines } => Some(Wanted {
            book: book.clone(),
            lines: *lines,
            at: happened.at,
        }),
        Change::Put { .. }
        | Change::Set { .. }
        | Change::Message { .. }
        | Change::Join { .. }
        | Change::Shelve { .. }
        | Change::Send { .. } => None,
    })
}

fn only_marked_again<S: Services>(db: &Connection, principal: &str, diary: &Diary, wanted: &Wanted) -> Result<bool> {
    let Some(last) = diary.noted.iter().find(|noted| noted.book == wanted.book) else {
        return Ok(false);
    };
    let since = Finish {
        at: last.at,
        place: last.place.as_deref(),
    };
    Ok(!S::ReadingStats::read_again(db, principal, &wanted.book, since)?)
}

fn leave_out(outcome: &mut Outcome) {
    if let Outcome::Ran(changes) = outcome {
        changes.retain(|change| !matches!(change, Change::Write { .. }));
    }
}

enum Paper {
    Open(String),
    Closed(Around<'static>),
}

fn paper<S: Services>(db: &Connection, principal: &str, diary: &Diary) -> Result<Paper> {
    Ok(match &diary.page {
        None if S::Notebook::has_room_for_a_page(db, principal)? => Paper::Open(uuid()?),
        None => Paper::Closed(Around::PageFull),
        Some(page) => match S::Notebook::diary(db, principal, page)?.state {
            DiaryState::Open => Paper::Open(page.clone()),
            DiaryState::Full => Paper::Closed(Around::PageFull),
            DiaryState::Gone => Paper::Closed(Around::PageGone),
        },
    })
}

fn wished<S: Services>(db: &Connection, language: Language, settle: &mut Settle<'_>) -> Result<Option<Wish>> {
    let principal = settle.principal;
    let Some(wanted) = wanted(settle) else {
        return Ok(None);
    };
    let Some(helper) = S::Helpers::one(db, principal, settle.helper)? else {
        return Ok(None);
    };
    let diary = S::Helpers::diary(&S::Helpers::kept(db, &helper.id)?);
    if only_marked_again::<S>(db, principal, &diary, &wanted)? {
        leave_out(&mut settle.outcome);
        return Ok(None);
    }
    let page = match paper::<S>(db, principal, &diary)? {
        Paper::Open(page) => page,
        Paper::Closed(why) => {
            settle.outcome = Outcome::Waiting(S::Creations::around(why, language));
            return Ok(None);
        }
    };
    let title = Ports::<S>::title(db, &wanted.book)?;
    let day = zone::<S>(db, principal)?.day_of(wanted.at);
    let entry = DiaryEntry {
        id: uuid()?,
        day: S::Creations::around(Around::Dated(day), language),
        lines: lines::<S>(db, principal, &wanted.book, wanted.lines)?,
        book: wanted.book,
        title,
    };
    settle.wrote = Some(Wrote {
        page: page.clone(),
        noted: Noted {
            entry: entry.id.clone(),
            book: entry.book.clone(),
            day,
            at: wanted.at,
            place: S::ReadingStats::last_place(db, principal, &entry.book)?,
        },
    });
    let added = Around::Added {
        helper: &helper.name,
        book: &entry.title,
    };
    Ok(Some(Wish {
        page,
        summary: S::Creations::around(added, language),
        name: helper.name,
        entry,
    }))
}

pub(super) fn settle<S: Services>(
    db: &Connection,
    language: Language,
    mut settle: Settle<'_>,
) -> Result<Allowed<Settled>> {
    let (principal, now) = (settle.principal, settle.now);
    let wish = wished::<S>(db, language, &mut settle)?;
    let settled = shelving::settle::<S>(db, settle)?;
    if let (Ok(Settled::Now { .. }), Some(wish)) = (&settled, &wish) {
        let wish = DiaryWish {
            page: &wish.page,
            name: &wish.name,
            entry: &wish.entry,
            summary: &wish.summary,
        };
        S::Notebook::write_in_diary::<Ports<S>>(db, principal, &wish, now.saturating_mul(1_000))?;
    }
    Ok(settled)
}

pub(super) fn take_back<S: Services>(db: &Connection, principal: &str, entries: &[String], now: i64) -> Result<()> {
    for entry in entries {
        if !S::Notebook::take_from_diary(db, principal, entry, now.saturating_mul(1_000))? {
            return Err(Error::Failure("helper_entry_changed"));
        }
    }
    Ok(())
}

pub(super) fn start_afresh<S: Services>(db: &Connection, helper: &Helper) -> Result<()> {
    let diary = S::Helpers::diary(&S::Helpers::kept(db, &helper.id)?);
    if diary.page.is_some() && matches!(paper::<S>(db, &helper.principal, &diary)?, Paper::Closed(_)) {
        S::Helpers::leave_page(db, &helper.principal, &helper.id)?;
    }
    Ok(())
}

pub(super) struct Shown {
    pub(super) card: t::HelperDiary,
    pub(super) closed: Option<String>,
}

fn entry<S: Services>(
    here: &Here<'_, S>,
    book: &str,
    day: Option<i64>,
    lines: Vec<String>,
) -> Result<Option<t::HelperDiaryEntry>> {
    let day = day.map(|day| here.around(Around::Dated(day)));
    let book = here.books(vec![(book.to_owned(), day)])?.pop();
    Ok(book.map(|book| t::HelperDiaryEntry { book, lines }))
}

pub(super) fn shown<S: Services>(db: &Connection, here: &Here<'_, S>, helper: &Helper, kept: &Kept) -> Result<Shown> {
    let diary = S::Helpers::diary(kept);
    let mut shown = Shown {
        card: t::HelperDiary {
            page: None,
            title: helper.name.clone(),
            entries: Vec::new(),
        },
        closed: None,
    };
    let Some(page) = diary.page else {
        return Ok(shown);
    };
    let held = S::Notebook::diary(db, &helper.principal, &page)?;
    shown.closed = match held.state {
        DiaryState::Open => None,
        DiaryState::Full => Some(here.around(Around::PageFull)),
        DiaryState::Gone => Some(here.around(Around::PageGone)),
    };
    shown.card.page = (held.state != DiaryState::Gone).then_some(page);
    for noted in diary.noted {
        let Some(kept) = held.entries.iter().find(|kept| kept.id == noted.entry) else {
            continue;
        };
        let newest = entry(here, &noted.book, Some(noted.day), kept.lines.clone())?;
        if newest.is_some() {
            shown.card.entries.extend(newest);
            break;
        }
    }
    Ok(shown)
}

fn chosen_lines(said: Said<'_>) -> usize {
    use wordperch_creations_api::format::ChoiceKind;
    use wordperch_creations_api::library::Value;
    let choice = said
        .creation
        .choices
        .iter()
        .find(|choice| choice.kind == ChoiceKind::Lines);
    match choice.and_then(|choice| said.chosen.get(&choice.id)) {
        Some(Value::Number(lines)) => usize::try_from(*lines).unwrap_or(0),
        Some(Value::Text(_) | Value::Day(_) | Value::YesNo(_) | Value::Book(_)) | None => 0,
    }
}

pub(super) fn unwritten<S: Services>(
    db: &Connection,
    principal: &str,
    here: &Here<'_, S>,
    said: Said<'_>,
) -> Result<t::HelperDiary> {
    let zone = zone::<S>(db, principal)?;
    let mut entries = Vec::new();
    for book in here.own.finished(SHOWN)? {
        let day = S::ReadingMarks::finished_at(db, principal, &book)?.map(|at| zone.day_of(at));
        let lines = lines::<S>(db, principal, &book, chosen_lines(said))?;
        let lines = lines.into_iter().map(|line| line.text).collect();
        entries.extend(entry(here, &book, day, lines)?);
    }
    Ok(t::HelperDiary {
        page: None,
        title: said.creation.name.clone(),
        entries,
    })
}
