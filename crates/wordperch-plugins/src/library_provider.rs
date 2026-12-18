//! A library provider written as a WebAssembly component (Kotlin `WasmLibraryProvider`): the test-only
//! `library-plugin` world (`plugins/wit/library-provider.wit`) behind [`LibraryProvider`], so the library contract kit
//! runs against a WebAssembly provider (#269). Nothing serves this world yet: the server opens no library from a plugin
//! until #209, and Rust's `Library` reaches Kavita directly.
//!
//! The component reaches only its [`Upstream`] (the world's one import); one that imports anything else is refused
//! when it is loaded. Calls take turns on one instance under the plugin host's limits: a deadline, fuel and 16 MiB of
//! memory. A call that traps or runs out of time drops the instance, and the next call starts a fresh one. Failures
//! are only the contract's codes and never carry the credential: a guest's own code passes through when it is one of
//! them, a trap is `upstream_contract`, and running out of time is `upstream_unavailable`.

use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::{Mutex, mpsc};
use wasmtime::component::{Component, HasSelf, Linker};
use wasmtime::{Engine, Store, StoreLimits, StoreLimitsBuilder, Trap, UpdateDeadline};
use wordperch_library_protocol::{
    AgeLimit, BookListing, BookRef, Call, Capability, CatalogPage, ContentReceipt, ContentSink, Cover,
    LibraryCollection, LibraryFailure, LibraryInstallation, LibraryProvider, LibrarySection, LinkedAccount,
    PageRequest, Person, ProgressLocator, SeriesFilter, SeriesListing, SeriesMetadata, SeriesPage, SeriesRef,
};

use self::world::LibraryPlugin;
use self::world::exports::wordperch::plugin::library_provider as wit;
use self::world::wordperch::plugin::{library_types, library_upstream};

mod world {
    wasmtime::component::bindgen!({
        world: "library-plugin",
        path: "../../plugins/wit",
        imports: { default: async | trappable },
        exports: { default: async },
    });
}

/// How long one call may take (Kotlin's `callTimeout`).
pub const CALL_TIMEOUT: Duration = Duration::from_secs(10);
/// A call's CPU cap, as the plugin host's.
const FUEL: u64 = 10_000_000_000;
/// The instance's memory: 256 pages of 64 KiB.
const MEMORY: usize = 16 * 1024 * 1024;
/// The most a `read` hands over at once.
const MOST_READ: u32 = 64 * 1024;
/// The only interfaces a library provider may import.
const IMPORTS: [&str; 2] = [
    "wordperch:plugin/library-upstream@2.0.0",
    "wordperch:plugin/library-types@2.0.0",
];

/// Why the library service gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// It can't be reached: the guest answers `upstream_unavailable`.
    Unavailable,
    /// It was asked something it doesn't answer: the guest answers `upstream_contract`.
    Contract,
}

/// The library service a WebAssembly provider asks (the world's `library-upstream`). The host answers its JSON
/// questions and opens a book file when a "file" answer names one; the guest then reads it by handle.
pub trait Upstream: Send + Sync {
    /// Answers `op` (account, installation, sections, series, collections, cover, file or position) about `input`.
    fn ask(&self, op: &str, input: &Value) -> Result<Value, Refused>;
    /// Opens `book`'s file for `account` (the account JSON the guest sent), when that account may read it.
    fn open(&self, account: &Value, book: &str) -> Option<Box<dyn Read + Send>>;
}

/// A component that isn't a library provider: it doesn't compile, or it imports beyond the world.
#[derive(Debug, thiserror::Error)]
#[error("not a library provider: {0}")]
pub struct Refusal(String);

/// What a call's store holds.
struct State {
    upstream: Arc<dyn Upstream>,
    files: HashMap<i32, Box<dyn Read + Send>>,
    sink: Option<mpsc::Sender<Vec<u8>>>,
    limits: StoreLimits,
    deadline: Instant,
}

struct Live {
    store: Store<State>,
    plugin: LibraryPlugin,
}

/// A WebAssembly library provider.
pub struct WasmLibraryProvider {
    engine: Engine,
    component: Component,
    linker: Linker<State>,
    upstream: Arc<dyn Upstream>,
    live: Mutex<Option<Live>>,
}

