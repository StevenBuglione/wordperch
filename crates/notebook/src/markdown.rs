use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use serde_json::Value;
use wordperch_contract::types::{NoteAuthor, NoteSource};
use wordperch_core::language::Language;
use wordperch_core::{java, utf16};
use wordperch_notebook_api::{Markdown, Ports};
use wordperch_store::{Connection, Result, Sqlite};

use crate::model::{Block, Content, Page, all_pages, author, blocks, linked, live_page};
use crate::read::same_books;

const NAME: usize = 80;
const DAY: i64 = 86_400_000;

fn untitled(language: Language) -> &'static str {
    language.pick("Untitled", "Sin título")
}

fn file_name(title: &str, language: Language) -> String {
    let spaced: String = title
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|#^[]".contains(c) || c <= '\u{1f}' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let joined = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = utf16::take(joined.trim_matches('.'), NAME).trim().to_owned();
    if name.is_empty() {
        untitled(language).to_owned()
    } else {
        name
    }
}

struct Names(HashMap<String, String>);

impl Names {
    fn of(pages: &[Page], taken: impl Iterator<Item = String>, language: Language) -> Self {
        let mut used: HashSet<String> = taken.map(|title| file_name(&title, language).to_lowercase()).collect();
        let mut names = HashMap::new();
        let mut oldest: Vec<&Page> = pages.iter().collect();
        oldest.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)));
        for page in oldest {
            let name = file_name(&page.title, language);
            let mut unique = name.clone();
            let mut more = 2;
            while !used.insert(unique.to_lowercase()) {
                unique = format!("{name} {more}");
                more += 1;
            }
            names.insert(page.id.clone(), unique);
        }
        Self(names)
    }

    fn link(&self, page: &str, shown: &str) -> Option<String> {
        let name = self.0.get(page)?;
        let shown = shown.trim().replace(['[', ']', '|', '\n'], " ");
        Some(if shown.is_empty() || shown == *name {
            format!("[[{name}]]")
        } else {
            format!("[[{name}|{shown}]]")
        })
    }
}

fn marked(text: &str, mark: &str, close: &str) -> String {
    let core = text.trim();
    if core.is_empty() {
        return text.to_owned();
    }
    let lead = text.len() - text.trim_start().len();
    let tail = text.trim_end().len();
    let (before, after) = (text.get(..lead).unwrap_or(""), text.get(tail..).unwrap_or(""));
    format!("{before}{mark}{core}{close}{after}")
}

fn styled(text: &str, span: &wordperch_contract::types::NoteSpan, names: &Names) -> String {
    let marks = span.marks.as_ref();
    let on = |name: &str| marks.and_then(|marks| marks.get(name)).and_then(Value::as_bool) == Some(true);
    let mut out = text.to_owned();
    if let Some(link) = linked(span).and_then(|page| names.link(page, text)) {
        out = link;
    } else if let Some(href) = marks
        .and_then(|marks| marks.get("href"))
        .and_then(Value::as_str)
        .filter(|_| linked(span).is_none())
    {
        out = marked(
            &out,
            "[",
            &format!("]({})", href.replace(' ', "%20").replace(')', "%29")),
        );
    }
    for (name, open, close) in [
        ("code", "`", "`"),
        ("italic", "*", "*"),
        ("bold", "**", "**"),
        ("strikethrough", "~~", "~~"),
        ("underline", "<u>", "</u>"),
    ] {
        if on(name) {
            out = marked(&out, open, close);
        }
    }
    out
}

fn inline(content: &Content, names: &Names) -> String {
    let units: Vec<u16> = content.text.encode_utf16().collect();
    let mut out = String::new();
    let mut from = 0;
    for span in &content.spans {
        let end = usize::try_from(span.end).unwrap_or(from).min(units.len());
        let text = utf16::from_units(units.get(from..end).unwrap_or_default());
        out.push_str(&styled(&text, span, names));
        from = end.max(from);
    }
    out.push_str(&utf16::from_units(units.get(from..).unwrap_or_default()));
    out
}

fn said(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.trim().to_owned()).filter(|text| !text.is_empty()),
        Value::Number(number) => Some(number.to_string()),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    }
}

