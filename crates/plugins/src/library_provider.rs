mod extras;
mod mapping;
mod people;
use mapping::{book, listing, person, reference};
use people::Guests;
mod imports;
mod transport;
mod world;
use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant};
use transport::Permit;
pub(crate) use transport::Remote;

use serde_json::Value;
use tokio::sync::{Mutex, mpsc};
use wasmtime::component::{Component, HasSelf, Linker};
use wasmtime::{Engine, Store, StoreLimits, StoreLimitsBuilder, Trap, UpdateDeadline};
use wordperch_library_provider_api::{
    AgeLimit, BookListing, BookRef, Call, Capability, CatalogPage, ChangePage, ContentReceipt, ContentSink, Cover,
    LibraryCollection, LibraryFailure, LibraryInstallation, LibraryProvider, LibrarySection, LinkedAccount,
    PageRequest, Part, Person, PersonDetail, ProgressLocator, ReadingList, ReadingListItem, SeriesFilter,
    SeriesListing, SeriesMetadata, SeriesPage, SeriesRef, Span,
};

use self::world::exports::wordperch::plugin::library_provider as wit;
use self::world::wordperch::plugin::{library_types, library_upstream};
use self::world::{LibraryPlugin, LibraryPluginPre};

pub const CALL_TIMEOUT: Duration = Duration::from_secs(10);
const PLACE_WAIT: Duration = Duration::from_secs(20);
const FUEL: u64 = 10_000_000_000;
const MEMORY: usize = 16 * 1024 * 1024;
const MOST_READ: usize = 64 * 1024;
const IMPORTS: [&str; 2] = [
    "wordperch:plugin/library-upstream@2.0.0",
    "wordperch:plugin/library-types@2.0.0",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Unavailable,
    Contract,
}

pub trait Upstream: Send + Sync {
    fn ask(&self, op: &str, input: &Value) -> Result<Value, Refused>;
    fn open(&self, account: &Value, book: &str) -> Option<Box<dyn Read + Send>>;
}

#[derive(Debug, thiserror::Error)]
#[error("not a library provider: {0}")]
pub struct Refusal(String);

struct State {
    request: Option<transport::Request>,
    upstream: Option<Arc<dyn Upstream>>,
    files: HashMap<i32, Box<dyn Read + Send>>,
    sink: Option<mpsc::Sender<Vec<u8>>>,
    limits: StoreLimits,
    deadline: Instant,
}

struct Live {
    store: Store<State>,
    guests: Guests,
}

#[derive(Clone)]
pub struct WasmLibraryProvider {
    engine: Engine,
    ready: LibraryPluginPre<State>,
    upstream: Option<Arc<dyn Upstream>>,
    remote: Option<Remote>,
    capabilities: Vec<Capability>,
    live: Arc<Mutex<Option<Live>>>,
}

impl std::fmt::Debug for WasmLibraryProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WasmLibraryProvider").finish_non_exhaustive()
    }
}

impl WasmLibraryProvider {
    pub fn new(engine: Engine, component: &Component, upstream: Arc<dyn Upstream>) -> Result<Self, Refusal> {
        let imports: Vec<String> = component
            .component_type()
            .imports(&engine)
            .map(|(name, _)| name.to_owned())
            .filter(|name| !IMPORTS.contains(&name.as_str()))
            .collect();
        if !imports.is_empty() {
            return Err(Refusal(format!("it imports {}", imports.join(", "))));
        }
        let ready = ready(&engine, component).map_err(|e| Refusal(e.to_string()))?;
        Ok(Self {
            engine,
            ready,
            upstream: Some(upstream),
            remote: None,
            capabilities: vec![],
            live: Arc::new(Mutex::new(None)),
        })
    }

    async fn fresh(&self) -> Result<Live, LibraryFailure> {
        let state = State {
            upstream: self.upstream.clone(),
            request: None,
            files: HashMap::new(),
            sink: None,
            limits: StoreLimitsBuilder::new()
                .memory_size(MEMORY)
                .memories(1)
                .tables(16)
                .table_elements(10_000)
                .instances(32)
                .build(),
            deadline: Instant::now() + CALL_TIMEOUT,
        };
        let mut store = Store::new(&self.engine, state);
        store.limiter(|state| &mut state.limits);
        store.epoch_deadline_callback(|context| {
            Ok(if Instant::now() >= context.data().deadline {
                UpdateDeadline::Interrupt
            } else {
                UpdateDeadline::Yield(1)
            })
        });
        drop(store.set_fuel(FUEL));
        store.set_epoch_deadline(1);
        let instance = self
            .ready
            .instance_pre()
            .instantiate_async(&mut store)
            .await
            .map_err(|error| failure(&error))?;
        let guests = Guests::of(&mut store, &instance).map_err(|error| failure(&error))?;
        Ok(Live { store, guests })
    }

