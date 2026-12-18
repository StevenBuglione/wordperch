//! A book read page by page, a PDF or a comic (Kotlin `Library.layoutOf`, `pdfPage`, `pdfWords` and the `pdf_pages`
//! job, #124, #125, #150): its layout, kept beside the original; each page drawn once at a width the reader picks
//! and kept; and a text PDF's words on each page, found a chapter at a time and kept as `words-<page>-2.json`.
//!
//! A PDF's files are `layout-2.json` and `<page>-<width>-2.png` (a scan's `.jpg`): the `-2` in every name and tag
//! is the text version they belong to, so a server rolled back to, which draws `<page>-<width>.png` for
//! `wp-pdf-text-1`, never serves one of these for its own text. A comic's edition is `wp-comic-1` in both servers,
//! read alike, so its layout is Kotlin's `layout-1.json`, and its pages are `<page>-<width>-2.jpg` with the pages'
//! version (`comic::PAGES_VERSION`) in the tag, as Kotlin draws them now.
//!
//! At most two pages are drawn at once, by the content helper ([`wordperch_content::pdf`], [`comic`]). A page drawn on demand
//! queues the `pdf_pages` job, which draws the rest ahead of the reader; the front door runs those jobs, Kotlin's
//! `pdf-pages-runs` switch keeps its own runner off.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use wordperch_accounts::now;
use wordperch_content::{comic, pdf};
use wordperch_jobs::{Run, Share};

use super::files::{self, Dirs};
use super::format::{self, Format, Unread};
use super::lock;
use crate::api::Api;

/// The job kind that draws a book's pages ahead of the reader; its subject is `<digest>/<width>`.
pub(in crate::api) const PDF_PAGES_JOB: &str = "pdf_pages";
/// A page drawn on demand queues the rest at most once a day.
pub(in crate::api) const PAGES_JOB_SECONDS: i64 = 86_400;

/// A book's pages as the reader is sent them (`PdfLayout`).
#[derive(Debug)]
pub(in crate::api) struct Layout {
    /// The layout file's JSON, which is the reply.
    pub(in crate::api) json: String,
    /// A text PDF: drawn as PNG, with words. A scan's pages are JPEG, with none.
    pub(in crate::api) text: bool,
    /// A comic's pages, drawn by [`comic::render`].
    pub(in crate::api) comic: bool,
    /// Each page's chapter.
    pub(in crate::api) pages: Vec<String>,
    pub(in crate::api) name: &'static str,
    /// The series and issue number a comic's ComicInfo.xml gives, when it has one.
    series: Option<String>,
    number: Option<String>,
}

impl Layout {
    fn parse(json: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(json).ok()?;
        let text = value.get("text")?.as_bool()?;
        let comic = value.get("comic").and_then(Value::as_bool).unwrap_or(false);
        let pages = value
            .get("pages")?
            .as_array()?
            .iter()
            .map(|p| p.get("href").and_then(Value::as_str).map(str::to_owned))
            .collect::<Option<Vec<_>>>()?;
        let named = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        Some(Self {
            json: json.to_owned(),
            text,
            comic,
            pages,
            series: named("series"),
            number: named("number"),
            name: match (comic, text) {
                (true, _) => "comic",
                (false, true) => "pdf",
                (false, false) => "pdf-scan",
            },
        })
    }

    /// The version a drawn page carries in its name and tag: the text version for a PDF, the pages' for a comic.
    fn version(&self) -> u32 {
        if self.comic { comic::PAGES_VERSION } else { 2 }
    }

    /// The page's tag: the original, the page, the width and the version it was drawn at.
    pub(in crate::api) fn tag(&self, digest: &str, page: usize, width: u32) -> String {
        format!("\"{digest}-{page}-{width}-{}\"", self.version())
    }

    /// Where page `page` (from 1) drawn `width` pixels wide is kept.
    pub(in crate::api) fn kept(&self, dirs: &Dirs, digest: &str, page: usize, width: u32) -> PathBuf {
        let extension = if self.text { "png" } else { "jpg" };
        dirs.pages(digest)
            .join(format!("{page}-{width}-{}.{extension}", self.version()))
    }

