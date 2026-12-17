//! Where automations send their events (Kotlin `automation/Targets.kt`): a signed webhook, Readwise's highlights API
//! and a Markdown file per book. Each answer is Kotlin's, word for word, as the reader sees it in Settings.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use wordperch_domain::kotlin;

use crate::automations::{Outcome, Record, TEXT_EVENTS};
use crate::guard::{self, Policy};

/// The longest quote an event carries (`ReaderEvents.QUOTE_CHARS`).
pub const QUOTE_CHARS: usize = 1000;
/// The longest note an event carries (`ReaderEvents.NOTE_CHARS`).
pub const NOTE_CHARS: usize = 4000;

/// `ReaderEvent`, as a webhook receives it (`encodeDefaults = true`, `explicitNulls = false`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: String,
    pub kind: String,
    pub at: i64,
    pub book: Book,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter: Option<Chapter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<Highlight>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quiz: Option<Quiz>,
    pub text_withheld: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Chapter {
    pub href: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Highlight {
    pub id: String,
    pub quote: String,
    pub note: String,
    pub href: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chapter: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Quiz {
    pub correct: i32,
    pub total: i32,
}

/// A sample event for a target's test, with no reader data in it (`AutomationService.sample`).
pub fn sample(kind: &str, now: i64) -> Result<Event, wordperch_accounts::Error> {
    Ok(Event {
        id: format!("test-{}", wordperch_accounts::uuid()?),
        kind: kind.to_owned(),
        at: now,
        book: Book {
            id: "wordperch-test".into(),
            title: "A test from WordPerch".into(),
            authors: vec!["WordPerch".into()],
        },
        chapter: None,
        highlight: None,
        quiz: None,
        text_withheld: false,
    })
}

/// `AutomationService.cap`: text longer than `limit` UTF-16 units is cut, trimmed and ends in an ellipsis.
pub fn cap(text: &str, limit: usize) -> String {
    if kotlin::utf16_len(text) <= limit {
        return text.to_owned();
    }
    let cut = kotlin::take(text, limit - 1);
    format!("{}…", cut.trim_end_matches(kotlin::is_whitespace))
}

/// An HTTP answer as an outcome: 2xx sent; 408, 425, 429 and 5xx tried again, honouring `Retry-After`; the rest
/// refused (`Targets.kt` `answer`).
pub fn answer(status: u16, retry_after: Option<&str>, who: &str) -> Outcome {
    let after = retry_after
        .map(kotlin::trim)
        .and_then(|t| kotlin::to_long(t).ok().flatten())
        .filter(|s| *s >= 0);
    match status {
        200..=299 => Outcome::Delivered(Some(format!("{who} answered {status}."))),
        300..=399 => Outcome::Failed(format!(
            "{who} answered with a redirect, which automations don't follow."
        )),
        408 | 425 | 429 | 500.. => Outcome::Retry(format!("{who} answered {status}."), after),
        401 | 403 => Outcome::Failed(format!("{who} refused the credentials ({status}).")),
        _ => Outcome::Failed(format!("{who} answered {status}.")),
    }
}

async fn call(request: reqwest::RequestBuilder, who: &str) -> Outcome {
    match request.send().await {
        Ok(response) => {
            let after = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            answer(response.status().as_u16(), after.as_deref(), who)
        }
        // Java's timeout is an `IOException` too, which `call` reports as unreachable.
        Err(_) => Outcome::Retry(format!("{who} couldn't be reached."), None),
    }
}

/// Why a webhook couldn't be sent before any request: the address refused, as `checkAddress` throws.
pub const ADDRESS_REFUSED: &str = "invalid_automation";

/// Sends `event` to a webhook (`WebhookTarget.send`): the address is checked again first, then its secret read.
/// `Err` is the address refused, which the caller reports as Kotlin's `guarded` does.
pub async fn webhook(
    record: &Record,
    event: &Event,
    secret: impl FnOnce() -> Option<String>,
    allow_private: bool,
    now: i64,
) -> Result<Outcome, &'static str> {
    let Some(url) = record.config("url") else {
        return Ok(Outcome::Failed("The webhook has no address.".into()));
    };
    let uri = crate::automations::webhook_form(&url, allow_private).map_err(|_| ADDRESS_REFUSED)?;
    let port = match uri.port.filter(|p| !p.is_empty()) {
        Some(digits) => digits.parse().map_err(|_| ADDRESS_REFUSED)?,
        None if uri.scheme == "https" => 443,
        None => 80,
    };
    let checked = guard::check(uri.host, port, Policy::Webhook { allow_private })
        .await
        .ok_or(ADDRESS_REFUSED)?;
    let target = kotlin::trim(&url).to_owned();
    let Some(key) = secret() else {
        return Ok(Outcome::Retry("The webhook's secret can't be read yet.".into(), None));
    };
    let body = serde_json::to_string(event).unwrap_or_default();
    let timestamp = now.to_string();
    let signature = wordperch_crypto::tokens::webhook_signature(key.as_bytes(), &timestamp, &body);
    let Some(client) = guard::pinned(&checked, Duration::from_secs(10), Duration::from_secs(30)) else {
        return Ok(Outcome::Retry("The webhook couldn't be reached.".into(), None));
    };
    let request = client
        .post(target)
        .header("Content-Type", "application/json")
        .header("User-Agent", "WordPerch-automations")
        .header("X-WordPerch-Event", &event.kind)
        .header("X-WordPerch-Delivery", &event.id)
        .header("X-WordPerch-Timestamp", &timestamp)
        .header("X-WordPerch-Signature", format!("sha256={signature}"))
        .body(body);
    Ok(call(request, "The webhook").await)
}

/// Readwise's address for `path` (`base.resolve(path)` with an absolute path).
fn readwise_url(base: &str, path: &str) -> Option<reqwest::Url> {
    reqwest::Url::parse(base).ok()?.join(path).ok()
}

fn readwise_client() -> Option<reqwest::Client> {
    guard::client(Duration::from_secs(10), Duration::from_secs(30))
}

/// Sends a highlight or note to Readwise (`ReadwiseTarget.deliver`) with the reader's token.
pub async fn readwise(event: &Event, token: impl FnOnce() -> Option<String>, base: &str) -> Outcome {
    let Some(highlight) = &event.highlight else {
        return Outcome::Skipped("Readwise takes highlights and notes only.".into());
    };
    if kotlin::is_blank(&highlight.quote) {
        return Outcome::Skipped("There is no highlighted text to send.".into());
    }
    let Some(key) = token() else {
        return Outcome::Retry("The Readwise token can't be read yet.".into(), None);
    };
    let mut one = serde_json::Map::new();
    one.insert("text".into(), highlight.quote.clone().into());
    one.insert("title".into(), event.book.title.clone().into());
    if !event.book.authors.is_empty() {
        one.insert("author".into(), event.book.authors.join(", ").into());
    }
    one.insert("source_type".into(), "wordperch".into());
    one.insert("category".into(), "books".into());
    if !kotlin::is_blank(&highlight.note) {
        one.insert("note".into(), highlight.note.clone().into());
    }
    if let Some(chapter) = highlight.chapter {
        one.insert("location".into(), chapter.into());
        one.insert("location_type".into(), "order".into());
    }
    one.insert(
        "highlighted_at".into(),
        wordperch_domain::java::instant(event.at).into(),
    );
    let body = serde_json::json!({ "highlights": [one] }).to_string();
    let (Some(url), Some(client)) = (readwise_url(base, "/api/v2/highlights/"), readwise_client()) else {
        return Outcome::Retry("Readwise couldn't be reached.".into(), None);
    };
    let request = client
        .post(url)
        .header("Authorization", format!("Token {key}"))
        .header("Content-Type", "application/json")
        .body(body);
    call(request, "Readwise").await
}

/// Readwise's token check, which sends no highlight (`ReadwiseTarget.test`).
pub async fn readwise_test(token: impl FnOnce() -> Option<String>, base: &str) -> Outcome {
    let Some(key) = token() else {
        return Outcome::Failed("The Readwise token can't be read.".into());
    };
    let (Some(url), Some(client)) = (readwise_url(base, "/api/v2/auth/"), readwise_client()) else {
        return Outcome::Retry("Readwise couldn't be reached.".into(), None);
    };
    call(
        client.get(url).header("Authorization", format!("Token {key}")),
        "Readwise",
    )
    .await
}

/// A highlight or note as a Markdown file lists it.
#[derive(Debug, Clone)]
pub struct Note {
    pub quote: String,
    pub body: String,
    pub chapter: Option<i32>,
}

/// The reader's own folder under the export root and the folder they chose in it (`MarkdownTarget.folder`).
pub fn markdown_folder(root: Option<&Path>, record: &Record) -> Option<PathBuf> {
    let reader = root?.join(wordperch_crypto::tokens::automation_folder(&record.principal));
    let chosen = record.config("folder")?;
    let folder = reader.join(&chosen);
    folder.starts_with(&reader).then_some(folder)
}

/// Whether the reader chose highlights or notes, so the file lists them.
pub fn lists_notes(record: &Record) -> bool {
    TEXT_EVENTS.iter().any(|k| record.events.iter().any(|e| e == k))
}

/// The notes of the kinds the reader chose: highlights, notes or both.
pub fn chosen_notes(record: &Record, notes: Vec<Note>) -> Vec<Note> {
    let takes = |kind: &str| record.events.iter().any(|e| e == kind);
    notes
        .into_iter()
        .filter(|n| {
            if kotlin::is_blank(&n.body) {
                takes("highlight.created")
            } else {
                takes("note.created")
            }
        })
        .collect()
}

/// A Java regex `\p{Cntrl}`: U+0000 to U+001F and U+007F.
fn control(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1F}' | '\u{7F}')
}

