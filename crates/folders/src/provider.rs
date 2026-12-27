use crate::index;
use rusqlite::Connection;
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tokio::io::AsyncReadExt as _;
use wordperch_content::order::{by_number, natural_order};
use wordperch_core::java::instant;
use wordperch_folders_api::{Entry, Files, Job, NativeProvider, Shelved};
use wordperch_library_provider_api::{
    BookListing, BookRef, Call, Capability, CatalogPage, ContentReceipt, ContentSink, Cover, LibraryCollection,
    LibraryFailure as Failure, LibraryInstallation, LibraryProvider, LibrarySection, LinkedAccount, PageRequest,
    Person, ProgressLocator, SeriesFilter, SeriesListing, SeriesMetadata, SeriesPage, SeriesRef,
};
use wordperch_store::{Result, Sqlite, Store};

#[derive(Clone)]
pub struct Provider(Arc<Snapshot>);

impl std::fmt::Debug for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Provider")
            .field("series", &self.0.series.len())
            .finish_non_exhaustive()
    }
}
struct Snapshot {
    store: Arc<Store>,
    files: Files,
    principal: String,
    sections: Vec<LibrarySection>,
    series: BTreeMap<String, Group>,
    volumes: BTreeMap<String, String>,
}

struct Group {
    info: SeriesRef,
    books: Vec<Entry>,
    recorded: Vec<Shelved>,
}

pub(crate) fn stable(name: &str) -> String {
    wordperch_content::naming::person_id(name)
}

enum Held<'a> {
    Read(&'a Entry),
    Heard(&'a Shelved),
}

impl Held<'_> {
    fn place(&self) -> (Option<f64>, &str) {
        match self {
            Self::Read(book) => (book.metadata.number, &book.metadata.title),
            Self::Heard(book) => (book.listing.number, book.listing.title.as_deref().unwrap_or_default()),
        }
    }

    fn note(&self, hash: &mut Sha256) {
        match self {
            Self::Read(book) => {
                hash.update(book.id.as_bytes());
                hash.update(book.digest.as_bytes());
                hash.update(book.path.as_bytes());
                if let Ok(meta) = serde_json::to_vec(&book.metadata) {
                    hash.update(meta);
                }
            }
            Self::Heard(book) => {
                hash.update(book.listing.id.as_bytes());
                hash.update(book.revision.as_bytes());
            }
        }
    }

    fn listing(&self) -> BookListing {
        match self {
            Self::Read(book) => listing(book),
            Self::Heard(book) => book.listing.clone(),
        }
    }
}

fn listing(entry: &Entry) -> BookListing {
    let meta = &entry.metadata;
    let ext = entry
        .path
        .rsplit_once('.')
        .map_or("epub", |(_, ext)| ext)
        .to_ascii_lowercase();
    BookListing {
        id: entry.id.clone(),
        title: Some(meta.title.clone()),
        title_name: Some(meta.title.clone()),
        number: meta.number,
        volume_name: None,
        range: None,
        special: false,
        pages: 0,
        pages_read: 0,
        last_read_at: None,
        summary: meta.description.clone(),
        writers: meta
            .authors
            .iter()
            .map(|name| Person {
                id: stable(name),
                name: Some(name.clone()),
            })
            .collect(),
        genres: vec![],
        age_rating: 0,
        release_date: meta.date.clone(),
        language: meta.language.clone(),
        isbn: meta.isbn.clone(),
        word_count: i64::try_from(meta.words).unwrap_or(i64::MAX),
        formats: vec![format!(".{ext}")],
        created_at: Some(instant(entry.added_at)),
        tags: vec![],
    }
}

impl Group {
    fn summary(&self) -> SeriesListing {
        let mut hash = Sha256::new();
        for held in self.in_order() {
            held.note(&mut hash);
        }
        let name = match (self.books.as_slice(), self.recorded.as_slice()) {
            ([book], []) => Some(&book.metadata.title),
            ([], [book]) => book.listing.title.as_ref(),
            _ => None,
        };
        let name = name.unwrap_or(&self.info.name).clone();
        SeriesListing {
            id: self.info.id.clone(),
            section: self.info.section.clone(),
            name,
            sort_name: None,
            created_at: instant(self.added().min().unwrap_or_default()),
            revision: wordperch_content::blocks::hex(&hash.finalize()),
            word_count: self
                .books
                .iter()
                .map(|b| i64::try_from(b.metadata.words).unwrap_or_default())
                .sum(),
            pages: 0,
            pages_read: 0,
            last_read_at: None,
        }
    }