    async fn run<R>(
        &self,
        key: &str,
        permit: Permit<'_>,
        sink: Option<mpsc::Sender<Vec<u8>>>,
        call: impl AsyncFnOnce(&mut Store<State>, &wit::Guest, &str) -> wasmtime::Result<Result<R, String>>,
    ) -> Result<R, LibraryFailure> {
        self.ask(key, permit, sink, async |store, guests, link| {
            call(store, guests.library.wordperch_plugin_library_provider(), link).await
        })
        .await
    }

    async fn ask<R>(
        &self,
        key: &str,
        permit: Permit<'_>,
        sink: Option<mpsc::Sender<Vec<u8>>>,
        call: impl AsyncFnOnce(&mut Store<State>, &Guests, &str) -> wasmtime::Result<Result<R, String>>,
    ) -> Result<R, LibraryFailure> {
        let timeout = if sink.is_some() && self.remote.is_some() {
            Duration::from_secs(180)
        } else {
            CALL_TIMEOUT
        };
        let _capacity = tokio::time::timeout(PLACE_WAIT, transport::CAPACITY.acquire())
            .await
            .ok()
            .and_then(Result::ok)
            .ok_or(LibraryFailure::UNAVAILABLE)?;
        let outcome = tokio::time::timeout(timeout, async {
            let request = self.remote.as_ref().map(|r| r.request(key, permit)).transpose()?;
            let link = if request.is_some() { "@reader" } else { key };
            let mut kept = match &self.remote {
                Some(_) => None,
                None => Some(self.live.lock().await),
            };
            let mut live = match kept.as_mut().and_then(|kept| kept.take()) {
                Some(live) => live,
                None => self.fresh().await?,
            };
            let state = live.store.data_mut();
            state.deadline = Instant::now() + timeout;
            state.request = request;
            state.sink = sink;
            state.files.clear();
            live.store.set_fuel(FUEL).map_err(|_| LibraryFailure::CONTRACT)?;
            live.store.set_epoch_deadline(1);
            let answer = call(&mut live.store, &live.guests, link).await;
            let state = live.store.data_mut();
            state.sink = None;
            state.files.clear();
            let answer = answer.map_err(|error| failure(&error))?;
            if answer.is_ok()
                && matches!(permit, Permit::Content(_, _) | Permit::Part(_, _))
                && state.request.as_ref().is_some_and(|r| r.delivered.is_none())
            {
                return Err(LibraryFailure::INCOMPLETE);
            }
            if let Some(mut kept) = kept {
                *kept = Some(live);
            }
            answer.map_err(|code| LibraryFailure::of(&code).unwrap_or(LibraryFailure::CONTRACT))
        });
        outcome.await.unwrap_or(Err(LibraryFailure::UNAVAILABLE))
    }
}

fn ready(engine: &Engine, component: &Component) -> wasmtime::Result<LibraryPluginPre<State>> {
    let mut linker = Linker::new(engine);
    LibraryPlugin::add_to_linker::<_, HasSelf<State>>(&mut linker, |state| state)?;
    LibraryPluginPre::new(linker.instantiate_pre(component)?)
}

fn failure(error: &wasmtime::Error) -> LibraryFailure {
    match error.downcast_ref::<Trap>() {
        Some(Trap::Interrupt | Trap::OutOfFuel) => LibraryFailure::UNAVAILABLE,
        _ => LibraryFailure::CONTRACT,
    }
}

impl library_types::Host for State {}

