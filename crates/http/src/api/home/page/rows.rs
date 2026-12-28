use super::excerpt::study_title;
use crate::Services;
use rusqlite::Connection;
use wordperch_core::language::Language;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::plain::last_line;
use wordperch_library_api::home::books;
use wordperch_library_api::home::cinema::{Book, CatchUp, Shelf};
use wordperch_library_api::home::date::Date;
use wordperch_library_api::{home::cinema::Cinema as _, notebook::Notebook as _, notes::Notes as _};
use wordperch_study_api::enrichments::Enrichments as _;
use wordperch_study_api::notes::Notes as _;

use super::super::super::key_limit::Kept;
use super::progress::placed;
use super::{Ask, Listed};

pub(super) fn catch_up<S: Services>(
    tx: &Connection,
    principal: &str,
    book: &Book,
    language: Language,
) -> wordperch_store::Result<Vec<CatchUp>> {
    let Some(edition) = &book.edition_id else {
        return Ok(Vec::new());
    };
    let fields = S::StudyEnrichments::read::<S::StudyReading>(tx, principal, edition, false)?.fields;
    let mut cards = Vec::new();
    for (kind, title) in [
        ("recap", language.pick("Recap", "Resumen")),
        ("cast", language.pick("Who's who", "Quién es quién")),
        ("quiz", language.pick("Quick quiz", "Cuestionario rápido")),
    ] {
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
    let study: Vec<String> = S::StudyNotes::recent_saved(tx, principal, edition.as_str())?
        .into_iter()
        .map(|(_, _, content, _)| content)
        .collect();
    let own = S::LibraryNotes::for_book(tx, principal, &book.id)?;
    let count = study.len() + own.len();
    let line = if let Some(content) = study.first() {
        let raw = utf16::trim(content);
        let body = utf16::take(raw, 480);
        Some(last_line(&body).unwrap_or_else(|| study_title(raw, language)))
    } else {
        own.first()
            .map(|n| last_line(&n.body).unwrap_or_else(|| n.quote.clone()))
    };
    if let Some(line) = line {
        let title = if count == 1 {
            language.pick("1 note", "1 nota").to_owned()
        } else {
            language.pick(format!("{count} notes"), format!("{count} notas"))
        };
        cards.push(CatchUp {
            kind: "notes",
            title,
            body: S::LibraryHomeCinema::clip(&line, 160),
        });
    }
    Ok(cards)
}

pub(super) fn cards_due<S: Services>(
    tx: &Connection,
    principal: &str,
    now: i64,
    kept: &Kept,
    language: Language,
) -> wordperch_store::Result<Option<CatchUp>> {
    let due = S::LibraryNotebook::cards_due(tx, principal, now, kept.books())?;
    Ok((due > 0).then(|| CatchUp {
        kind: "cards",
        title: if due == 1 {
            language.pick("1 card due", "1 tarjeta pendiente").to_owned()
        } else {
            language.pick(format!("{due} cards due"), format!("{due} tarjetas pendientes"))
        },
        body: language.pick("Review flashcards", "Repasa tus tarjetas").into(),
    }))
}

fn lent(borrowed: Vec<Book>, language: Language) -> Shelf {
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
            let to = day.short_month_day_in(language);
            language.pick(
                format!("From {lender} until {to}"),
                format!("De {lender} hasta el {to}"),
            )
        }
        (_, [lender]) => language.pick(
            format!("From {lender}, each for 21 days"),
            format!("De {lender}, cada uno durante 21 días"),
        ),
        _ => language
            .pick(
                "Lent to you by readers here, each for 21 days",
                "Te los prestan otros lectores de aquí, cada uno durante 21 días",
            )
            .to_owned(),
    };
    Shelf {
        id: "borrowed",
        title: language.pick("Borrowed", "Prestados").into(),
        why: Some(why),
        theme: None,
        accent: None,
        lead: false,
        books: borrowed,
    }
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
        out.push(lent(borrowed, ask.language));
    }
    let missing: Vec<String> = curated
        .iter()
        .flat_map(|(row, _)| row.books.iter())
        .filter(|id| !listed.summaries.contains_key(*id))
        .cloned()
        .collect();
    let shelf_summaries = S::LibraryHomeCinema::summaries(tx, &ask.reader.grant.id, &missing)?;
    for (row, picked) in curated {
        let mut books = Vec::with_capacity(picked.len());
        for b in picked {
            let mut known = listed.started.iter().chain(&listed.kavita_only);
            let mut book = if let Some((book, _)) = known.find(|(s, _)| s.id == b.id) {
                book.clone()
            } else {
                let summary = listed.summaries.get(&b.id).or_else(|| shelf_summaries.get(&b.id));
                let library = ask.library(&b.library_id).unwrap_or_default();
                let mut book = Book::cinema(&b.id, &b.title, library, summary, ask.cover(&b.id));
                book.author = b.author().map(str::to_owned);
                placed::<S>(tx, &ask.reader.grant.id, book, summary, ask.view.limit())?
            };
            if let Some((_, note)) = row.notes.iter().find(|(id, _)| *id == book.id) {
                book.note = Some(note.clone());
            }
            books.push(book);
        }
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