impl std::fmt::Debug for WasmLibraryProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WasmLibraryProvider").finish_non_exhaustive()
    }
}

impl WasmLibraryProvider {
    /// Loads the component in `bytes`, asking `upstream`.
    ///
    /// # Errors
    /// The bytes aren't a component, or it imports anything beyond `library-upstream` and its types.
    pub fn new(bytes: &[u8], upstream: Arc<dyn Upstream>) -> Result<Self, Refusal> {
        let engine = crate::engine::engine().map_err(|e| Refusal(e.to_string()))?;
        let component = crate::engine::compile(&engine, bytes).map_err(|e| Refusal(e.to_string()))?;
        let imports: Vec<String> = component
            .component_type()
            .imports(&engine)
            .map(|(name, _)| name.to_owned())
            .filter(|name| !IMPORTS.contains(&name.as_str()))
            .collect();
        if !imports.is_empty() {
            return Err(Refusal(format!("it imports {}", imports.join(", "))));
        }
        let mut linker = Linker::new(&engine);
        LibraryPlugin::add_to_linker::<_, HasSelf<_>>(&mut linker, |state| state)
            .map_err(|e| Refusal(e.to_string()))?;
        tick(&engine);
        Ok(Self {
            engine,
            component,
            linker,
            upstream,
            live: Mutex::new(None),
        })
    }

    async fn fresh(&self) -> Result<Live, LibraryFailure> {
        let state = State {
            upstream: self.upstream.clone(),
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
        let _ = store.set_fuel(FUEL);
        store.set_epoch_deadline(1);
        let plugin = LibraryPlugin::instantiate_async(&mut store, &self.component, &self.linker)
            .await
            .map_err(|error| failure(&error))?;
        Ok(Live { store, plugin })
    }

    /// Runs `call` on the instance, one call at a time, under the deadline and the fuel cap. `sink`, when given,
    /// receives what the guest hands to `library-upstream.sink`.
    async fn run<R>(
        &self,
        sink: Option<mpsc::Sender<Vec<u8>>>,
        call: impl AsyncFnOnce(&mut Store<State>, &wit::Guest) -> wasmtime::Result<Result<R, String>>,
    ) -> Result<R, LibraryFailure> {
        let outcome = tokio::time::timeout(CALL_TIMEOUT, async {
            let mut guard = self.live.lock().await;
            // Taken out while it runs: if the call fails or runs out of time, the instance goes with it.
            let mut live = match guard.take() {
                Some(live) => live,
                None => self.fresh().await?,
            };
            let state = live.store.data_mut();
            state.deadline = Instant::now() + CALL_TIMEOUT;
            state.sink = sink;
            state.files.clear();
            let _ = live.store.set_fuel(FUEL);
            live.store.set_epoch_deadline(1);
            let answer = call(&mut live.store, live.plugin.wordperch_plugin_library_provider()).await;
            let state = live.store.data_mut();
            state.sink = None;
            state.files.clear();
            let answer = answer.map_err(|error| failure(&error))?;
            *guard = Some(live);
            answer.map_err(|code| LibraryFailure::of(&code).unwrap_or(LibraryFailure::CONTRACT))
        });
        outcome.await.unwrap_or(Err(LibraryFailure::UNAVAILABLE))
    }
}

/// A trap's contract code: running out of time or fuel is `upstream_unavailable`, anything else `upstream_contract`.
fn failure(error: &wasmtime::Error) -> LibraryFailure {
    match error.downcast_ref::<Trap>() {
        Some(Trap::Interrupt | Trap::OutOfFuel) => LibraryFailure::UNAVAILABLE,
        _ => LibraryFailure::CONTRACT,
    }
}

/// Advances the engine's epoch every 10 ms for as long as the engine lives.
fn tick(engine: &Engine) {
    let weak = engine.weak();
    let _ = std::thread::Builder::new().name("library-epoch".into()).spawn(move || {
        while let Some(engine) = weak.upgrade() {
            engine.increment_epoch();
            drop(engine);
            std::thread::sleep(Duration::from_millis(10));
        }
    });
}

impl library_types::Host for State {}

#[allow(
    clippy::unused_async_trait_impl,
    reason = "the bindings make every import async; the stand-in service answers at once"
)]
impl library_upstream::Host for State {
    async fn upstream(&mut self, op: String, input: String) -> wasmtime::Result<Result<String, String>> {
        let Ok(input) = serde_json::from_str::<Value>(&input) else {
            return Ok(Err("contract".into()));
        };
        let mut answer = match self.upstream.ask(&op, &input) {
            Ok(answer) => answer,
            Err(Refused::Unavailable) => return Ok(Err("unavailable".into())),
            Err(Refused::Contract) => return Ok(Err("contract".into())),
        };
        if op == "file" && answer.is_object() {
            let book = input["book"].as_str().unwrap_or_default();
            match self.upstream.open(&input["account"], book) {
                Some(file) => {
                    let handle = i32::try_from(self.files.len()).unwrap_or(i32::MAX) + 1;
                    self.files.insert(handle, file);
                    answer["handle"] = handle.into();
                }
                None => answer = Value::Null,
            }
        }
        Ok(Ok(answer.to_string()))
    }