    fn new(section: &str, id: String, name: String) -> Self {
        Self {
            info: SeriesRef {
                id,
                section: section.to_owned(),
                name,
            },
            books: vec![],
            recorded: vec![],
        }
    }

    fn added(&self) -> impl Iterator<Item = i64> {
        let recorded = self.recorded.iter().map(|book| book.added_at);
        self.books.iter().map(|book| book.added_at).chain(recorded)
    }

    fn in_order(&self) -> Vec<Held<'_>> {
        let recorded = self.recorded.iter().map(Held::Heard);
        let mut held: Vec<Held<'_>> = self.books.iter().map(Held::Read).chain(recorded).collect();
        held.sort_by(|a, b| {
            let ((a, a_title), (b, b_title)) = (a.place(), b.place());
            by_number(a, b).then_with(|| natural_order(a_title, b_title))
        });
        held
    }

    fn listings(&self) -> Vec<BookListing> {
        self.in_order().iter().map(Held::listing).collect()
    }

    fn writers(&self) -> BTreeSet<String> {
        let recorded = self.recorded.iter().flat_map(|book| &book.listing.writers);
        self.books
            .iter()
            .flat_map(|book| book.metadata.authors.iter().cloned())
            .chain(recorded.filter_map(|person| person.name.clone()))
            .collect()
    }
}

impl NativeProvider<Sqlite> for Provider {
    #[inline]
    fn open(
        db: &Connection,
        store: Arc<Store>,
        files: Files,
        principal: &str,
        allowed: &[LibrarySection],
        recorded: Vec<Shelved>,
    ) -> Result<Self> {
        let (series, volumes) = grouped(db, allowed, recorded)?;
        Ok(Self(Arc::new(Snapshot {
            store,
            files,
            principal: principal.to_owned(),
            sections: allowed.to_vec(),
            series,
            volumes,
        })))
    }
    #[inline]
    fn listings(&self) -> Vec<SeriesListing> {
        self.0.series.values().map(Group::summary).collect()
    }
    #[inline]
    fn volumes(&self, series: &str) -> Vec<BookListing> {
        self.0
            .series
            .get(series)
            .into_iter()
            .flat_map(Group::listings)
            .collect()
    }
}

fn place(section: &str, series: Option<&str>, id: &str, title: &str) -> (String, String) {
    match series {
        Some(name) => (stable(&format!("{section}\0{name}")), name.to_owned()),
        None => (id.to_owned(), title.to_owned()),
    }
}

type Grouped = (BTreeMap<String, Group>, BTreeMap<String, String>);

fn grouped(db: &Connection, allowed: &[LibrarySection], recorded: Vec<Shelved>) -> Result<Grouped> {
    let mut series = BTreeMap::new();
    let mut volumes = BTreeMap::new();
    for section in allowed {
        for book in index::list(db, &section.id)? {
            let (id, name) = place(
                &section.id,
                book.metadata.series.as_deref(),
                &book.id,
                &book.metadata.title,
            );
            volumes.insert(book.id.clone(), id.clone());
            let group = series
                .entry(id.clone())
                .or_insert_with(|| Group::new(&section.id, id, name));
            group.books.push(book);
        }
    }
    for book in recorded {
        let title = book.listing.title.as_deref().unwrap_or_default();
        let (id, name) = place(&book.section, book.series.as_deref(), &book.listing.id, title);
        let group = series
            .entry(id.clone())
            .or_insert_with(|| Group::new(&book.section, id, name));
        group.recorded.push(book);
    }
    Ok((series, volumes))
}

fn page_rows<T>(mut rows: Vec<T>, page: PageRequest) -> (Vec<T>, bool) {
    let skip = usize::try_from(page.page.saturating_sub(1).saturating_mul(page.size)).unwrap_or(usize::MAX);
    let size = usize::try_from(page.size).unwrap_or_default();
    let more = rows.len() > skip.saturating_add(size);
    rows.truncate(skip.saturating_add(size));
    (rows.into_iter().skip(skip).collect(), more)
}

