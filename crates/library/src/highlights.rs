mod older;
mod service;

use std::fmt::Write as _;
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, OptionalExtension as _, params_from_iter};
use wordperch_core::language::Language;
use wordperch_core::{gone, java, utf16};
pub use wordperch_library_api::highlights::{BookCount, ExportRequest, Filter, Highlight, Page};
use wordperch_library_api::notebook::Within;
use wordperch_library_api::notes::called;
use wordperch_store::{Error, Result};

use crate::notebook::listed;

pub use older::{bring_back, brought_back, newest, older};

pub const PAGE: usize = 50;
const NEWEST_FIRST: &str = " ORDER BY n.created_at DESC, n.id LIMIT 50000";

pub fn filter_checked(this: &Filter) -> Result<Filter> {
    let tag = this.tag.as_deref().map(|t| t.strip_prefix('#').unwrap_or(t));
    let refused = utf16::utf16_len(&this.q) > 200
        || this
            .book
            .as_deref()
            .is_some_and(|b| !(1..=64).contains(&utf16::utf16_len(b)))
        || tag.is_some_and(|t| !(1..=40).contains(&utf16::utf16_len(t)))
        || this.from.is_some_and(|f| f < 0)
        || this.to.is_some_and(|t| t < 0)
        || matches ! ((this . from , this . to) , (Some (f) , Some (t)) if t <= f);
    if refused {
        return Err(Error::Failure("invalid_highlight_query"));
    }
    Ok(Filter {
        q: utf16::trim(&this.q).to_owned(),
        tag: tag.map(str::to_lowercase),
        ..this.clone()
    })
}

pub fn export_request_checked(this: &ExportRequest) -> Result<ExportRequest> {
    if !matches!(this.format.as_str(), "markdown" | "csv") {
        return Err(Error::Failure("invalid_export"));
    }
    Ok(ExportRequest {
        format: this.format.clone(),
        filter: filter_checked(&this.filter)?,
        language: this.language,
    })
}

fn tag_char(c: char) -> bool {
    utf16::is_letter(c) || utf16::is_number(c)
}

pub fn tags_of(body: &str) -> Vec<String> {
    let chars: Vec<char> = body.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        let free = at
            .checked_sub(1)
            .and_then(|before| chars.get(before))
            .is_none_or(|&b| !(tag_char(b) || b == '_' || b == '&'));
        if c == '#' && free && chars.get(at + 1).is_some_and(|c| tag_char(*c)) {
            let mut end = at + 2;
            while end < at + 41 && chars.get(end).is_some_and(|&e| tag_char(e) || matches!(e, '_' | '-')) {
                end += 1;
            }
            let tag = chars
                .get(at + 1..end)
                .unwrap_or_default()
                .iter()
                .collect::<String>()
                .to_lowercase();
            if !out.contains(&tag) {
                out.push(tag);
            }
            at = end;
        } else {
            at += 1;
        }
    }
    out
}

fn words(text: &str) -> Vec<&str> {
    text.split([' ', '\t', '\n', '\u{0B}', '\u{0C}', '\r'])
        .filter(|w| !w.is_empty())
        .collect()
}

