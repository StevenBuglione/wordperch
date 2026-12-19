#![expect(clippy::disallowed_methods, reason = "this SQL moves into its domain crate")]

use super::excerpt::{last_line, study_title};
use crate::Services;
use rusqlite::Connection;
use wordperch_core::utf16;
use wordperch_library_api::home::books;
use wordperch_library_api::home::cinema::{Book, CatchUp, Shelf};
use wordperch_library_api::home::date::Date;
use wordperch_library_api::{home::cinema::Cinema as _, notes::Notes as _};
use wordperch_study_api::enrichments::Enrichments as _;

use super::{Ask, Listed};

pub(super) fn catch_up<S: Services>(
    tx: &Connection,
    principal: &str,
    book: &Book,
) -> wordperch_store::Result<Vec<CatchUp>> {
    let Some(edition) = &book.edition_id else {
        return Ok(Vec::new());
    };
    let fields = S::StudyEnrichments::read::<S::StudyReading>(tx, principal, edition, false)?.fields;
    let mut cards = Vec::new();
    for (kind, title) in [("recap", "Recap"), ("cast", "Who's who"), ("quiz", "Quick quiz")] {
        let has = |key: &str, part: &str| key.to_lowercase().contains(part);
        let Some(item) = fields
            .iter()
            .find(|f| has(&f.field_key, kind) || (kind == "cast" && has(&f.field_key, "character")))
        else {
            continue;
        };
        cards.push(CatchUp {
            kind,
            title: title.into(),
            body: S::LibraryHomeCinema::clip(&item.value_text, 160),
        });
    }
    let study: Vec<String> = tx
        .prepare(
            "
            SELECT content
            FROM saved_study_note
            WHERE principal_id = ? AND edition_id = ?
            ORDER BY created_at DESC
            LIMIT 24
        ",
        )?
        .query_map([principal, edition.as_str()], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<_>>()?;
    let own = S::LibraryNotes::for_book(tx, principal, &book.id)?;
    let count = study.len() + own.len();
    let line = if let Some(content) = study.first() {
        let raw = utf16::trim(content);
        let body = utf16::take(raw, 480);
        Some(last_line(&body).unwrap_or_else(|| study_title(raw)))
    } else {
        own.first()
            .map(|n| last_line(&n.body).unwrap_or_else(|| n.quote.clone()))
    };
    if let Some(line) = line {
        let title = if count == 1 {
            "1 note".to_owned()
        } else {
            format!("{count} notes")
        };
        cards.push(CatchUp {
            kind: "notes",
            title,
            body: S::LibraryHomeCinema::clip(&line, 160),
        });
    }
    Ok(cards)
}

pub(super) fn shelves<S: Services>(
    tx: &Connection,
    ask: &Ask,
    listed: &Listed,
    curated: &[(wordperch_library_api::home::shelves::Row, Vec<books::Book>)],
    borrowed: Vec<Book>,
) -> wordperch_store::Result<Vec<Shelf>> {
    let mut out = Vec::new();
    if !borrowed.is_empty() {
        let mut lenders: Vec<&str> = Vec::new();
        for lender in borrowed
            .iter()
            .filter_map(|b| b.loan.as_ref().map(|l| l.lender.as_str()))
        {
            if !lenders.contains(&lender) {
                lenders.push(lender);
            }
        }
        let why = match (borrowed.as_slice(), lenders.as_slice()) {
            ([one], [lender]) => {
                let due = one.loan.as_ref().map_or(0, |l| l.due_at);
                let day = Date::at(due, wordperch_core::java::system_offset(due));
                format!("From {lender} until {}", day.short_month_day())
            }
            (_, [lender]) => format!("From {lender}, each for 21 days"),
            _ => "Lent to you by readers here, each for 21 days".to_owned(),
        };
        out.push(Shelf {
            id: "borrowed",
            title: "Borrowed".into(),
            why: Some(why),
            theme: None,
            accent: None,
            lead: false,
            books: borrowed,
        });
    }
    let missing: Vec<String> = curated
        .iter()
        .flat_map(|(row, _)| row.books.iter())
        .filter(|id| !listed.summaries.contains_key(*id))
        .cloned()
        .collect();
    let shelf_summaries = S::LibraryHomeCinema::summaries(tx, &ask.reader.grant.id, &missing)?;
    for (row, picked) in curated {
        let books = picked
            .iter()
            .map(|b| {
                let mut book = listed
                    .started
                    .iter()
                    .chain(&listed.kavita_only)
                    .find(|(s, _)| s.id == b.id)
                    .map_or_else(
                        || {
                            let summary = listed.summaries.get(&b.id).or_else(|| shelf_summaries.get(&b.id));
                            let library = ask.library(&b.library_id).unwrap_or_default();
                            let mut book = Book::cinema(&b.id, &b.title, library, summary, ask.cover(&b.id));
                            book.author = b.author().map(str::to_owned);
                            book
                        },
                        |(s, _)| s.clone(),
                    );
                if let Some((_, note)) = row.notes.iter().find(|(id, _)| *id == book.id) {
                    book.note = Some(note.clone());
                }
                book
            })
            .collect();
        out.push(Shelf {
            id: row.id,
            title: row.title.clone(),
            why: Some(row.why.clone()),
            theme: row.theme.clone(),
            accent: row.accent.clone(),
            lead: row.lead,
            books,
        });
    }
    Ok(out)
}