    async fn read(&mut self, handle: i32, max: u32) -> wasmtime::Result<Result<Vec<u8>, String>> {
        let Some(file) = self.files.get_mut(&handle) else {
            return Ok(Err("no such file".into()));
        };
        let mut bytes = vec![0; max.min(MOST_READ) as usize];
        Ok(match file.read(&mut bytes) {
            Ok(n) => {
                bytes.truncate(n);
                Ok(bytes)
            }
            Err(_) => Err("unavailable".into()),
        })
    }

    async fn sink(&mut self, bytes: Vec<u8>) -> wasmtime::Result<Result<(), String>> {
        let Some(sink) = &self.sink else {
            return Ok(Err("no sink".into()));
        };
        Ok(sink.send(bytes).await.map_err(|_| "the sink is closed".to_owned()))
    }
}

fn size(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

impl LibraryProvider for WasmLibraryProvider {
    fn kind(&self) -> &'static str {
        "wasm"
    }

    /// The world has no optional operations.
    fn capabilities(&self) -> &[Capability] {
        &[]
    }

    fn installation<'a>(&'a self, owner: &'a str) -> Call<'a, LibraryInstallation> {
        Box::pin(async move {
            let i = self.run(None, async |s, p| p.call_installation(s, owner).await).await?;
            Ok(LibraryInstallation {
                install_id: i.install_id,
                version: i.version,
                administrator: i.administrator,
            })
        })
    }

    fn account<'a>(&'a self, link: &'a str) -> Call<'a, LinkedAccount> {
        Box::pin(async move {
            let a = self.run(None, async |s, p| p.call_account(s, link).await).await?;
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
            let found = self.run(None, async |s, p| p.call_libraries(s, link).await).await?;
            Ok(found
                .into_iter()
                .map(|l| LibrarySection { id: l.id, name: l.name })
                .collect())
        })
    }

    fn catalog<'a>(&'a self, link: &'a str, page: PageRequest) -> Call<'a, CatalogPage> {
        Box::pin(async move {
            let (n, size) = (size(page.page), size(page.size));
            let found = self
                .run(None, async |s, p| p.call_catalog(s, link, n, size).await)
                .await?;
            Ok(CatalogPage {
                rows: found.rows.into_iter().map(listing).collect(),
                has_more: found.has_more,
            })
        })
    }

    fn books<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookListing>> {
        Box::pin(async move {
            let found = self.run(None, async |s, p| p.call_books(s, link, series).await).await?;
            Ok(found.into_iter().map(book).collect())
        })
    }

    fn reading_order<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookRef>> {
        Box::pin(async move {
            let found = self
                .run(None, async |s, p| p.call_reading_order(s, link, series).await)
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
            let (n, size) = (size(page.page), size(page.size));
            let filter = filter.map(|f| match f {
                SeriesFilter::Author(id) => library_types::SeriesFilter::Author(id.clone()),
                SeriesFilter::Collection(id) => library_types::SeriesFilter::Collection(id.clone()),
            });
            let found = self
                .run(None, async |s, p| {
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
                .run(None, async |s, p| p.call_series_detail(s, link, series).await)
                .await?;
            Ok(reference(found))
        })
    }

    fn series_metadata<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesMetadata> {
        Box::pin(async move {
            let d = self
                .run(None, async |s, p| p.call_series_metadata(s, link, series).await)
                .await?;
            Ok(SeriesMetadata {
                summary: d.summary,
                genres: d.genres,
                release_year: d.release_year,
                writers: d.writers,
                total_count: None,
            })
        })
    }

    fn search<'a>(&'a self, link: &'a str, query: &'a str) -> Call<'a, Vec<SeriesRef>> {
        Box::pin(async move {
            let found = self.run(None, async |s, p| p.call_search(s, link, query).await).await?;
            Ok(found.into_iter().map(reference).collect())
        })
    }

    fn authors<'a>(&'a self, link: &'a str) -> Call<'a, Vec<Person>> {
        Box::pin(async move {
            let found = self.run(None, async |s, p| p.call_authors(s, link).await).await?;
            Ok(found.into_iter().map(person).collect())
        })
    }

    fn collections<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibraryCollection>> {
        Box::pin(async move {
            let found = self.run(None, async |s, p| p.call_collections(s, link).await).await?;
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
                .run(None, async |s, p| p.call_cover(s, link, series, book).await)
                .await?;
            Ok(Cover {
                content_type: found.type_,
                bytes: found.bytes,
            })
        })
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
            let call = self.run(Some(sender), async |s, p| p.call_content(s, link, book, limit).await);
            // The guest's writes reach the caller's sink as it makes them; a sink that fails closes the channel, so
            // the guest's next write fails too.
            let drain = async {
                let mut received = received;
                while let Some(bytes) = received.recv().await {
                    sink.write(&bytes).await?;
                }
                Ok::<(), LibraryFailure>(())
            };
            let (receipt, drained) = tokio::join!(call, drain);
            drained.map_err(|_| LibraryFailure::UNAVAILABLE)?;
            let r = receipt?;
            Ok(ContentReceipt {
                bytes: u64::try_from(r.bytes).map_err(|_| LibraryFailure::CONTRACT)?,
                sha256: r.sha256,
                declared_bytes: r.declared_bytes,
            })
        })
    }

    fn progress<'a>(&'a self, link: &'a str, book: &'a str) -> Call<'a, Option<ProgressLocator>> {
        Box::pin(async move {
            let found = self
                .run(None, async |s, p| p.call_progress(s, link, book).await)
                .await?;
            Ok(found.map(|l| ProgressLocator {
                book: l.book,
                section: l.section,
                anchor: l.anchor,
                updated_at: l.updated_at,
                ..ProgressLocator::default()
            }))
        })
    }
}

