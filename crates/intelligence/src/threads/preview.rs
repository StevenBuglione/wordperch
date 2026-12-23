use rusqlite::{Connection, OptionalExtension as _, named_params};
use wordperch_core::thrown::Start;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::titles::{CARD, NO_ANSWER, about_data, preview};
use wordperch_intelligence_api::spaces::Fence;
use wordperch_store::Result;

use crate::assistant::decode;
use crate::tasks::model::Part;

struct Last {
    id: String,
    by_reader: bool,
    newest: bool,
    text: String,
    failed: bool,
}

fn last(db: &Connection, thread: &str, at: Option<&Fence>, answers: bool) -> Result<Option<Last>> {
    let none = Fence {
        book: String::new(),
        edition: String::new(),
        section: 0,
        offset: 0,
    };
    let fence = at.unwrap_or(&none);
    let mut statement = db.prepare_cached(
        "SELECT m.id, m.role='reader', m.seq=(SELECT max(n.seq) FROM ai_message n WHERE n.thread_id=:thread),
            substr(m.text,1,2000), instr(m.parts,'\"type\":\"problem\"')>0 FROM ai_message m
            WHERE m.thread_id=:thread AND (NOT :answers OR m.role='assistant')
            AND (:open OR EXISTS (SELECT 1 FROM ai_place p WHERE p.subject='message' AND p.subject_id=m.id
                AND p.edition_id=:edition AND (p.section,p.utf16_offset)<=(:section,:offset)))
            ORDER BY m.seq DESC LIMIT 1",
    )?;
    let found = statement.query_row(
        named_params! {
            ":thread": thread, ":answers": answers, ":open": at.is_none(),
            ":edition": fence.edition, ":section": fence.section, ":offset": fence.offset,
        },
        |r| {
            Ok(Last {
                id: r.get(0)?,
                by_reader: r.get(1)?,
                newest: r.get(2)?,
                text: r.get(3)?,
                failed: r.get(4)?,
            })
        },
    );
    Ok(found.optional()?)
}

fn answered(db: &Connection, answer: &Last) -> Result<String> {
    if !answer.failed
        && let Some(line) = preview(&answer.text)
    {
        return Ok(line);
    }
    let parts: String = db
        .prepare_cached("SELECT parts FROM ai_message WHERE id=?")?
        .query_row([&answer.id], |r| r.get(0))?;
    let parts: Vec<Part> = decode(&parts, Start::Array)?;
    let words = parts.iter().find_map(|part| {
        if let Part::Text { text } = part {
            preview(text)
        } else {
            None
        }
    });
    let card = || {
        parts.iter().find_map(|part| {
            if let Part::Card { data, .. } = part {
                Some(about_data(&data.to_string()))
            } else {
                matches!(part, Part::OpenUi { .. }).then(|| CARD.to_owned())
            }
        })
    };
    Ok(words.or_else(card).unwrap_or_else(|| NO_ANSWER.to_owned()))
}

pub(super) fn line(db: &Connection, thread: &str, at: Option<&Fence>) -> Result<Option<String>> {
    let Some(newest) = last(db, thread, at, false)? else {
        return Ok(None);
    };
    if !newest.by_reader {
        return answered(db, &newest).map(Some);
    }
    if !newest.newest {
        let asked = utf16::lines(&newest.text)
            .into_iter()
            .map(utf16::trim)
            .find(|line| !line.is_empty());
        return Ok(asked.map(|line| utf16::take(line, 160).into_owned()));
    }
    match last(db, thread, at, true)? {
        Some(answer) => answered(db, &answer).map(Some),
        None => Ok(Some(NO_ANSWER.to_owned())),
    }
}
