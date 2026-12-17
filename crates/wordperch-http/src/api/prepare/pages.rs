//! A book read page by page (Kotlin `Library.layoutOf`, `pdfPage`, `pdfWords` and the `pdf_pages` job, #124, #150):
//! its layout, kept beside the original as `layout-2.json`; each page drawn once at a width the reader picks and
//! kept as `<page>-<width>-2.png` (a scan's as `.jpg`); and the words on each page, found a chapter at a time and
//! kept as `words-<page>-2.json`. The `-2` in every name and tag is the text version they belong to, so a server
//! rolled back to, which draws `<page>-<width>.png` for `wp-pdf-text-1`, never serves one of these for its own text.
//!
//! At most two pages are drawn at once, by the content helper ([`wordperch_content::pdf`]). A page drawn on demand
//! queues the `pdf_pages` job, which draws the rest ahead of the reader; the front door runs those jobs, Kotlin's
//! `pdf-pages-runs` switch keeps its own runner off.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use wordperch_accounts::now;
use wordperch_content::pdf;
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
    /// Each page's chapter.
    pub(in crate::api) pages: Vec<String>,
    pub(in crate::api) name: &'static str,
}

impl Layout {
    fn parse(json: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(json).ok()?;
        let text = value.get("text")?.as_bool()?;
        let pages = value
            .get("pages")?
            .as_array()?
            .iter()
            .map(|p| p.get("href").and_then(Value::as_str).map(str::to_owned))
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            json: json.to_owned(),
            text,
            pages,
            name: if text { "pdf" } else { "pdf-scan" },
        })
    }

    /// Where page `page` (from 1) drawn `width` pixels wide is kept.
    pub(in crate::api) fn kept(&self, dirs: &Dirs, digest: &str, page: usize, width: u32) -> PathBuf {
        let extension = if self.text { "png" } else { "jpg" };
        dirs.pages(digest).join(format!("{page}-{width}-2.{extension}"))
    }

    pub(in crate::api) fn media_type(&self) -> &'static str {
        if self.text { "image/png" } else { "image/jpeg" }
    }
}

/// The page's tag: the original, the page, the width and the text version.
pub(in crate::api) fn tag(digest: &str, page: usize, width: u32) -> String {
    format!("\"{digest}-{page}-{width}-2\"")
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
        if let Some(layout) = Layout::parse(json) {
            lock(&self.layouts).put(digest.to_owned(), Arc::new(layout));
        }
        let target = dirs.pages(digest).join(pdf::LAYOUT_FILE);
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

/// `layoutOf`: the book's layout, from memory, its file, or the original read again. Only a PDF has one.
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
    match kind {
        Format::Pdf => {}
        Format::Unported => return Err(Unread::Unported),
        Format::Epub | Format::Ebook(_) | Format::Refused(_) => return Err(Unread::Reader("not_a_pdf")),
    }
    let kept = dirs.pages(digest).join(pdf::LAYOUT_FILE);
    if let Some(layout) = std::fs::read_to_string(&kept).ok().as_deref().and_then(Layout::parse) {
        let layout = Arc::new(layout);
        lock(&api.prepare.pages.layouts).put(digest.to_owned(), layout.clone());
        return Ok(layout);
    }
    let d = digest.to_owned();
    let json = gated(api, move |api| {
        let helper = api
            .prepare
            .helper
            .as_ref()
            .ok_or(Unread::Internal("no content helper".into()))?;
        let book = pdf::read(helper, &original).map_err(|e| format::pdf_failure(&e))?;
        let json = book.layout.to_json();
        api.prepare.pages.keep_layout(&api.prepare.dirs, &d, &json);
        Ok::<_, Unread>(json)
    })
    .await??;
    Layout::parse(&json)
        .map(Arc::new)
        .ok_or_else(|| Unread::Internal("unreadable layout".into()))
}

/// Draws page `page` (from 1) `width` pixels wide into `target`, through a temporary file beside it.
fn draw(
    api: &Api,
    original: &Path,
    layout: &Layout,
    page: usize,
    width: u32,
    target: &Path,
) -> Result<Vec<u8>, Unread> {
    let helper = api
        .prepare
        .helper
        .as_ref()
        .ok_or(Unread::Internal("no content helper".into()))?;
    let dir = target.parent().ok_or(Unread::Internal("no page directory".into()))?;
    let part = files::temp(dir, "page-", ".part").map_err(|e| Unread::Internal(e.to_string()))?;
    let drawn =
        pdf::render(helper, original, page - 1, width, layout.text, part.clone()).map_err(|e| format::pdf_failure(&e));
    let moved = drawn.and_then(|_| std::fs::rename(&part, target).map_err(|e| Unread::Internal(e.to_string())));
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
    let (layout, original) = (layout.clone(), api.prepare.dirs.original(digest));
    gated(api, move |api| {
        if let Some(bytes) = files::read(&kept) {
            return Ok((false, bytes));
        }
        draw(api, &original, &layout, page, width, &kept).map(|bytes| (true, bytes))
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
        let helper = api
            .prepare
            .helper
            .as_ref()
            .ok_or(Unread::Internal("no content helper".into()))?;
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
        // Not a PDF this server reads: its pages are drawn when read.
        Err(Unread::Unported | Unread::Reader("not_a_pdf")) => return Ok(()),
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
