use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_audiobooks_api::{Chapter, Chapters, Corrected, Correction, Edit};
use wordperch_store::Result;

use crate::counted;

const LONGEST_TITLE: usize = 300;

#[derive(Debug, Clone)]
pub(crate) struct Own {
    pub(crate) number: i64,
    mark: String,
    nth: u32,
    pub(crate) chapter: Chapter,
}

#[derive(Debug, Clone)]
enum Step {
    Title(String),
    Start(i64),
    Remove,
}

fn told(db: &Connection, recording: &str) -> Result<Vec<Own>> {
    let mut query = db.prepare_cached(
        "SELECT c.chapter,p.mark,c.title,c.part,c.start_ms,c.end_ms FROM audiobook_chapter c
         JOIN audiobook_part p ON p.recording_id=c.recording_id AND p.part=c.part
         WHERE c.recording_id=? ORDER BY c.chapter",
    )?;
    let mut found: Vec<Own> = Vec::new();
    for row in query.query_map([recording], |r| {
        Ok(Own {
            number: r.get(0)?,
            mark: r.get(1)?,
            nth: 0,
            chapter: Chapter {
                title: r.get(2)?,
                part: r.get(3)?,
                start_ms: r.get(4)?,
                end_ms: r.get(5)?,
            },
        })
    })? {
        let mut own = row?;
        own.nth = found
            .last()
            .filter(|before| before.chapter.part == own.chapter.part)
            .map_or(0, |before| before.nth.saturating_add(1));
        found.push(own);
    }
    counted::without_numbers(found.iter_mut().map(|own| &mut own.chapter).collect());
    Ok(found)
}

fn steps(db: &Connection, recording: &str) -> Result<Vec<(String, u32, Step)>> {
    let mut query = db.prepare_cached(
        "SELECT mark,nth,title,start_ms FROM audiobook_chapter_correction WHERE recording_id=? ORDER BY step",
    )?;
    let steps = query.query_map([recording], |r| {
        let step = match (r.get(2)?, r.get(3)?) {
            (Some(title), _) => Step::Title(title),
            (None, Some(start)) => Step::Start(start),
            (None, None) => Step::Remove,
        };
        Ok((r.get(0)?, r.get(1)?, step))
    })?;
    Ok(steps.collect::<rusqlite::Result<_>>()?)
}

fn same_part(chapters: &[Own], at: usize, other: Option<usize>) -> Option<usize> {
    let part = chapters.get(at)?.chapter.part;
    other.filter(|other| chapters.get(*other).is_some_and(|own| own.chapter.part == part))
}

fn start(chapters: &mut [Own], at: usize, start_ms: i64) -> bool {
    let Some(before) = same_part(chapters, at, at.checked_sub(1)) else {
        return false;
    };
    let Some([before, own]) = chapters.get_mut(before..=at) else {
        return false;
    };
    if start_ms <= before.chapter.start_ms || own.chapter.end_ms.is_some_and(|end| start_ms >= end) {
        return false;
    }
    before.chapter.end_ms = Some(start_ms);
    own.chapter.start_ms = start_ms;
    true
}

fn remove(chapters: &mut Vec<Own>, at: usize) -> bool {
    let Some(own) = chapters.get(at).map(|own| own.chapter.clone()) else {
        return false;
    };
    if let Some(before) = same_part(chapters, at, at.checked_sub(1)).and_then(|before| chapters.get_mut(before)) {
        before.chapter.end_ms = own.end_ms;
    } else if let Some(after) = same_part(chapters, at, at.checked_add(1)).and_then(|after| chapters.get_mut(after)) {
        after.chapter.start_ms = own.start_ms;
    } else {
        return false;
    }
    chapters.remove(at);
    true
}

fn apply(chapters: &mut Vec<Own>, at: usize, step: &Step) -> bool {
    match step {
        Step::Title(title) => chapters.get_mut(at).is_some_and(|own| {
            own.chapter.title = Some(title.clone());
            true
        }),
        Step::Start(start_ms) => start(chapters, at, *start_ms),
        Step::Remove => remove(chapters, at),
    }
}

