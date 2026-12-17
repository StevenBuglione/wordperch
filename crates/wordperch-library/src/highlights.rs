//! The reader's own highlights across every book (Kotlin `HighlightStore`, #143): searched, filtered and paged here,
//! and exported as Markdown or CSV.
//!
//! Search and tags read text as Kotlin does: Java's `\s` (ASCII) splits words, `lowercase()` folds them, and a tag
//! is `#` then a letter or digit, not after a word, `_` or `&`.

use std::fmt::Write as _;

use rusqlite::{Connection, OptionalExtension as _, params_from_iter};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_domain::{java, kotlin};

/// A page of highlights.
pub const PAGE: usize = 50;
/// A reader with more highlights than this has the newest searched and exported.
const MOST: i64 = 50_000;

/// `HighlightFilter`: what the reader is looking for. `from` and `to` are epoch seconds, `from` included.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub book: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub from: Option<i64>,
    #[serde(default)]
    pub to: Option<i64>,
}

impl Filter {
    /// The filter checked and normalised (Kotlin `checked()`): `q` trimmed, the tag without its `#`, lower-cased.
    pub fn checked(&self) -> Result<Self> {
        let tag = self.tag.as_deref().map(|t| t.strip_prefix('#').unwrap_or(t));
        let refused = kotlin::utf16_len(&self.q) > 200
            || self
                .book
                .as_deref()
                .is_some_and(|b| !(1..=64).contains(&kotlin::utf16_len(b)))
            || tag.is_some_and(|t| !(1..=40).contains(&kotlin::utf16_len(t)))
            || self.from.is_some_and(|f| f < 0)
            || self.to.is_some_and(|t| t < 0)
            || matches!((self.from, self.to), (Some(f), Some(t)) if t <= f);
        if refused {
            return Err(Error::Failure("invalid_highlight_query"));
        }
        Ok(Self {
            q: kotlin::trim(&self.q).to_owned(),
            tag: tag.map(str::to_lowercase),
            ..self.clone()
        })
    }
}

/// `HighlightExportRequest`: `markdown` or `csv`, and which highlights.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportRequest {
    pub format: String,
    #[serde(default)]
    pub filter: Filter,
}

impl ExportRequest {
    pub fn checked(&self) -> Result<Self> {
        if !matches!(self.format.as_str(), "markdown" | "csv") {
            return Err(Error::Failure("invalid_export"));
        }
        Ok(Self {
            format: self.format.clone(),
            filter: self.filter.checked()?,
        })
    }
}

/// `HighlightEntry`, in Kotlin's field order.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Highlight {
    pub id: String,
    pub book_id: String,
    pub book_title: String,
    pub chapter: Option<i32>,
    /// `resource#offset`; absent while the note waits for its passage in a changed file.
    pub href: Option<String>,
    pub quote: String,
    pub note: String,
    pub tags: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// `HighlightBookCount`.
#[derive(Debug, Clone, Serialize)]
pub struct BookCount {
    pub id: String,
    pub title: String,
    pub count: usize,
}

/// `HighlightPage`.
#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub highlights: Vec<Highlight>,
    pub next: Option<String>,
    pub total: usize,
    pub books: Vec<BookCount>,
    pub tags: Vec<String>,
}

fn tag_char(c: char) -> bool {
    kotlin::is_letter(c) || kotlin::is_number(c)
}