    pub(in crate::api) fn media_type(&self) -> &'static str {
        if self.text { "image/png" } else { "image/jpeg" }
    }
}

/// A small map that forgets the entry used longest ago once it is full (Kotlin's access-ordered `LinkedHashMap`).
#[derive(Debug)]
struct Lru<V> {
    cap: usize,
    tick: u64,
    entries: HashMap<String, (u64, V)>,
}

impl<V: Clone> Lru<V> {
    fn new(cap: usize) -> Self {
        Self {
            cap,
            tick: 0,
            entries: HashMap::new(),
        }
    }

    fn get(&mut self, key: &str) -> Option<V> {
        self.tick += 1;
        let tick = self.tick;
        self.entries.get_mut(key).map(|(used, value)| {
            *used = tick;
            value.clone()
        })
    }

    fn put(&mut self, key: String, value: V) {
        self.tick += 1;
        self.entries.insert(key, (self.tick, value));
        if self.entries.len() > self.cap
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (used, _))| *used)
                .map(|(k, _)| k.clone())
        {
            self.entries.remove(&oldest);
        }
    }
}

/// What reading pages keeps in memory.
#[derive(Debug)]
pub(in crate::api) struct Caches {
    layouts: Mutex<Lru<Arc<Layout>>>,
    /// Chapters' markup by `digest\nhref`.
    markups: Mutex<Lru<Arc<String>>>,
    /// At most two pages are drawn at once (`pageGate`).
    gate: tokio::sync::Semaphore,
}

impl Default for Caches {
    fn default() -> Self {
        Self {
            layouts: Mutex::new(Lru::new(32)),
            markups: Mutex::new(Lru::new(400)),
            gate: tokio::sync::Semaphore::new(2),
        }
    }
}

impl Caches {
    /// `keepLayout`: remembered, and kept beside the original; a file that can't be written is made again later.
    pub(in crate::api) fn keep_layout(&self, dirs: &Dirs, digest: &str, json: &str) {
        let parsed = Layout::parse(json);
        let comic = parsed.as_ref().is_some_and(|l| l.comic);
        if let Some(layout) = parsed {
            lock(&self.layouts).put(digest.to_owned(), Arc::new(layout));
        }
        let target = dirs.pages(digest).join(layout_file(comic));
        let _ = std::fs::create_dir_all(dirs.pages(digest));
        let _ = files::write_atomically(&target, json.as_bytes());
    }

    pub(in crate::api) fn markup(&self, key: &str) -> Option<Arc<String>> {
        lock(&self.markups).get(key)
    }

    pub(in crate::api) fn keep_markup(&self, key: String, markup: Arc<String>) {
        lock(&self.markups).put(key, markup);
    }
}

/// The layout file in `pages/<sha>/`: a PDF's `-2` one, or a comic's, which both servers write alike.
fn layout_file(comic: bool) -> &'static str {
    if comic { COMIC_LAYOUT_FILE } else { pdf::LAYOUT_FILE }
}

/// A comic's layout file (`keepLayout`'s `layout-1.json`).
const COMIC_LAYOUT_FILE: &str = "layout-1.json";

fn helper(api: &Api) -> Result<&wordperch_content::helper::Helper, Unread> {
    api.prepare
        .helper
        .as_ref()
        .ok_or(Unread::Internal("no content helper".into()))
}

/// Runs `work` on a blocking thread while holding one of the two drawing permits.
async fn gated<T: Send + 'static>(api: &Arc<Api>, work: impl FnOnce(&Api) -> T + Send + 'static) -> Result<T, Unread> {
    let _permit = api
        .prepare
        .pages
        .gate
        .acquire()
        .await
        .map_err(|e| Unread::Internal(e.to_string()))?;
    let api = api.clone();
    tokio::task::spawn_blocking(move || work(&api))
        .await
        .map_err(|e| Unread::Internal(e.to_string()))
}

