use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wordperch_library_api::offline::Offline as _;
use wordperch_reading_api::prepared::Prepared as _;

use serde_json::Value;
use wordperch_content::{comic, pdf, picture};
use wordperch_core::language::Language;
use wordperch_jobs_api::titles;
use wordperch_jobs_api::{Queue as _, Run, Share, Submission};
use wordperch_store::now;

use super::files::{self, Dirs};
use super::format::{self, Format, Unread};
use super::{ReadingCopy, lock};
use crate::Services;
use crate::api::Api;

pub(in crate::api) const PDF_PAGES_JOB: &str = "pdf_pages";
pub(in crate::api) const PAGES_JOB_SECONDS: i64 = 86_400;

#[derive(Debug)]
pub(in crate::api) struct Layout {
    pub(in crate::api) json: String,
    pub(in crate::api) text: bool,
    pub(in crate::api) comic: bool,
    pub(in crate::api) pages: Vec<String>,
    pub(in crate::api) name: &'static str,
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

    pub(super) fn places(&self) -> Vec<(String, usize)> {
        let value: Value = serde_json::from_str(&self.json).unwrap_or_default();
        let offsets = value.get("pages").and_then(Value::as_array);
        let offset = |page: usize| offsets?.get(page)?.get("offset")?.as_u64();
        self.pages
            .iter()
            .enumerate()
            .map(|(page, href)| {
                let offset = offset(page).and_then(|o| usize::try_from(o).ok());
                (href.clone(), offset.unwrap_or(0))
            })
            .collect()
    }

    fn version(&self) -> u32 {
        if self.comic { comic::PAGES_VERSION } else { 2 }
    }

    pub(in crate::api) fn tag(&self, digest: &str, page: usize, width: u32) -> String {
        format!("\"{digest}-{page}-{width}-{}\"", self.version())
    }

    pub(in crate::api) fn kept(&self, dirs: &Dirs, digest: &str, page: usize, width: u32) -> PathBuf {
        let extension = if self.text { "png" } else { "jpg" };
        dirs.pages(digest)
            .join(format!("{page}-{width}-{}.{extension}", self.version()))
    }

    pub(in crate::api) fn media_type(&self) -> &'static str {
        if self.text { "image/png" } else { "image/jpeg" }
    }
}

#[derive(Debug)]
pub(super) struct Lru<V> {
    cap: usize,
    tick: u64,
    entries: HashMap<String, (u64, V)>,
}

impl<V: Clone> Lru<V> {
    pub(super) fn new(cap: usize) -> Self {
        Self {
            cap,
            tick: 0,
            entries: HashMap::new(),
        }
    }

    pub(super) fn get(&mut self, key: &str) -> Option<V> {
        self.tick += 1;
        let tick = self.tick;
        self.entries.get_mut(key).map(|(used, value)| {
            *used = tick;
            value.clone()
        })
    }

    pub(super) fn put(&mut self, key: String, value: V) {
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

    pub(super) fn remove(&mut self, key: &str) {
        self.entries.remove(key);
    }
}

#[derive(Debug)]
pub(in crate::api) struct Caches {
    layouts: Mutex<Lru<Arc<Layout>>>,
    markups: Mutex<Lru<Arc<str>>>,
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
    pub(in crate::api) fn keep_layout(&self, dirs: &Dirs, digest: &str, json: &str) {
        let parsed = Layout::parse(json);
        let comic = parsed.as_ref().is_some_and(|l| l.comic);
        if let Some(layout) = parsed {
            lock(&self.layouts).put(digest.to_owned(), Arc::new(layout));
        }
        let target = dirs.pages(digest).join(layout_file(comic));
        drop(std::fs::create_dir_all(dirs.pages(digest)));
        drop(files::write_atomically(&target, json.as_bytes()));
    }

    pub(in crate::api) fn markup(&self, key: &str) -> Option<Arc<str>> {
        lock(&self.markups).get(key)
    }

    pub(in crate::api) fn keep_markup(&self, key: String, markup: Arc<str>) {
        lock(&self.markups).put(key, markup);
    }
}

fn layout_file(comic: bool) -> &'static str {
    if comic { COMIC_LAYOUT_FILE } else { pdf::LAYOUT_FILE }
}

const COMIC_LAYOUT_FILE: &str = "layout-1.json";

pub(super) fn helper<S: Services>(api: &Api<S>) -> Result<&wordperch_content::helper::Helper, Unread> {
    api.prepare
        .helper
        .as_ref()
        .ok_or(Unread::Internal("no content helper".into()))
}