pub(crate) fn read(db: &Connection, recording: &str) -> Result<Vec<Own>> {
    let mut chapters = told(db, recording)?;
    for (mark, nth, step) in steps(db, recording)? {
        if let Some(at) = chapters.iter().position(|own| own.mark == mark && own.nth == nth) {
            apply(&mut chapters, at, &step);
        }
    }
    Ok(chapters)
}

struct Named {
    recording: String,
    version: String,
    revision: u32,
}

fn named(db: &Connection, id: &str) -> Result<Option<Named>> {
    Ok(db
        .prepare_cached(
            "SELECT r.id,r.version,(SELECT COALESCE(MAX(step),0) FROM audiobook_chapter_correction WHERE recording_id=r.id)
             FROM audiobook b JOIN audiobook_recording r ON r.id=(SELECT id FROM audiobook_recording
                WHERE audiobook_id=b.id ORDER BY rowid LIMIT 1)
             WHERE b.id=? AND b.missing_since IS NULL AND r.state='ready'",
        )?
        .query_row([id], |r| {
            Ok(Named {
                recording: r.get(0)?,
                version: r.get(1)?,
                revision: r.get(2)?,
            })
        })
        .optional()?)
}

pub(crate) fn shown(db: &Connection, id: &str) -> Result<Option<Chapters>> {
    let Some(named) = named(db, id)? else {
        return Ok(None);
    };
    Ok(Some(Chapters {
        chapters: read(db, &named.recording)?.into_iter().map(|own| own.chapter).collect(),
        version: named.version,
        revision: named.revision,
    }))
}

fn step(correction: Correction<'_>) -> Option<(u32, Step)> {
    match correction {
        Correction::Title { chapter, title } => {
            let title = title.trim();
            let fits = !title.is_empty() && title.chars().count() <= LONGEST_TITLE && !title.contains(char::is_control);
            fits.then(|| (chapter, Step::Title(title.to_owned())))
        }
        Correction::Start { chapter, start_ms } => Some((chapter, Step::Start(start_ms))),
        Correction::Remove { chapter } => Some((chapter, Step::Remove)),
        Correction::Undo => None,
    }
}

fn undo(db: &Connection, named: &Named) -> Result<()> {
    db.execute(
        "DELETE FROM audiobook_chapter_correction WHERE recording_id=? AND step=?",
        params![named.recording, named.revision],
    )?;
    Ok(())
}

fn add(db: &Connection, named: &Named, correction: Correction<'_>, now: i64) -> Result<bool> {
    let Some((chapter, step)) = step(correction) else {
        return Ok(false);
    };
    let mut chapters = read(db, &named.recording)?;
    let at = usize::try_from(chapter).unwrap_or(usize::MAX);
    let Some(own) = chapters.get(at).cloned() else {
        return Ok(false);
    };
    if !apply(&mut chapters, at, &step) {
        return Ok(false);
    }
    let (title, start_ms) = match step {
        Step::Title(title) => (Some(title), None),
        Step::Start(start_ms) => (None, Some(start_ms)),
        Step::Remove => (None, None),
    };
    db.execute(
        "INSERT INTO audiobook_chapter_correction(recording_id,step,mark,nth,title,start_ms,corrected_at)
         VALUES(?,?,?,?,?,?,?)",
        params![
            named.recording,
            named.revision.saturating_add(1),
            own.mark,
            own.nth,
            title,
            start_ms,
            now
        ],
    )?;
    Ok(true)
}

pub(crate) fn correct(db: &Connection, id: &str, edit: Edit<'_>, now: i64) -> Result<Corrected> {
    let Some(named) = named(db, id)? else {
        return Ok(Corrected::NotFound);
    };
    if named.version != edit.version || named.revision != edit.revision {
        return Ok(Corrected::Changed);
    }
    if edit.correction == Correction::Undo {
        undo(db, &named)?;
    } else if !add(db, &named, edit.correction, now)? {
        return Ok(Corrected::Refused);
    }
    Ok(shown(db, id)?.map_or(Corrected::NotFound, Corrected::Done))
}