/// `layoutOf`: the book's layout, from memory, its file, or the original read again. Only a PDF or a comic has
/// one.
pub(in crate::api) async fn layout(api: &Arc<Api>, digest: &str) -> Result<Arc<Layout>, Unread> {
    if let Some(layout) = lock(&api.prepare.pages.layouts).get(digest) {
        return Ok(layout);
    }
    let dirs = api.prepare.dirs.clone();
    let original = dirs.original(digest);
    let o = original.clone();
    let kind = tokio::task::spawn_blocking(move || format::detect(&o))
        .await
        .map_err(|e| Unread::Internal(e.to_string()))?
        .map_err(|e| Unread::Internal(e.to_string()))?;
    let comic = match kind {
        Format::Pdf => false,
        Format::Comic(_) => true,
        Format::Epub | Format::Ebook(_) | Format::Refused(_) => return Err(Unread::Reader("not_a_pdf")),
    };
    let kept = dirs.pages(digest).join(layout_file(comic));
    if let Some(layout) = std::fs::read_to_string(&kept).ok().as_deref().and_then(Layout::parse) {
        let layout = Arc::new(layout);
        lock(&api.prepare.pages.layouts).put(digest.to_owned(), layout.clone());
        return Ok(layout);
    }
    let d = digest.to_owned();
    let json = gated(api, move |api| {
        let helper = helper(api)?;
        let json = if comic {
            let extracted = api.prepare.dirs.extracted(&d);
            std::fs::create_dir_all(&extracted).map_err(|e| Unread::Internal(e.to_string()))?;
            let book = comic::read(helper, &original, Some(&extracted)).map_err(|e| format::comic_failure(&e))?;
            book.layout_json()
        } else {
            pdf::read(helper, &original)
                .map_err(|e| format::pdf_failure(&e))?
                .layout
                .to_json()
        };
        api.prepare.pages.keep_layout(&api.prepare.dirs, &d, &json);
        Ok::<_, Unread>(json)
    })
    .await??;
    Layout::parse(&json)
        .map(Arc::new)
        .ok_or_else(|| Unread::Internal("unreadable layout".into()))
}

/// The series and issue number of the book with original `digest`, as its ComicInfo.xml gives them (`nextIssue`'s
/// `layoutOf`): `None` without an original, for a book that isn't a comic or a PDF, or for one with no series.
pub(in crate::api) async fn comic_issue(
    api: &Arc<Api>,
    digest: &str,
) -> Result<Option<(String, Option<String>)>, Unread> {
    let original = api.prepare.dirs.original(digest);
    if !std::fs::symlink_metadata(&original).is_ok_and(|m| m.file_type().is_file()) {
        return Ok(None);
    }
    match layout(api, digest).await {
        Ok(layout) if layout.comic => Ok(layout.series.clone().map(|series| (series, layout.number.clone()))),
        Ok(_) | Err(Unread::Reader(_)) => Ok(None),
        Err(other) => Err(other),
    }
}

/// Draws page `page` (from 1) `width` pixels wide into `target`, through a temporary file beside it.
fn draw(api: &Api, digest: &str, layout: &Layout, page: usize, width: u32, target: &Path) -> Result<Vec<u8>, Unread> {
    let helper = helper(api)?;
    let original = api.prepare.dirs.original(digest);
    let dir = target.parent().ok_or(Unread::Internal("no page directory".into()))?;
    std::fs::create_dir_all(dir).map_err(|e| Unread::Internal(e.to_string()))?;
    let part = files::temp(dir, "page-", ".part").map_err(|e| Unread::Internal(e.to_string()))?;
    let drawn = if layout.comic {
        let extracted = api.prepare.dirs.extracted(digest);
        comic::render(helper, &original, page - 1, width, Some(&extracted), part.clone())
            .map(drop)
            .map_err(|e| format::comic_failure(&e))
    } else {
        pdf::render(helper, &original, page - 1, width, layout.text, part.clone())
            .map(drop)
            .map_err(|e| format::pdf_failure(&e))
    };
    let moved = drawn.and_then(|()| std::fs::rename(&part, target).map_err(|e| Unread::Internal(e.to_string())));
    let _ = std::fs::remove_file(&part);
    moved?;
    std::fs::read(target).map_err(|e| Unread::Internal(e.to_string()))
}