fn quote(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| format!("> {line}").trim_end().to_owned())
        .collect();
    lines.join("\n")
}

fn table(content: &Content) -> Option<String> {
    let rows = content.fields.get("cells")?.as_array()?;
    let mut out = String::new();
    for (at, row) in rows.iter().enumerate() {
        let cells: Vec<String> = row
            .as_array()?
            .iter()
            .map(|cell| {
                said(Some(cell))
                    .unwrap_or_default()
                    .replace('|', "\\|")
                    .replace('\n', " ")
            })
            .collect();
        let _ = writeln!(out, "| {} |", cells.join(" | "));
        if at == 0 {
            let _ = writeln!(out, "|{}", " --- |".repeat(cells.len()));
        }
    }
    Some(out.trim_end().to_owned())
}

fn plain(text: &str) -> String {
    let safe = |line: &str| {
        let marks = ["#", ">", "- ", "* ", "+ ", "---", "```"];
        let looks = marks.iter().any(|mark| line.starts_with(mark));
        if looks { format!("\\{line}") } else { line.to_owned() }
    };
    text.lines().map(safe).collect::<Vec<_>>().join("\n")
}

struct Writer<'a, P> {
    db: &'a Connection,
    names: &'a Names,
    language: Language,
    book: Option<&'a str>,
    counts: Vec<i64>,
    ports: std::marker::PhantomData<P>,
}

impl<P: Ports<Sqlite>> Writer<'_, P> {
    fn place(&self, content: &Content) -> Result<Option<String>> {
        let source: Option<&NoteSource> = content.sources.first();
        let book = source.and_then(|source| source.book.as_deref()).or(self.book);
        let book = match (said(content.fields.get("book")), book) {
            (Some(named), None) => Some(named),
            (_, Some(book)) => Some(P::title(self.db, book)?),
            (None, None) => None,
        };
        let chapter = said(content.fields.get("chapter")).or_else(|| content.chapter().map(|n| n.to_string()));
        let chapter = chapter.map(|chapter| {
            let number = chapter.strip_prefix("Chapter ").unwrap_or(&chapter);
            if number.chars().all(|c| c.is_ascii_digit()) {
                match self.language {
                    Language::English => format!("Chapter {number}"),
                    Language::Spanish => format!("Capítulo {number}"),
                }
            } else {
                chapter
            }
        });
        let parts: Vec<String> = book
            .map(|book| format!("*{book}*"))
            .into_iter()
            .chain(chapter)
            .collect();
        Ok((!parts.is_empty()).then(|| parts.join(", ")))
    }

    fn number(&mut self, depth: usize) -> i64 {
        self.counts.resize(depth + 1, 0);
        self.counts.last_mut().map_or(1, |count| {
            *count += 1;
            *count
        })
    }

    fn block(&mut self, content: &Content) -> Result<String> {
        let depth = usize::try_from(content.depth).unwrap_or(0);
        if content.kind == "ordered" {
            let number = self.number(depth);
            return Ok(format!(
                "{number}. {}",
                inline(content, self.names).replace('\n', "\n   ")
            ));
        }
        self.counts.truncate(depth);
        let words = inline(content, self.names);
        Ok(match content.kind.as_str() {
            "heading" => {
                let level = content.fields.get("level").and_then(Value::as_u64).unwrap_or(1);
                let level = usize::try_from(level.clamp(1, 6)).unwrap_or(1);
                format!("{} {}", "#".repeat(level), words.replace('\n', " "))
            }
            "list" => format!("- {}", words.replace('\n', "\n  ")),
            "checklist" => {
                let done = content.fields.get("checked").and_then(Value::as_bool) == Some(true);
                let mark = if done { "x" } else { " " };
                format!("- [{mark}] {}", words.replace('\n', "\n  "))
            }
            "callout" => format!("> [!note]\n{}", quote(&words)),
            "divider" => "---".to_owned(),
            "passage" => match self.place(content)? {
                Some(place) => format!("{}\n>\n> — {place}", quote(&words)),
                None => quote(&words),
            },
            "link" | "character" => content
                .fields
                .get("id")
                .and_then(Value::as_str)
                .and_then(|page| self.names.link(page, ""))
                .unwrap_or(words),
            "table" => table(content).unwrap_or(words),
            "prompt" => match said(content.fields.get("answer")) {
                Some(answer) => format!("**{}**\n\n{answer}", words.trim()),
                None => format!("**{}**", words.trim()),
            },
            _ => plain(&words),
        })
    }

    fn body(&mut self, blocks: &[Block]) -> Result<String> {
        let listed = |kind: &str| ["list", "ordered", "checklist"].contains(&kind);
        let mut out = String::new();
        let mut last = "";
        for block in blocks {
            let content = &block.content;
            let text = self.block(content)?;
            if text.trim().is_empty() {
                continue;
            }
            let close = listed(last) && listed(&content.kind);
            out.push_str(match (out.is_empty(), close) {
                (true, _) => "",
                (false, true) => "\n",
                (false, false) => "\n\n",
            });
            let indent = "    ".repeat(usize::try_from(content.depth).unwrap_or(0));
            out.push_str(&indent);
            out.push_str(&text.replace('\n', &format!("\n{indent}")));
            last = &content.kind;
        }
        Ok(out)
    }
}