async fn gated<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    work: impl FnOnce(&Api<S>) -> T + Send + 'static,
) -> Result<T, Unread> {
    let _permit = api
        .prepare
        .pages
        .gate
        .acquire()
        .await
        .map_err(|e| Unread::Internal(e.to_string()))?;
    let api = Arc::clone(api);
    tokio::task::spawn_blocking(move || work(&api))
        .await
        .map_err(|e| Unread::Internal(e.to_string()))
}

pub(in crate::api) async fn layout<S: Services>(api: &Arc<Api<S>>, digest: &str) -> Result<Arc<Layout>, Unread> {
    if let Some(layout) = lock(&api.prepare.pages.layouts).get(digest) {
        return Ok(layout);
    }
    let dirs = api.prepare.dirs.clone();
    let original = dirs.original::<S>(digest);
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
        lock(&api.prepare.pages.layouts).put(digest.to_owned(), Arc::clone(&layout));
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

pub(super) async fn keep_starts<S: Services>(api: &Arc<Api<S>>, copy: &ReadingCopy) {
    if copy.text_version != pdf::TEXT_VERSION {
        return;
    }
    let edition = copy.edition_id.clone();
    let known = api
        .db(move |store| store.read(|db| S::ReadingPrepared::has_pages(db, &edition)))
        .await;
    if !matches!(known, Ok(false)) {
        return;
    }
    let Ok(layout) = layout(api, &copy.source_sha256).await else {
        return;
    };
    let edition = copy.edition_id.clone();
    let kept = api
        .db(move |store| store.write(|tx| S::ReadingPrepared::keep_pages(tx, &edition, &layout.places())))
        .await;
    if let Err(why) = kept {
        tracing::warn!(%why, "Where a PDF's pages begin could not be kept");
    }
}

pub(in crate::api) async fn comic_issue<S: Services>(
    api: &Arc<Api<S>>,
    digest: &str,
) -> Result<Option<(String, Option<String>)>, Unread> {
    let original = api.prepare.dirs.original::<S>(digest);
    if !std::fs::symlink_metadata(&original).is_ok_and(|m| m.file_type().is_file()) {
        return Ok(None);
    }
    match layout(api, digest).await {
        Ok(layout) if layout.comic => Ok(layout.series.clone().map(|series| (series, layout.number.clone()))),
        Ok(_) | Err(Unread::Reader(_)) => Ok(None),
        Err(other) => Err(other),
    }
}

fn draw<S: Services>(
    api: &Api<S>,
    digest: &str,
    layout: &Layout,
    page: usize,
    width: u32,
    target: &Path,
) -> Result<Vec<u8>, Unread> {
    let helper = helper(api)?;
    let original = api.prepare.dirs.original::<S>(digest);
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
    drop(std::fs::remove_file(&part));
    moved?;
    std::fs::read(target).map_err(|e| Unread::Internal(e.to_string()))
}

pub(in crate::api) async fn fitted<S: Services>(
    api: &Arc<Api<S>>,
    bytes: Vec<u8>,
    media: String,
    width: u32,
) -> Result<(Vec<u8>, String), Unread> {
    gated(api, move |api| {
        let drawn = picture::fitted(helper(api)?, &bytes, width).unwrap_or_else(|error| {
            tracing::warn!(error = %error, "a book's picture could not be fitted");
            None
        });
        Ok(match drawn {
            Some(drawn) => {
                let media = picture::media_type(&drawn).map_or(media, str::to_owned);
                (drawn, media)
            }
            None => (bytes, media),
        })
    })
    .await?
}

pub(in crate::api) async fn page<S: Services>(
    api: &Arc<Api<S>>,
    digest: &str,
    layout: &Arc<Layout>,
    page: usize,
    width: u32,
) -> Result<(bool, Vec<u8>), Unread> {
    let kept = layout.kept(&api.prepare.dirs, digest, page, width);
    if let Some(bytes) = files::read(&kept) {
        return Ok((false, bytes));
    }
    let (layout, digest) = (Arc::clone(layout), digest.to_owned());
    gated(api, move |api| {
        if let Some(bytes) = files::read(&kept) {
            return Ok((false, bytes));
        }
        draw(api, &digest, &layout, page, width, &kept).map(|bytes| (true, bytes))
    })
    .await?
}

pub(in crate::api) async fn words<S: Services>(api: &Arc<Api<S>>, digest: &str, page: usize) -> Result<String, Unread> {
    let dir = api.prepare.dirs.pages(digest);
    let read = move |dir: &Path| {
        std::fs::read_to_string(dir.join(pdf::words_file(page)))
            .ok()
            .filter(|json| serde_json::from_str::<Value>(json).is_ok())
    };
    if let Some(json) = read(&dir) {
        return Ok(json);
    }
    let original = api.prepare.dirs.original::<S>(digest);
    gated(api, move |api| {
        if let Some(json) = read(&dir) {
            return Ok(json);
        }
        let helper = helper(api)?;
        let chapter = pdf::read_words(helper, &original, page - 1).map_err(|e| format::pdf_failure(&e))?;
        drop(std::fs::create_dir_all(&dir));
        for (n, words) in &chapter {
            drop(files::write_atomically(
                &dir.join(pdf::words_file(n + 1)),
                words.to_json().as_bytes(),
            ));
        }
        chapter
            .get(&(page - 1))
            .map(pdf::PdfWords::to_json)
            .ok_or(Unread::Reader("page_not_found"))
    })
    .await?
}

pub(in crate::api) async fn queue_rest<S: Services>(
    api: &Arc<Api<S>>,
    principal: &str,
    digest: &str,
    width: u32,
    title: Option<String>,
) {
    let (p, subject) = (principal.to_owned(), format!("{digest}/{width}"));
    let Ok(id) = wordperch_store::uuid() else { return };
    let title = title.map_or_else(
        || titles::draw_pages(Language::English).to_owned(),
        |t| titles::draw_pages_of(&t, Language::English),
    );
    let queued = api
        .db(move |store| {
            let wanted = store.read(|db| {
                Ok::<_, wordperch_store::Error>(S::Jobs::wants(db, PDF_PAGES_JOB, &subject, PAGES_JOB_SECONDS, now())?)
            })?;
            if !wanted {
                return Ok(());
            }
            store.write(|tx| {
                S::Jobs::submit_unless_finished(
                    tx,
                    Submission {
                        id: &id,
                        kind: PDF_PAGES_JOB,
                        subject: &subject,
                        title: &title,
                        principal: Some(&p),
                    },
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

pub(in crate::api) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let share = Share {
            kind: PDF_PAGES_JOB,
            prefix: "",
        };
        api.queue.started().await;
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if !api.serves_books().await {
                continue;
            }
            let waiting = api.db(move |store| store.read(|db| Ok(S::Jobs::waiting(db, share)?)));
            if !waiting.await.unwrap_or(false) {
                continue;
            }
            let Ok(token) = wordperch_crypto::tokens::secret_token() else {
                continue;
            };
            let token = token[..32].to_owned();
            let claimed = api
                .db(move |store| store.write(|tx| Ok(S::Jobs::claim(tx, share, &token, now())?)))
                .await;
            if let Ok(Some(run)) = claimed {
                launch(&api, &run).await;
            }
        }
    });
}

enum Ended {
    Failed(&'static str),
    Superseded,
}

async fn launch<S: Services>(api: &Arc<Api<S>>, run: &Run) {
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
                    Some((state, failure)) => S::Jobs::finish(tx, &run, state, failure, now())?,
                    None => S::Jobs::release(tx, &run)?,
                }
                Ok(())
            })
        })
        .await;
    if let Err(error) = written {
        tracing::warn!(%error, "A pages job's end could not be recorded");
    }
}