pub fn matching(
    db: &Connection,
    principal: &str,
    filter: &Filter,
    within: Within<'_>,
) -> rusqlite::Result<Vec<Highlight>> {
    let mut sql = String::from("SELECT n.id, n.book_id, n.href, n.start_offset, n.quote, n.body, (SELECT c.number FROM reading_chapter c WHERE c.edition_id=n.edition_id AND c.href=n.href
                AND c.utf16_offset<=n.start_offset ORDER BY c.utf16_offset DESC LIMIT 1), n.created_at, n.updated_at, n.placement,
         (SELECT title FROM catalog_book c WHERE c.book_id = n.book_id
            ORDER BY EXISTS(SELECT 1 FROM private_copy own WHERE own.id=c.copy_id) LIMIT 1), n.edition_id,
         (SELECT s.rowid FROM reading_resource s WHERE s.edition_id=n.edition_id AND s.href=n.href),
         (SELECT c.title FROM reading_chapter c WHERE c.edition_id=n.edition_id AND c.href=n.href
                AND c.utf16_offset<=n.start_offset ORDER BY c.utf16_offset DESC LIMIT 1)
         FROM reader_note n WHERE n.principal_id=?");
    let mut args: Vec<rusqlite::types::Value> = vec![principal.to_owned().into()];
    if let Some(book) = &filter.book {
        sql.push_str(" AND n.book_id=?");
        args.push(book.clone().into());
    }
    if let Some(kept) = listed(within) {
        sql.push_str(" AND n.book_id IN (SELECT value FROM json_each(?))");
        args.push(kept.into());
    }
    if let Some(from) = filter.from {
        sql.push_str(" AND n.created_at>=?");
        args.push(from.into());
    }
    if let Some(to) = filter.to {
        sql.push_str(" AND n.created_at<?");
        args.push(to.into());
    }
    sql.push_str(NEWEST_FIRST);
    let rows = db
        .prepare_cached(&sql)?
        .query_map(params_from_iter(args), |r| {
            let body: String = r.get(5)?;
            let href: String = r.get(2)?;
            let start: i32 = r.get(3)?;
            let placement: Option<String> = r.get(9)?;
            Ok(Highlight {
                id: r.get(0)?,
                book_id: r.get(1)?,
                book_title: r
                    .get::<_, Option<String>>(10)?
                    .unwrap_or_else(|| gone::book(Language::English).into()),
                chapter: r.get(6)?,
                href: placement.is_none().then(|| format!("{href}#{start}")),
                quote: r.get(4)?,
                tags: tags_of(&body),
                note: body,
                created_at: r.get(7)?,
                updated_at: r.get(8)?,
                edition: r.get(11)?,
                chapter_title: r.get(13)?,
                place: (r.get::<_, Option<i64>>(12)?.unwrap_or(i64::MAX), start),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let query = filter.q.to_lowercase();
    let words = words(&query);
    let hashed = |w: &str| w.starts_with('#') && utf16::utf16_len(w) > 1;
    let mut tags: Vec<String> = words.iter().filter(|w| hashed(w)).map(|w| w[1..].to_owned()).collect();
    tags.extend(filter.tag.clone());
    let terms: Vec<&str> = words.iter().filter(|w| !hashed(w)).copied().collect();
    if tags.is_empty() && terms.is_empty() {
        return Ok(rows);
    }
    Ok(rows
        .into_iter()
        .filter(|h| {
            let mut text = vec![h.quote.as_str(), h.note.as_str(), h.book_title.as_str()];
            let chapter = h.chapter.map(|c| format!("chapter {c}"));
            text.extend(chapter.as_deref());
            let text = text.join(" ").to_lowercase();
            tags.iter().all(|t| h.tags.contains(t)) && terms.iter().all(|t| text.contains(t))
        })
        .collect())
}

fn cursor(text: &str) -> Result<(i64, String)> {
    let (at, id) = text.split_once('.').unwrap_or((text, ""));
    match utf16::to_long(at) {
        Some(at) if (1..=64).contains(&utf16::utf16_len(id)) && utf16::utf16_len(text) <= 96 => Ok((at, id.to_owned())),
        _ => Err(Error::Failure("invalid_highlight_query")),
    }
}

pub fn page(
    db: &Connection,
    principal: &str,
    filter: &Filter,
    after: Option<&str>,
    within: Within<'_>,
) -> Result<Page> {
    let after = after.map(cursor).transpose()?;
    let all = matching(db, principal, filter, within)?;
    let start = after.as_ref().map_or(0, |(at, id)| {
        all.iter()
            .position(|h| h.created_at < *at || (h.created_at == *at && utf16::compare(&h.id, id).is_gt()))
            .unwrap_or(all.len())
    });
    let shown: Vec<Highlight> = all.get(start..all.len().min(start + PAGE)).unwrap_or_default().to_vec();
    let next = (start + shown.len() < all.len())
        .then(|| shown.last().map(|h| format!("{}.{}", h.created_at, h.id)))
        .flatten();
    let total = all.len();
    if after.is_some() {
        return Ok(Page {
            highlights: shown,
            next,
            total,
            books: Vec::new(),
            tags: Vec::new(),
        });
    }
    let everything = if *filter == Filter::default() {
        all
    } else {
        matching(db, principal, &Filter::default(), within)?
    };
    let mut books: Vec<BookCount> = Vec::new();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for h in &everything {
        match books.iter_mut().find(|b| b.id == h.book_id) {
            Some(book) => book.count += 1,
            None => books.push(BookCount {
                id: h.book_id.clone(),
                title: h.book_title.clone(),
                count: 1,
            }),
        }
        for tag in &h.tags {
            match counts.iter_mut().find(|(t, _)| t == tag) {
                Some((_, count)) => *count += 1,
                None => counts.push((tag.clone(), 1)),
            }
        }
    }
    books.sort_by(|a, b| {
        utf16::compare(&a.title.to_lowercase(), &b.title.to_lowercase()).then_with(|| utf16::compare(&a.id, &b.id))
    });
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| utf16::compare(&a.0, &b.0)));
    Ok(Page {
        highlights: shown,
        next,
        total,
        books,
        tags: counts.into_iter().take(100).map(|(t, _)| t).collect(),
    })
}

fn day(at: i64) -> String {
    let (year, month, day) = java::civil(java::day_of(at, 0));
    format!("{year:04}-{month:02}-{day:02}")
}

fn instant(at: i64) -> String {
    let seconds = at.rem_euclid(86_400);
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        day(at),
        seconds / 3600,
        seconds % 3600 / 60,
        seconds % 60
    )
}

fn one_line(text: &str) -> String {
    utf16::trim(&words(text).join(" ")).to_owned()
}

pub fn markdown(highlights: &[Highlight], filter: &Filter, now: i64, language: Language) -> String {
    let mut out = String::from(language.pick("# Highlights\n\n", "# Resaltados\n\n"));
    let mut about = Vec::new();
    if !filter.q.is_empty() {
        about.push(match language {
            Language::English => format!("matching “{}”", filter.q),
            Language::Spanish => format!("con «{}»", filter.q),
        });
    }
    if let Some(tag) = &filter.tag {
        about.push(format!("{} #{tag}", language.pick("tagged", "con la etiqueta")));
    }
    if let Some(from) = filter.from {
        about.push(format!("{} {}", language.pick("from", "desde el"), day(from)));
    }
    if let Some(to) = filter.to {
        about.push(format!("{} {}", language.pick("before", "antes del"), day(to)));
    }
    let noun = if highlights.len() == 1 {
        language.pick("highlight", "resaltado")
    } else {
        language.pick("highlights", "resaltados")
    };
    let _ = write!(out, "{} {noun}", highlights.len());
    if !about.is_empty() {
        out.push_str(", ");
        out.push_str(&about.join(", "));
    }
    let exported = language.pick("Exported from WordPerch on", "Exportado desde WordPerch el");
    let _ = writeln!(out, ". {exported} {}.", day(now));
    let mut books: Vec<(&str, Vec<&Highlight>)> = Vec::new();
    for h in highlights {
        match books.iter_mut().find(|(id, _)| *id == h.book_id) {
            Some((_, hs)) => hs.push(h),
            None => books.push((&h.book_id, vec![h])),
        }
    }
    for (_, mut hs) in books {
        let _ = write!(
            out,
            "\n## {}\n",
            one_line(hs.first().map_or("", |h| h.book_title.as_str()))
        );
        hs.sort_by_key(|h| (h.place, h.created_at));
        for h in hs {
            out.push('\n');
            for line in utf16::lines(utf16::trim(&h.quote)) {
                out.push_str("> ");
                out.push_str(line.trim_end_matches(utf16::is_whitespace));
                out.push('\n');
            }
            let note = utf16::trim(&h.note);
            if !note.is_empty() {
                out.push('\n');
                out.push_str(note);
                out.push('\n');
            }
            let mut said = Vec::new();
            said.extend(called(h.chapter, h.chapter_title.as_deref()).map(|name| one_line(&name)));
            said.push(day(h.created_at));
            out.push_str("\n— ");
            out.push_str(&said.join(" · "));
            out.push('\n');
        }
    }
    out
}

fn cell(value: &str) -> String {
    let guarded = value.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let safe = if guarded { format!("'{value}") } else { value.to_owned() };
    if guarded || safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

pub fn csv(highlights: &[Highlight], language: Language) -> String {
    let mut out = String::from(language.pick(
        "Book,Chapter,Highlight,Note,Tags,Created,Updated\r\n",
        "Libro,Capítulo,Resaltado,Nota,Etiquetas,Creado,Actualizado\r\n",
    ));
    for h in highlights {
        let tags = h.tags.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join(" ");
        let row = [
            h.book_title.clone(),
            called(h.chapter, h.chapter_title.as_deref()).unwrap_or_default(),
            h.quote.clone(),
            h.note.clone(),
            tags,
            instant(h.created_at),
            instant(h.updated_at),
        ];
        out.push_str(&row.iter().map(|v| cell(v)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

pub fn file(
    db: &Connection,
    principal: &str,
    request: &ExportRequest,
    now: i64,
    within: Within<'_>,
) -> Result<(Vec<u8>, String)> {
    let active = db
        .query_row_cached(
            "SELECT 1 FROM library_reader WHERE id=? AND active=1",
            [principal],
            |_| Ok(()),
        )
        .optional()?;
    if active.is_none() {
        return Err(Error::Failure("sign_in_required"));
    }
    let language = request.language;
    let mut rows = matching(db, principal, &request.filter, within)?;
    for row in &mut rows {
        row.book_title = gone::said(std::mem::take(&mut row.book_title), language);
    }
    let named = |ending: &str| {
        let kind = language.pick("WordPerch highlights", "Resaltados de WordPerch");
        format!("{kind} {}.{ending}", day(now))
    };
    Ok(if request.format == "csv" {
        (csv(&rows, language).into_bytes(), named("csv"))
    } else {
        (
            markdown(&rows, &request.filter, now, language).into_bytes(),
            named("md"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tags_and_cells() {
        assert_eq!(tags_of("#Sea and a#b, _#c &#d (#Été) #-x ##y"), ["sea", "été", "y"]);
        assert_eq!(tags_of(&format!("#{}", "a".repeat(45))), ["a".repeat(40)]);
        assert_eq!(cell("=SUM(A1)"), "\"'=SUM(A1)\"");
        assert_eq!(cell("plain"), "plain");
        assert_eq!(cell("a,\"b\""), "\"a,\"\"b\"\"\"");
        assert_eq!(instant(1_772_926_200), "2026-03-07T23:30:00Z");
        assert_eq!(one_line(" A\t\nbook  "), "A book");
    }

    #[test]
    fn filters_are_checked_and_normalised() {
        let filter = Filter {
            tag: Some("#Sea".into()),
            q: "  waves ".into(),
            ..Filter::default()
        };
        let checked = filter_checked(&filter).unwrap();
        assert_eq!((checked.q.as_str(), checked.tag.as_deref()), ("waves", Some("sea")));
        let backwards = Filter {
            from: Some(5),
            to: Some(5),
            ..Filter::default()
        };
        assert!(filter_checked(&backwards).is_err());
    }
}