/// Page `page` drawn `width` wide, from its file or drawn now: whether it was drawn now, and its bytes.
pub(in crate::api) async fn page(
    api: &Arc<Api>,
    digest: &str,
    layout: &Arc<Layout>,
    page: usize,
    width: u32,
) -> Result<(bool, Vec<u8>), Unread> {
    let kept = layout.kept(&api.prepare.dirs, digest, page, width);
    if let Some(bytes) = files::read(&kept) {
        return Ok((false, bytes));
    }
    let (layout, digest) = (layout.clone(), digest.to_owned());
    gated(api, move |api| {
        if let Some(bytes) = files::read(&kept) {
            return Ok((false, bytes));
        }
        draw(api, &digest, &layout, page, width, &kept).map(|bytes| (true, bytes))
    })
    .await?
}

/// The words on page `page` (from 1), found a chapter at a time and kept (`pdfWords`).
pub(in crate::api) async fn words(api: &Arc<Api>, digest: &str, page: usize) -> Result<String, Unread> {
    let dir = api.prepare.dirs.pages(digest);
    let read = move |dir: &Path| {
        std::fs::read_to_string(dir.join(pdf::words_file(page)))
            .ok()
            .filter(|json| serde_json::from_str::<Value>(json).is_ok())
    };
    if let Some(json) = read(&dir) {
        return Ok(json);
    }
    let original = api.prepare.dirs.original(digest);
    gated(api, move |api| {
        if let Some(json) = read(&dir) {
            return Ok(json);
        }
        let helper = helper(api)?;
        let chapter = pdf::read_words(helper, &original, page - 1).map_err(|e| format::pdf_failure(&e))?;
        let _ = std::fs::create_dir_all(&dir);
        for (n, words) in &chapter {
            let _ = files::write_atomically(&dir.join(pdf::words_file(n + 1)), words.to_json().as_bytes());
        }
        chapter
            .get(&(page - 1))
            .map(pdf::PdfWords::to_json)
            .ok_or(Unread::Reader("page_not_found"))
    })
    .await?
}

/// A page drawn on demand: the rest are queued, once a day at most, so a job the owner cancelled isn't started again
/// by the next page turn.
pub(in crate::api) async fn queue_rest(
    api: &Arc<Api>,
    principal: &str,
    digest: &str,
    width: u32,
    title: Option<String>,
) {
    let (p, subject) = (principal.to_owned(), format!("{digest}/{width}"));
    let Ok(id) = wordperch_accounts::uuid() else { return };
    let title = title.map_or_else(
        || "Draw a book's pages".to_owned(),
        |t| format!("Draw the pages of “{t}”"),
    );
    let queued = api
        .db(move |store| {
            let wanted = store.read(|db| {
                Ok::<_, wordperch_accounts::Error>(wordperch_jobs::wants(
                    db,
                    PDF_PAGES_JOB,
                    &subject,
                    PAGES_JOB_SECONDS,
                    now(),
                )?)
            })?;
            if !wanted {
                return Ok(());
            }
            store.write(|tx| {
                wordperch_jobs::submit_unless_finished(
                    tx,
                    &id,
                    PDF_PAGES_JOB,
                    &subject,
                    &title,
                    Some(&p),
                    PAGES_JOB_SECONDS,
                    now(),
                )?;
                Ok(())
            })
        })
        .await;
    if let Err(error) = queued {
        tracing::warn!(%error, "A book's pages could not be queued");
    }
}