/// The tags in a note's words (Java's `(?<![\p{L}\p{N}_&])#([\p{L}\p{N}][\p{L}\p{N}_-]{0,39})`), lower-cased, each
/// once, in the order written.
pub fn tags_of(body: &str) -> Vec<String> {
    let chars: Vec<char> = body.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let free = at == 0 || !(tag_char(chars[at - 1]) || chars[at - 1] == '_' || chars[at - 1] == '&');
        if chars[at] == '#' && free && chars.get(at + 1).is_some_and(|c| tag_char(*c)) {
            let mut end = at + 2;
            while end < chars.len() && end < at + 41 && (tag_char(chars[end]) || matches!(chars[end], '_' | '-')) {
                end += 1;
            }
            let tag: String = chars[at + 1..end].iter().collect::<String>().to_lowercase();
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

/// Words split at runs of Java's `\s`, empty ones dropped.
fn words(text: &str) -> Vec<&str> {
    text.split([' ', '\t', '\n', '\u{0B}', '\u{0C}', '\r'])
        .filter(|w| !w.is_empty())
        .collect()
}

/// Every highlight of the reader's that `filter` (checked) matches, newest first.
pub fn matching(db: &Connection, principal: &str, filter: &Filter) -> rusqlite::Result<Vec<Highlight>> {
    let mut sql = String::from(
        "SELECT n.id, n.book_id, n.href, n.start_offset, n.quote, n.body, n.chapter, n.created_at, n.updated_at, n.placement,
         (SELECT title FROM catalog_book c WHERE c.book_id = n.book_id LIMIT 1)
         FROM reader_note n WHERE n.principal_id=?",
    );
    let mut args: Vec<rusqlite::types::Value> = vec![principal.to_owned().into()];
    if let Some(book) = &filter.book {
        sql.push_str(" AND n.book_id=?");
        args.push(book.clone().into());
    }
    if let Some(from) = filter.from {
        sql.push_str(" AND n.created_at>=?");
        args.push(from.into());
    }
    if let Some(to) = filter.to {
        sql.push_str(" AND n.created_at<?");
        args.push(to.into());
    }
    sql.push_str(" ORDER BY n.created_at DESC, n.id LIMIT ?");
    args.push(MOST.into());
    let rows = db
        .prepare(&sql)?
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
                    .unwrap_or_else(|| "A book no longer on the server".into()),
                chapter: r.get(6)?,
                href: placement.is_none().then(|| format!("{href}#{start}")),
                quote: r.get(4)?,
                tags: tags_of(&body),
                note: body,
                created_at: r.get(7)?,
                updated_at: r.get(8)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let query = filter.q.to_lowercase();
    let words = words(&query);
    let hashed = |w: &str| w.starts_with('#') && kotlin::utf16_len(w) > 1;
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

/// A cursor from the page before: `<createdAt>.<id>`.
fn cursor(text: &str) -> Result<(i64, String)> {
    let (at, id) = text.split_once('.').unwrap_or((text, ""));
    let at = kotlin::to_long(at).map_err(|_| Error::Internal("unreadable cursor"))?;
    match at {
        Some(at) if (1..=64).contains(&kotlin::utf16_len(id)) && kotlin::utf16_len(text) <= 96 => {
            Ok((at, id.to_owned()))
        }
        _ => Err(Error::Failure("invalid_highlight_query")),
    }
}

/// Whether a cursor is one Rust reads as Kotlin does (its number is ASCII).
pub fn cursor_readable(text: &str) -> bool {
    text.split_once('.').map_or(text, |(at, _)| at).is_ascii()
}

/// A page of `filter`'s highlights after `after` (a cursor from the page before), with the filters' books and tags on
/// the first page.
pub fn page(db: &Connection, principal: &str, filter: &Filter, after: Option<&str>) -> Result<Page> {
    let after = after.map(cursor).transpose()?;
    let all = matching(db, principal, filter)?;
    let start = after.as_ref().map_or(0, |(at, id)| {
        all.iter()
            .position(|h| h.created_at < *at || (h.created_at == *at && kotlin::compare(&h.id, id).is_gt()))
            .unwrap_or(all.len())
    });
    let shown: Vec<Highlight> = all[start..all.len().min(start + PAGE)].to_vec();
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
    // The filters offer every book and tag the reader has, whatever this search narrowed to.
    let everything = if *filter == Filter::default() {
        all
    } else {
        matching(db, principal, &Filter::default())?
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
        kotlin::compare(&a.title.to_lowercase(), &b.title.to_lowercase()).then_with(|| kotlin::compare(&a.id, &b.id))
    });
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| kotlin::compare(&a.0, &b.0)));
    Ok(Page {
        highlights: shown,
        next,
        total,
        books,
        tags: counts.into_iter().take(100).map(|(t, _)| t).collect(),
    })
}

/// `LocalDate` of an epoch second in UTC: `2026-03-07`.
fn day(at: i64) -> String {
    let (year, month, day) = java::civil(java::day_of(at, 0));
    format!("{year:04}-{month:02}-{day:02}")
}

/// `Instant.toString()` of an epoch second: `2026-03-07T23:30:00Z`.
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

/// Runs of `\s` as one space, then Kotlin's `trim`.
fn one_line(text: &str) -> String {
    kotlin::trim(&words(text).join(" ")).to_owned()
}