fn heading(page: &Page, language: Language) -> &str {
    if page.title.is_empty() {
        untitled(language)
    } else {
        &page.title
    }
}

fn day(at: i64) -> String {
    java::local_date(at.div_euclid(DAY))
}

fn written<P: Ports<Sqlite>>(db: &Connection, page: &Page, names: &Names, language: Language) -> Result<Markdown> {
    let mut writer = Writer::<P> {
        db,
        names,
        language,
        book: page.book.as_deref(),
        counts: Vec::new(),
        ports: std::marker::PhantomData,
    };
    let body = writer.body(&blocks(db, &page.id)?)?;
    let text = format!("# {}\n\n{body}", heading(page, language));
    Ok(Markdown {
        title: page.title.clone(),
        file: names
            .0
            .get(&page.id)
            .cloned()
            .unwrap_or_else(|| file_name(&page.title, language)),
        text: format!("{}\n", text.trim_end()),
    })
}

fn fronted(page: &Page, book: Option<&str>, text: &str) -> String {
    let yaml = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    let mut front = format!("---\nwordperch_page: {}\nkind: {}\n", page.id, page.kind);
    if let Some(book) = book {
        let _ = writeln!(front, "book: {}", yaml(book));
    }
    if page.author == NoteAuthor::Agent {
        let _ = writeln!(front, "author: {}", author(page.author));
    }
    let _ = writeln!(
        front,
        "created: {}\nupdated: {}\n---\n",
        day(page.created_at),
        day(page.updated_at)
    );
    front + text
}

pub(crate) fn one<P: Ports<Sqlite>>(db: &Connection, reader: &str, id: &str, language: Language) -> Result<Markdown> {
    let page = live_page(db, reader, id)?;
    let names = Names(
        all_pages(db, reader)?
            .iter()
            .map(|page| (page.id.clone(), file_name(&page.title, language)))
            .collect(),
    );
    written::<P>(db, &page, &names, language)
}

pub(crate) fn every<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    book: Option<&str>,
    language: Language,
) -> Result<Vec<Markdown>> {
    let pages = all_pages(db, reader)?;
    let mut titles: HashMap<&str, String> = HashMap::new();
    for book in pages.iter().filter_map(|page| page.book.as_deref()) {
        if !titles.contains_key(book) {
            titles.insert(book, P::title(db, book)?);
        }
    }
    let names = Names::of(&pages, titles.values().cloned(), language);
    let only = book.map(|book| same_books::<P>(db, reader, book)).transpose()?;
    let mut out = Vec::new();
    for page in &pages {
        let wanted = only
            .as_ref()
            .is_none_or(|books| page.book.as_ref().is_some_and(|book| books.contains(book)));
        if !wanted {
            continue;
        }
        let mut text = written::<P>(db, page, &names, language)?;
        let title = page.book.as_deref().and_then(|book| titles.get(book));
        text.text = fronted(page, title.map(String::as_str), &text.text);
        out.push(text);
    }
    out.sort_by(|a, b| a.file.cmp(&b.file));
    Ok(out)
}