fn reference(s: library_types::SeriesRef) -> SeriesRef {
    SeriesRef {
        id: s.id,
        section: s.section,
        name: s.name,
    }
}

fn person(p: library_types::Person) -> Person {
    Person { id: p.id, name: p.name }
}

fn listing(s: library_types::SeriesListing) -> SeriesListing {
    SeriesListing {
        id: s.id,
        section: s.section,
        name: s.name,
        sort_name: s.sort_name,
        created_at: s.created_at,
        revision: s.revision,
        word_count: s.word_count,
        pages: s.pages,
        pages_read: s.pages_read,
        last_read_at: s.last_read_at,
    }
}

fn book(b: library_types::BookListing) -> BookListing {
    BookListing {
        id: b.id,
        number: b.number,
        volume_name: b.volume_name,
        title: b.title,
        title_name: b.title_name,
        range: b.range,
        special: b.special,
        pages: b.pages,
        pages_read: b.pages_read,
        last_read_at: b.last_read_at,
        summary: b.summary,
        writers: b.writers.into_iter().map(person).collect(),
        genres: b.genres,
        age_rating: b.age_rating,
        release_date: b.release_date,
        language: b.language,
        isbn: b.isbn,
        word_count: b.word_count,
        formats: b.formats,
        created_at: b.created_at,
        tags: Vec::new(),
    }
}