/// `highlights` as Markdown: a section per book, each passage quoted with the reader's words and tags under it.
pub fn markdown(highlights: &[Highlight], filter: &Filter, now: i64) -> String {
    let mut out = String::from("# Highlights\n\n");
    let mut about = Vec::new();
    if !filter.q.is_empty() {
        about.push(format!("matching “{}”", filter.q));
    }
    if let Some(tag) = &filter.tag {
        about.push(format!("tagged #{tag}"));
    }
    if let Some(from) = filter.from {
        about.push(format!("from {}", day(from)));
    }
    if let Some(to) = filter.to {
        about.push(format!("before {}", day(to)));
    }
    let noun = if highlights.len() == 1 {
        "highlight"
    } else {
        "highlights"
    };
    let _ = write!(out, "{} {noun}", highlights.len());
    if !about.is_empty() {
        out.push_str(", ");
        out.push_str(&about.join(", "));
    }
    let _ = writeln!(out, ". Exported from WordPerch on {}.", day(now));
    let mut books: Vec<(&str, Vec<&Highlight>)> = Vec::new();
    for h in highlights {
        match books.iter_mut().find(|(id, _)| *id == h.book_id) {
            Some((_, hs)) => hs.push(h),
            None => books.push((&h.book_id, vec![h])),
        }
    }
    for (_, mut hs) in books {
        let _ = write!(out, "\n## {}\n", one_line(&hs[0].book_title));
        hs.sort_by_key(|h| (h.chapter.unwrap_or(i32::MAX), h.created_at));
        for h in hs {
            out.push('\n');
            for line in kotlin::lines(kotlin::trim(&h.quote)) {
                out.push_str("> ");
                out.push_str(line.trim_end_matches(kotlin::is_whitespace));
                out.push('\n');
            }
            let note = kotlin::trim(&h.note);
            if !note.is_empty() {
                out.push('\n');
                out.push_str(note);
                out.push('\n');
            }
            let mut said = Vec::new();
            said.extend(h.chapter.map(|c| format!("Chapter {c}")));
            said.push(day(h.created_at));
            out.push_str("\n— ");
            out.push_str(&said.join(" · "));
            out.push('\n');
        }
    }
    out
}

/// One CSV cell (RFC 4180). A cell a spreadsheet would read as a formula starts with a quote mark instead.
fn cell(value: &str) -> String {
    let guarded = value.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let safe = if guarded { format!("'{value}") } else { value.to_owned() };
    if guarded || safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// `highlights` as CSV, one row each, for a spreadsheet.
pub fn csv(highlights: &[Highlight]) -> String {
    let mut out = String::from("Book,Chapter,Highlight,Note,Tags,Created,Updated\r\n");
    for h in highlights {
        let tags = h.tags.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join(" ");
        let row = [
            h.book_title.clone(),
            h.chapter.map_or_else(String::new, |c| c.to_string()),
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

/// The export file for `request` (checked): its bytes and name, dated `now` in UTC.
pub fn file(db: &Connection, principal: &str, request: &ExportRequest, now: i64) -> Result<(Vec<u8>, String)> {
    let active = db
        .query_row(
            "SELECT 1 FROM library_reader WHERE id=? AND active=1",
            [principal],
            |_| Ok(()),
        )
        .optional()?;
    if active.is_none() {
        return Err(Error::Failure("sign_in_required"));
    }
    let rows = matching(db, principal, &request.filter)?;
    let today = day(now);
    Ok(if request.format == "csv" {
        (csv(&rows).into_bytes(), format!("WordPerch highlights {today}.csv"))
    } else {
        (
            markdown(&rows, &request.filter, now).into_bytes(),
            format!("WordPerch highlights {today}.md"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_tags_and_cells_as_kotlin() {
        assert_eq!(tags_of("#Sea and a#b, _#c &#d (#Été) #-x ##y"), ["sea", "été", "y"]);
        assert_eq!(tags_of(&format!("#{}", "a".repeat(45))), ["a".repeat(40)]);
        assert_eq!(cell("=SUM(A1)"), "\"'=SUM(A1)\"");
        assert_eq!(cell("plain"), "plain");
        assert_eq!(cell("a,\"b\""), "\"a,\"\"b\"\"\"");
        assert_eq!(instant(1_772_926_200), "2026-03-07T23:30:00Z");
        assert_eq!(one_line(" A\t\nbook  "), "A book");
    }

    #[test]
    fn filters_check_as_kotlin() {
        let filter = Filter {
            tag: Some("#Sea".into()),
            q: "  waves ".into(),
            ..Filter::default()
        };
        let checked = filter.checked().unwrap();
        assert_eq!((checked.q.as_str(), checked.tag.as_deref()), ("waves", Some("sea")));
        let backwards = Filter {
            from: Some(5),
            to: Some(5),
            ..Filter::default()
        };
        assert!(backwards.checked().is_err());
    }
}