fn failure(e: &wordperch_store::Error) -> Failure {
    if let wordperch_store::Error::Failure(code) = e {
        Failure::of(code).unwrap_or(Failure::UNAVAILABLE)
    } else {
        Failure::UNAVAILABLE
    }
}

impl Provider {
    fn group(&self, id: &str) -> std::result::Result<&Group, Failure> {
        self.0.series.get(id).ok_or(Failure::NOT_FOUND)
    }

    async fn read<T: Send + 'static>(
        &self,
        book: &str,
        op: impl FnOnce(&Connection, Job<'_>, &str) -> Result<T> + Send + 'static,
    ) -> std::result::Result<T, Failure> {
        let group = self.group(self.0.volumes.get(book).ok_or(Failure::BOOK_NOT_FOUND)?)?;
        let connection = group.info.section.clone();
        let snap = Arc::clone(&self.0);
        let id = book.to_owned();
        tokio::task::spawn_blocking(move || snap.store.read(|db| op(db, snap.files.job(&connection), &id)))
            .await
            .map_err(|_| Failure::UNAVAILABLE)?
            .map_err(|e| failure(&e))
    }

    async fn stream(
        &self,
        book: &str,
        limit: u64,
        sink: &mut dyn ContentSink,
    ) -> std::result::Result<ContentReceipt, Failure> {
        let file = self
            .read(book, move |db, job, id| index::content(db, job, id, limit))
            .await?;
        let mut input = tokio::fs::File::from_std(file);
        let mut buffer = vec![0u8; 65536];
        let mut hash = Sha256::new();
        let mut bytes = 0u64;
        loop {
            let n = input.read(&mut buffer).await.map_err(|_| Failure::INCOMPLETE)?;
            if n == 0 {
                break;
            }
            let part = buffer.get(..n).ok_or(Failure::INCOMPLETE)?;
            sink.write(part).await?;
            hash.update(part);
            bytes = bytes.saturating_add(u64::try_from(n).map_err(|_| Failure::TOO_LARGE)?);
        }
        Ok(ContentReceipt {
            bytes,
            sha256: wordperch_content::blocks::hex(&hash.finalize()),
            declared_bytes: i64::try_from(bytes).ok(),
        })
    }
}