fn yaml(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if control(c) => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The book's title as a file name, made distinct when another book already has it here (`MarkdownTarget.file`).
fn file(folder: &Path, book: &str, title: &str) -> PathBuf {
    let spaced: String = title
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|#^[]".contains(c) || control(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let collapsed = crate::push::collapse_spaces(&spaced);
    let name = kotlin::take(kotlin::trim(&collapsed).trim_matches('.'), 100).into_owned();
    let name = if kotlin::is_blank(&name) {
        "Untitled".to_owned()
    } else {
        name
    };
    let plain = folder.join(format!("{name}.md"));
    let owner = |path: &Path| -> Option<String> {
        let text = String::from_utf8(std::fs::read(path).ok()?).ok()?;
        kotlin::lines(&text)
            .into_iter()
            .take(12)
            .find_map(|l| l.strip_prefix("wordperch-book: ").map(str::to_owned))
    };
    if !plain.exists() || owner(&plain).as_deref() == Some(yaml(book).as_str()) {
        return plain;
    }
    let short: String = kotlin::take(book, 8)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    folder.join(format!("{name} ({short}).md"))
}

/// The file's text (`MarkdownTarget.markdown`); `updated` is the time now in seconds.
pub fn markdown(event: &Event, notes: &[Note], finished: Option<i64>, updated: i64) -> String {
    use std::fmt::Write as _;
    let book = &event.book;
    let mut out = String::new();
    let authors = || book.authors.iter().map(|a| yaml(a)).collect::<Vec<_>>().join(", ");
    let _ = writeln!(out, "---\ntitle: {}", yaml(&book.title));
    if !book.authors.is_empty() {
        let _ = writeln!(out, "authors: [{}]", authors());
    }
    let _ = writeln!(out, "wordperch-book: {}", yaml(&book.id));
    if let Some(at) = finished {
        let _ = writeln!(out, "finished: {}", &wordperch_domain::java::instant(at)[..10]);
    }
    let _ = writeln!(out, "updated: {}Z", &wordperch_domain::java::instant(updated)[..19]);
    let _ = writeln!(out, "tags: [wordperch]\n---\n\n# {}", book.title);
    if !book.authors.is_empty() {
        let _ = writeln!(out, "\n*{}*", book.authors.join(", "));
    }
    if notes.is_empty() {
        return out;
    }
    out.push_str("\n## Highlights and notes\n");
    // Kotlin starts from chapter -1, so a first note in a chapter numbered -1 gets no heading.
    let mut chapter: Option<i32> = Some(-1);
    for note in notes {
        if chapter != note.chapter {
            chapter = note.chapter;
            match note.chapter {
                None => out.push_str("\n### Elsewhere\n"),
                Some(n) => {
                    let _ = writeln!(out, "\n### Chapter {n}");
                }
            }
        }
        out.push('\n');
        for line in kotlin::lines(&cap(kotlin::trim(&note.quote), QUOTE_CHARS)) {
            let _ = writeln!(out, "> {line}");
        }
        if !kotlin::is_blank(&note.body) {
            let _ = writeln!(out, "\n{}", cap(kotlin::trim(&note.body), NOTE_CHARS));
        }
    }
    out
}

/// A new owner-only file in `folder` named `<prefix><random>.md`, as `Files.createTempFile` makes it.
fn temp_file(folder: &Path, prefix: &str) -> std::io::Result<(PathBuf, std::fs::File)> {
    use std::os::unix::fs::OpenOptionsExt as _;
    loop {
        let mut bytes = [0_u8; 8];
        wordperch_crypto::random(&mut bytes).map_err(|_| std::io::Error::other("no random source"))?;
        let path = folder.join(format!("{prefix}{}.md", u64::from_le_bytes(bytes)));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

/// Writes the book's file again from what is true now (`MarkdownTarget.deliver`), replacing it in one rename.
pub fn write_markdown(
    folder: &Path,
    event: &Event,
    notes: &[Note],
    finished: Option<i64>,
    now: i64,
) -> std::io::Result<Outcome> {
    std::fs::create_dir_all(folder)?;
    let file = file(folder, &event.book.id, &event.book.title);
    let (temp, mut handle) = temp_file(folder, ".wordperch-")?;
    let written = handle
        .write_all(markdown(event, notes, finished, now).as_bytes())
        .and_then(|()| std::fs::rename(&temp, &file));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written?;
    let name = file.file_name().map_or_default(|n| n.to_string_lossy().into_owned());
    Ok(Outcome::Delivered(Some(format!("Wrote {name}."))))
}

/// `MarkdownTarget.test`: the folder can be written.
pub fn markdown_test(folder: Option<PathBuf>) -> Outcome {
    let Some(folder) = folder else {
        return Outcome::Failed("The owner hasn't set a folder for exports on this server.".into());
    };
    let written = std::fs::create_dir_all(&folder)
        .and_then(|()| temp_file(&folder, ".wordperch-test-"))
        .and_then(|(path, _)| std::fs::remove_file(path));
    match written {
        Ok(()) => Outcome::Delivered(Some("The folder can be written.".into())),
        Err(_) => Outcome::Failed("The folder can't be written.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(title: &str) -> Event {
        let mut event = sample("highlight.created", 1_800_000_000).unwrap();
        event.book.title = title.into();
        event.book.id = "book-1234567890".into();
        event
    }

    #[test]
    fn answers_map_as_kotlins_do() {
        assert_eq!(
            answer(204, None, "Readwise"),
            Outcome::Delivered(Some("Readwise answered 204.".into()))
        );
        assert_eq!(
            answer(503, Some(" 120 "), "The webhook"),
            Outcome::Retry("The webhook answered 503.".into(), Some(120))
        );
        assert_eq!(
            answer(429, Some("-1"), "x"),
            Outcome::Retry("x answered 429.".into(), None)
        );
        assert_eq!(
            answer(401, None, "x"),
            Outcome::Failed("x refused the credentials (401).".into())
        );
        assert_eq!(
            answer(302, None, "x"),
            Outcome::Failed("x answered with a redirect, which automations don't follow.".into())
        );
        assert_eq!(answer(404, None, "x"), Outcome::Failed("x answered 404.".into()));
    }

    #[test]
    fn events_serialize_as_kotlins_webhook_body() {
        let mut e = event("The Tide");
        e.highlight = Some(Highlight {
            id: "n".into(),
            quote: "q".into(),
            note: String::new(),
            href: "a.xhtml".into(),
            chapter: None,
        });
        assert_eq!(
            serde_json::to_string(&e).unwrap(),
            format!(
                r#"{{"id":"{}","kind":"highlight.created","at":1800000000,"book":{{"id":"book-1234567890","title":"The Tide","authors":["WordPerch"]}},"highlight":{{"id":"n","quote":"q","note":"","href":"a.xhtml"}},"textWithheld":false}}"#,
                e.id
            )
        );
        assert_eq!(cap("abcdef", 4), "abc…");
        assert_eq!(cap("ab  cdef", 4), "ab…");
    }

    #[test]
    fn markdown_files_are_named_and_written_as_kotlin_writes_them() {
        let dir = std::env::temp_dir().join(format!("wordperch-md-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let notes = [
            Note {
                quote: " First\nline ".into(),
                body: String::new(),
                chapter: Some(1),
            },
            Note {
                quote: "Second".into(),
                body: "Mine".into(),
                chapter: None,
            },
        ];
        let written = write_markdown(
            &dir,
            &event("A: \"Tide\"?.."),
            &notes,
            Some(1_800_000_000),
            1_800_000_061,
        )
        .unwrap();
        assert_eq!(written, Outcome::Delivered(Some("Wrote A Tide .md.".into())));
        let text = std::fs::read_to_string(dir.join("A Tide .md")).unwrap();
        assert_eq!(
            text,
            "---\ntitle: \"A: \\\"Tide\\\"?..\"\nauthors: [\"WordPerch\"]\nwordperch-book: \"book-1234567890\"\nfinished: 2027-01-15\n\
             updated: 2027-01-15T08:01:01Z\ntags: [wordperch]\n---\n\n# A: \"Tide\"?..\n\n*WordPerch*\n\n## Highlights and notes\n\n\
             ### Chapter 1\n\n> First\n> line\n\n### Elsewhere\n\n> Second\n\nMine\n"
        );
        // Another book with the same title gets its own file.
        let mut other = event("A: \"Tide\"?..");
        other.book.id = "other-book".into();
        assert_eq!(
            write_markdown(&dir, &other, &[], None, 1).unwrap(),
            Outcome::Delivered(Some("Wrote A Tide  (other-bo).md.".into()))
        );
        assert_eq!(
            markdown_test(Some(dir.join("x"))),
            Outcome::Delivered(Some("The folder can be written.".into()))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