/// Starts the `pdf_pages` runner: one job at a time, as Kotlin's single lane.
pub(in crate::api) fn spawn(api: &Arc<Api>) {
    let api = api.clone();
    tokio::spawn(async move {
        let share = Share {
            kind: PDF_PAGES_JOB,
            prefix: "",
        };
        let mut recovered = false;
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if !*api.upstream.ready_signal().borrow() || api.library_served().await != Some(true) {
                continue;
            }
            if !recovered {
                let _ = api
                    .db(move |store| store.write(|tx| Ok(wordperch_jobs::recover(tx, share, now())?)))
                    .await;
                recovered = true;
            }
            let waiting = api.db(move |store| store.read(|db| Ok(wordperch_jobs::waiting(db, share)?)));
            if !waiting.await.unwrap_or(false) {
                continue;
            }
            let Ok(token) = wordperch_crypto::tokens::secret_token() else {
                continue;
            };
            let token = token[..32].to_owned();
            let claimed = api
                .db(move |store| store.write(|tx| Ok(wordperch_jobs::claim(tx, share, &token, now())?)))
                .await;
            if let Ok(Some(run)) = claimed {
                launch(&api, &run).await;
            }
        }
    });
}

/// Why a pages job ended without finishing.
enum Ended {
    Failed(&'static str),
    Superseded,
}

async fn launch(api: &Arc<Api>, run: &Run) {
    let ended = match draw_all(api, run).await {
        Ok(()) => Some(("done", None)),
        Err(Ended::Failed(reason)) => Some(("failed", Some(reason))),
        Err(Ended::Superseded) => None,
    };
    let run = run.clone();
    let written = api
        .db(move |store| {
            store.write(|tx| {
                match ended {
                    Some((state, failure)) => wordperch_jobs::finish(tx, &run, state, failure, now())?,
                    None => wordperch_jobs::release(tx, &run)?,
                }
                Ok(())
            })
        })
        .await;
    if let Err(error) = written {
        tracing::warn!(%error, "A pages job's end could not be recorded");
    }
}

/// Reports progress; a run the owner paused or cancelled stops here.
async fn report(api: &Arc<Api>, run: &Run, done: usize, total: usize, checkpoint: Option<String>) -> Result<(), Ended> {
    let run = run.clone();
    let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    let (done, total) = (count(done), count(total));
    let kept = api
        .db(move |store| {
            store.write(|tx| {
                Ok(wordperch_jobs::report(
                    tx,
                    &run,
                    done,
                    Some(total),
                    checkpoint.as_deref(),
                )?)
            })
        })
        .await
        .unwrap_or(false);
    if kept { Ok(()) } else { Err(Ended::Superseded) }
}

/// The job: every page of the book at the subject's width, those already drawn skipped.
async fn draw_all(api: &Arc<Api>, run: &Run) -> Result<(), Ended> {
    let (digest, width) = run.subject.split_once('/').unwrap_or((&run.subject, ""));
    let width = width
        .parse::<u32>()
        .ok()
        .filter(|w| pdf::PAGE_WIDTHS.contains(w))
        .ok_or(Ended::Failed("original_missing"))?;
    if !wordperch_library::offline::is_digest(digest) {
        return Err(Ended::Failed("unexpected_error"));
    }
    let digest = digest.to_owned();
    if !files::is_file(&api.prepare.dirs.original(&digest)) {
        return Err(Ended::Failed("original_missing"));
    }
    let layout = match layout(api, &digest).await {
        Ok(layout) => layout,
        // Not a book read page by page: it has none to draw.
        Err(Unread::Reader("not_a_pdf")) => return Ok(()),
        Err(_) => return Err(Ended::Failed("unexpected_error")),
    };
    let total = layout.pages.len();
    let dirs = &api.prepare.dirs;
    let mut done = (1..=total)
        .filter(|&p| files::is_file(&layout.kept(dirs, &digest, p, width)))
        .count();
    report(api, run, done, total, None).await?;
    for number in 1..=total {
        let Ok((drew, _)) = page(api, &digest, &layout, number, width).await else {
            return Err(Ended::Failed("unexpected_error"));
        };
        if drew {
            done += 1;
            report(api, run, done, total, Some(number.to_string())).await?;
        }
    }
    Ok(())
}