impl LibraryProvider for Provider {
    #[inline]
    fn kind(&self) -> &'static str {
        "folder"
    }
    #[inline]
    fn capabilities(&self) -> &[Capability] {
        &[]
    }
    #[inline]
    fn installation<'a>(&'a self, _: &'a str) -> Call<'a, LibraryInstallation> {
        Box::pin(async {
            Ok(LibraryInstallation {
                install_id: None,
                version: env!("CARGO_PKG_VERSION").into(),
                administrator: false,
            })
        })
    }
    #[inline]
    fn account<'a>(&'a self, _: &'a str) -> Call<'a, LinkedAccount> {
        Box::pin(async {
            Ok(LinkedAccount {
                id: self.0.principal.clone(),
                name: self.0.principal.clone(),
                created_at: instant(0),
                can_download: true,
                age_limit: None,
            })
        })
    }
    #[inline]
    fn libraries<'a>(&'a self, _: &'a str) -> Call<'a, Vec<LibrarySection>> {
        Box::pin(async { Ok(self.0.sections.clone()) })
    }
    #[inline]
    fn catalog<'a>(&'a self, _: &'a str, page: PageRequest) -> Call<'a, CatalogPage> {
        Box::pin(async move {
            let (rows, has_more) = page_rows(self.listings(), page);
            Ok(CatalogPage { rows, has_more })
        })
    }
    #[inline]
    fn books<'a>(&'a self, _: &'a str, series: &'a str) -> Call<'a, Vec<BookListing>> {
        Box::pin(async move {
            self.group(series)?;
            Ok(self.volumes(series))
        })
    }
    #[inline]
    fn reading_order<'a>(&'a self, _: &'a str, series: &'a str) -> Call<'a, Vec<BookRef>> {
        Box::pin(async move {
            let books = self.group(series)?.listings();
            Ok(books
                .into_iter()
                .map(|book| BookRef {
                    id: book.id,
                    title: book.title,
                })
                .collect())
        })
    }
    #[inline]
    fn series<'a>(&'a self, _: &'a str, page: PageRequest, filter: Option<&'a SeriesFilter>) -> Call<'a, SeriesPage> {
        Box::pin(async move {
            let mut all = self
                .0
                .series
                .values()
                .filter(|g| match filter {
                    None => true,
                    Some(SeriesFilter::Author(id)) => g.writers().iter().any(|w| stable(w) == *id),
                    Some(SeriesFilter::Collection(_)) => false,
                })
                .collect::<Vec<_>>();
            all.sort_by_key(|g| std::cmp::Reverse(g.added().max()));
            let total = i32::try_from(all.len()).ok();
            let (rows, has_more) = page_rows(all.into_iter().map(|g| g.info.clone()).collect(), page);
            Ok(SeriesPage { rows, has_more, total })
        })
    }
    #[inline]
    fn series_detail<'a>(&'a self, _: &'a str, series: &'a str) -> Call<'a, SeriesRef> {
        Box::pin(async move { Ok(self.group(series)?.info.clone()) })
    }
    #[inline]
    fn series_metadata<'a>(&'a self, _: &'a str, series: &'a str) -> Call<'a, SeriesMetadata> {
        Box::pin(async move {
            let g = self.group(series)?;
            Ok(SeriesMetadata {
                summary: None,
                genres: vec![],
                release_year: None,
                writers: g.writers().into_iter().collect(),
                total_count: i32::try_from(g.books.len() + g.recorded.len()).ok(),
            })
        })
    }
    #[inline]
    fn search<'a>(&'a self, _: &'a str, query: &'a str) -> Call<'a, Vec<SeriesRef>> {
        Box::pin(async move {
            let q = query.to_lowercase();
            Ok(self
                .0
                .series
                .values()
                .filter(|g| {
                    g.info.name.to_lowercase().contains(&q)
                        || g.in_order()
                            .iter()
                            .any(|held| held.place().1.to_lowercase().contains(&q))
                })
                .map(|g| g.info.clone())
                .collect())
        })
    }
    #[inline]
    fn authors<'a>(&'a self, _: &'a str) -> Call<'a, Vec<Person>> {
        Box::pin(async {
            Ok(self
                .0
                .series
                .values()
                .flat_map(Group::writers)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .map(|n| Person {
                    id: stable(&n),
                    name: Some(n),
                })
                .collect())
        })
    }
    #[inline]
    fn collections<'a>(&'a self, _: &'a str) -> Call<'a, Vec<LibraryCollection>> {
        Box::pin(async { Ok(vec![]) })
    }
    #[inline]
    fn cover<'a>(&'a self, _: &'a str, series: &'a str, book: Option<&'a str>) -> Call<'a, Cover> {
        Box::pin(async move {
            let group = self.group(series)?;
            let wanted = |entry: &Entry| book.is_none_or(|id| id == "0" || id == entry.id);
            let entry = group
                .in_order()
                .into_iter()
                .find_map(|held| match held {
                    Held::Read(entry) if wanted(entry) => Some(entry),
                    Held::Read(_) | Held::Heard(_) => None,
                })
                .ok_or(Failure::NOT_FOUND)?;
            let (bytes, content_type) = self.read(&entry.id, index::cover).await?.ok_or(Failure::NOT_FOUND)?;
            if bytes.len() > 2 * 1024 * 1024 {
                return Err(Failure::TOO_LARGE);
            }
            Ok(Cover { bytes, content_type })
        })
    }
    #[inline]
    fn content<'a>(
        &'a self,
        _: &'a str,
        book: &'a str,
        limit: u64,
        sink: &'a mut dyn ContentSink,
    ) -> Call<'a, ContentReceipt> {
        Box::pin(self.stream(book, limit, sink))
    }
    #[inline]
    fn reading_lists<'a>(&'a self, _: &'a str) -> Call<'a, Vec<wordperch_library_provider_api::ReadingList>> {
        Box::pin(async { Ok(vec![]) })
    }
    #[inline]
    fn progress<'a>(&'a self, _: &'a str, _: &'a str) -> Call<'a, Option<ProgressLocator>> {
        Box::pin(async { Ok(None) })
    }
}