async fn report<S: Services>(
    api: &Arc<Api<S>>,
    run: &Run,
    done: usize,
    total: usize,
    checkpoint: Option<String>,
) -> Result<(), Ended> {
    let run = run.clone();
    let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    let (done, total) = (count(done), count(total));
    let kept = api
        .db(move |store| store.write(|tx| Ok(S::Jobs::report(tx, &run, done, Some(total), checkpoint.as_deref())?)))
        .await
        .unwrap_or(false);
    if kept { Ok(()) } else { Err(Ended::Superseded) }
}

async fn draw_all<S: Services>(api: &Arc<Api<S>>, run: &Run) -> Result<(), Ended> {
    let (digest, width) = run.subject.split_once('/').unwrap_or((&run.subject, ""));
    let width = width
        .parse::<u32>()
        .ok()
        .filter(|w| pdf::PAGE_WIDTHS.contains(w))
        .ok_or(Ended::Failed("original_missing"))?;
    if !S::LibraryOffline::is_digest(digest) {
        return Err(Ended::Failed("unexpected_error"));
    }
    let digest = digest.to_owned();
    if !files::is_file(&api.prepare.dirs.original::<S>(&digest)) {
        return Err(Ended::Failed("original_missing"));
    }
    let layout = match layout(api, &digest).await {
        Ok(layout) => layout,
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