impl LibraryProvider for WasmLibraryProvider {
    fn kind(&self) -> &'static str {
        "wasm"
    }

    fn capabilities(&self) -> &[Capability] {
        &self.capabilities
    }

    fn installation<'a>(&'a self, owner: &'a str) -> Call<'a, LibraryInstallation> {
        Box::pin(async move {
            let i = self
                .run(owner, Permit::Read, None, async |s, p, link| {
                    p.call_installation(s, link).await
                })
                .await?;
            Ok(LibraryInstallation {
                install_id: i.install_id,
                version: i.version,
                administrator: i.administrator,
            })
        })
    }

    fn account<'a>(&'a self, link: &'a str) -> Call<'a, LinkedAccount> {
        Box::pin(async move {
            let a = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_account(s, link).await
                })
                .await?;
            Ok(LinkedAccount {
                id: a.id,
                name: a.name,
                created_at: a.created_at,
                can_download: a.can_download,
                age_limit: a.age_limit.map(|l| AgeLimit {
                    rating: l.rating,
                    include_unrated: l.include_unrated,
                }),
            })
        })
    }

    fn libraries<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibrarySection>> {
        Box::pin(async move {
            let found = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_libraries(s, link).await
                })
                .await?;
            Ok(found
                .into_iter()
                .map(|l| LibrarySection { id: l.id, name: l.name })
                .collect())
        })
    }

    fn catalog<'a>(&'a self, link: &'a str, page: PageRequest) -> Call<'a, CatalogPage> {
        Box::pin(async move {
            let (n, size) = (mapping::size(page.page), mapping::size(page.size));
            let found = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_catalog(s, link, n, size).await
                })
                .await?;
            Ok(CatalogPage {
                rows: found.rows.into_iter().map(listing).collect(),
                has_more: found.has_more,
            })
        })
    }

    fn books<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookListing>> {
        Box::pin(async move {
            let found = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_books(s, link, series).await
                })
                .await?;
            Ok(found.into_iter().map(book).collect())
        })
    }

    fn reading_order<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookRef>> {
        Box::pin(async move {
            let found = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_reading_order(s, link, series).await
                })
                .await?;
            Ok(found
                .into_iter()
                .map(|b| BookRef {
                    id: b.id,
                    title: b.title,
                })
                .collect())
        })
    }

    fn series<'a>(
        &'a self,
        link: &'a str,
        page: PageRequest,
        filter: Option<&'a SeriesFilter>,
    ) -> Call<'a, SeriesPage> {
        Box::pin(async move {
            let (n, size) = (mapping::size(page.page), mapping::size(page.size));
            let filter = filter.map(|f| match f {
                SeriesFilter::Author(id) => library_types::SeriesFilter::Author(id.clone()),
                SeriesFilter::Collection(id) => library_types::SeriesFilter::Collection(id.clone()),
            });
            let found = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_series(s, link, n, size, filter.as_ref()).await
                })
                .await?;
            Ok(SeriesPage {
                rows: found.rows.into_iter().map(reference).collect(),
                has_more: found.has_more,
                total: found.total,
            })
        })
    }

    fn series_detail<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesRef> {
        Box::pin(async move {
            let found = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_series_detail(s, link, series).await
                })
                .await?;
            Ok(reference(found))
        })
    }

    fn series_metadata<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesMetadata> {
        Box::pin(async move {
            let d = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_series_metadata(s, link, series).await
                })
                .await?;
            Ok(SeriesMetadata {
                summary: d.summary,
                genres: d.genres,
                release_year: d.release_year,
                writers: d.writers,
                total_count: d.total_count,
            })
        })
    }

    fn search<'a>(&'a self, link: &'a str, query: &'a str) -> Call<'a, Vec<SeriesRef>> {
        Box::pin(async move {
            let found = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_search(s, link, query).await
                })
                .await?;
            Ok(found.into_iter().map(reference).collect())
        })
    }

    fn authors<'a>(&'a self, link: &'a str) -> Call<'a, Vec<Person>> {
        Box::pin(async move {
            let found = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_authors(s, link).await
                })
                .await?;
            Ok(found.into_iter().map(person).collect())
        })
    }

    fn people<'a>(&'a self, link: &'a str) -> Call<'a, Vec<PersonDetail>> {
        Box::pin(self.described(link))
    }

    fn portrait<'a>(&'a self, link: &'a str, person: &'a str) -> Call<'a, Cover> {
        Box::pin(self.pictured(link, person))
    }

    fn collections<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibraryCollection>> {
        Box::pin(async move {
            let found = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_collections(s, link).await
                })
                .await?;
            Ok(found
                .into_iter()
                .map(|c| LibraryCollection {
                    id: c.id,
                    title: c.title,
                    item_count: c.item_count,
                })
                .collect())
        })
    }

    fn cover<'a>(&'a self, link: &'a str, series: &'a str, book: Option<&'a str>) -> Call<'a, Cover> {
        Box::pin(async move {
            let found = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_cover(s, link, series, book).await
                })
                .await?;
            Ok(Cover {
                content_type: found.type_,
                bytes: found.bytes,
            })
        })
    }

    fn part<'a>(&'a self, link: &'a str, book: &'a str, span: Span) -> Call<'a, Part> {
        Box::pin(self.some_of(link, book, span))
    }

    fn content<'a>(
        &'a self,
        link: &'a str,
        book: &'a str,
        limit: u64,
        sink: &'a mut dyn ContentSink,
    ) -> Call<'a, ContentReceipt> {
        Box::pin(async move {
            let limit = i64::try_from(limit).unwrap_or(i64::MAX);
            let (sender, received) = mpsc::channel::<Vec<u8>>(1);
            let call = self.run(
                link,
                Permit::Content(book, limit.unsigned_abs()),
                Some(sender),
                async |s, p, link| p.call_content(s, link, book, limit).await,
            );
            let budget = if self.remote.is_some() {
                Duration::from_secs(180)
            } else {
                CALL_TIMEOUT
            };
            let (receipt, drained) = tokio::time::timeout(budget, async {
                tokio::try_join!(call, extras::drain(received, sink, limit.unsigned_abs()))
            })
            .await
            .map_err(|_| LibraryFailure::UNAVAILABLE)??;
            let r = receipt;
            if drained.bytes != r.bytes.unsigned_abs()
                || drained.sha256 != r.sha256
                || r.declared_bytes.is_some_and(|n| n != r.bytes)
            {
                return Err(LibraryFailure::INCOMPLETE);
            }
            Ok(ContentReceipt {
                bytes: u64::try_from(r.bytes).map_err(|_| LibraryFailure::CONTRACT)?,
                sha256: r.sha256,
                declared_bytes: r.declared_bytes,
            })
        })
    }

    fn write_progress<'a>(&'a self, key: &'a str, book: &'a str, pos: &'a ProgressLocator) -> Call<'a, ()> {
        Box::pin(async move {
            self.require(Capability::ProgressWrite)?;
            let locator = library_types::ProgressLocator {
                book: book.to_owned(),
                section: pos.section,
                anchor: pos.anchor.clone(),
                fraction: pos.fraction,
                locator: pos.locator.clone(),
                updated_at: pos.updated_at.clone(),
            };
            self.run(key, Permit::Modify, None, async |s, p, k| {
                p.call_write_progress(s, k, book, &locator).await
            })
            .await
        })
    }
    fn changes<'a>(&'a self, key: &'a str, since: Option<&'a str>) -> Call<'a, ChangePage> {
        Box::pin(async move {
            self.require(Capability::ChangeFeed)?;
            let page = self
                .run(key, Permit::Read, None, async |s, p, k| {
                    p.call_changes(s, k, since).await
                })
                .await?;
            Ok(extras::changes(page))
        })
    }
    fn reading_lists<'a>(&'a self, key: &'a str) -> Call<'a, Vec<ReadingList>> {
        Box::pin(async move {
            self.require(Capability::ReadingLists)?;
            let lists = self
                .run(key, Permit::Read, None, async |s, p, k| {
                    p.call_reading_lists(s, k).await
                })
                .await?;
            Ok(lists.into_iter().map(extras::list).collect())
        })
    }
    fn reading_list_items<'a>(&'a self, key: &'a str, id: &'a str) -> Call<'a, Vec<ReadingListItem>> {
        Box::pin(async move {
            self.require(Capability::ReadingLists)?;
            let items = self
                .run(key, Permit::Read, None, async |s, p, k| {
                    p.call_reading_list_items(s, k, id).await
                })
                .await?;
            Ok(items
                .into_iter()
                .map(|i| ReadingListItem {
                    id: i.id,
                    order: i.order,
                    series: i.series,
                    book: i.book,
                })
                .collect())
        })
    }
    fn create_reading_list<'a>(&'a self, key: &'a str, title: &'a str) -> Call<'a, ReadingList> {
        Box::pin(async move {
            self.require(Capability::ReadingLists)?;
            self.run(key, Permit::Modify, None, async |s, p, k| {
                p.call_create_reading_list(s, k, title).await
            })
            .await
            .map(extras::list)
        })
    }
    fn add_to_reading_list<'a>(
        &'a self,
        key: &'a str,
        id: &'a str,
        series: &'a str,
        book: Option<&'a str>,
    ) -> Call<'a, ()> {
        Box::pin(async move {
            self.require(Capability::ReadingLists)?;
            self.run(key, Permit::Modify, None, async |s, p, k| {
                p.call_add_to_reading_list(s, k, id, series, book).await
            })
            .await
        })
    }
    fn remove_from_reading_list<'a>(&'a self, key: &'a str, id: &'a str, item: &'a str) -> Call<'a, ()> {
        Box::pin(async move {
            self.require(Capability::ReadingLists)?;
            self.run(key, Permit::Modify, None, async |s, p, k| {
                p.call_remove_from_reading_list(s, k, id, item).await
            })
            .await
        })
    }
    fn progress<'a>(&'a self, link: &'a str, book: &'a str) -> Call<'a, Option<ProgressLocator>> {
        Box::pin(async move {
            let found = self
                .run(link, Permit::Read, None, async |s, p, link| {
                    p.call_progress(s, link, book).await
                })
                .await?;
            Ok(found.map(|l| ProgressLocator {
                book: l.book,
                section: l.section,
                anchor: l.anchor,
                updated_at: l.updated_at,
                fraction: l.fraction,
                locator: l.locator,
            }))
        })
    }
}
