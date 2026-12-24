use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard, PoisonError};

use sha2::{Digest, Sha256};
use wordperch_library_provider_api::{
    AgeLimit, BookListing, BookRef, Call, Capability, CatalogChange, CatalogPage, ChangePage, ContentReceipt,
    ContentSink, Cover, LibraryCollection, LibraryFailure, LibraryInstallation, LibraryProvider, LibrarySection,
    LinkedAccount, PageRequest, Person, PersonDetail, ProgressLocator, ReadingList, ReadingListItem, SeriesFilter,
    SeriesListing, SeriesMetadata, SeriesPage, SeriesRef,
};

use super::data::{self, Account, ContractIds, Series};

pub const ALL: [Capability; 4] = [
    Capability::PasswordExchange,
    Capability::ProgressWrite,
    Capability::ChangeFeed,
    Capability::ReadingLists,
];

#[derive(Debug)]
struct State {
    lists: BTreeMap<i32, data::ReadingList>,
    positions: HashMap<(i32, i32), ProgressLocator>,
    next: i32,
}

#[derive(Debug)]
pub struct InMemoryLibraryProvider {
    capabilities: Vec<Capability>,
    ids: ContractIds,
    state: Mutex<State>,
}

type Result<T> = std::result::Result<T, LibraryFailure>;

fn ready<'a, T: Send + 'a>(value: Result<T>) -> Call<'a, T> {
    Box::pin(async move { value })
}

impl InMemoryLibraryProvider {
    #[must_use]
    pub fn new(capabilities: &[Capability], ids: ContractIds) -> Self {
        let positions = data::PROGRESS
            .iter()
            .map(|p| {
                let at = ProgressLocator {
                    book: ids.of(p.book),
                    section: Some(p.section),
                    anchor: p.anchor.map(str::to_owned),
                    updated_at: Some(p.updated.to_owned()),
                    ..ProgressLocator::default()
                };
                ((p.account, p.book), at)
            })
            .collect();
        Self {
            capabilities: capabilities.to_vec(),
            ids,
            state: Mutex::new(State {
                lists: data::reading_lists().into_iter().map(|l| (l.id, l)).collect(),
                positions,
                next: 1000,
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn need(&self, capability: Capability) -> Result<()> {
        if self.capabilities.contains(&capability) {
            Ok(())
        } else {
            Err(LibraryFailure::UNSUPPORTED)
        }
    }

    fn series_of(&self, link: &str, id: &str) -> Result<Series> {
        data::visible(&who(link)?)
            .into_iter()
            .find(|s| self.ids.of(s.id) == id)
            .ok_or(LibraryFailure::NOT_FOUND)
    }

    fn visible_book(&self, account: &Account, book: &str) -> Result<(Series, data::Book)> {
        self.ids
            .parse(book)
            .and_then(data::book_of)
            .filter(|(s, _)| data::visible(account).iter().any(|v| v.id == s.id))
            .ok_or(LibraryFailure::NOT_FOUND)
    }

    fn own_list(&self, link: &str, id: &str) -> Result<data::ReadingList> {
        self.need(Capability::ReadingLists)?;
        let account = who(link)?;
        let id = self.ids.parse(id).unwrap_or(-1);
        self.state()
            .lists
            .get(&id)
            .filter(|l| l.owner == account.id)
            .cloned()
            .ok_or(LibraryFailure::NOT_FOUND)
    }

    fn read(&self, account: &Account, book: i32) -> i32 {
        i32::from(self.state().positions.contains_key(&(account.id, book)))
    }

    fn listing(&self, account: &Account, s: &Series) -> SeriesListing {
        SeriesListing {
            id: self.ids.of(s.id),
            section: self.ids.of(s.section),
            name: s.name.into(),
            sort_name: Some(s.name.into()),
            created_at: s.created.into(),
            revision: s.revision.into(),
            word_count: s.books.iter().map(|b| b.words).sum(),
            pages: s.books.iter().map(|b| b.pages).sum(),
            pages_read: s.books.iter().map(|b| self.read(account, b.id)).sum(),
            last_read_at: None,
        }
    }

    fn reference(&self, s: &Series) -> SeriesRef {
        SeriesRef {
            id: self.ids.of(s.id),
            section: self.ids.of(s.section),
            name: s.name.into(),
        }
    }

    fn list(&self, l: &data::ReadingList) -> ReadingList {
        ReadingList {
            id: self.ids.of(l.id),
            title: l.title.clone(),
            item_count: i32::try_from(l.items.len()).unwrap_or(i32::MAX),
            promoted: false,
            owner: data::ACCOUNTS
                .iter()
                .find(|a| a.id == l.owner)
                .map(|a| a.name.to_owned()),
        }
    }

    fn item_id(&self, list: i32, book: i32) -> String {
        format!("{}:{}", self.ids.of(list), self.ids.of(book))
    }

    fn book_listing(&self, account: &Account, s: &Series, b: &data::Book) -> BookListing {
        BookListing {
            id: self.ids.of(b.id),
            number: b.number,
            volume_name: None,
            title: Some(b.title.into()),
            title_name: Some(b.title.into()),
            range: None,
            special: false,
            pages: b.pages,
            pages_read: self.read(account, b.id),
            last_read_at: None,
            summary: Some(s.summary.into()),
            writers: vec![Person {
                id: self.ids.of(s.author.id),
                name: Some(s.author.name.into()),
            }],
            genres: s.genres.iter().map(|g| (*g).to_owned()).collect(),
            age_rating: s.age_rating,
            release_date: Some(b.released.into()),
            language: Some("en".into()),
            isbn: b.isbn.clone(),
            word_count: b.words,
            formats: vec![".epub".into()],
            created_at: Some(s.created.into()),
            tags: Vec::new(),
        }
    }

    fn series_page(&self, link: &str, page: PageRequest, filter: Option<&SeriesFilter>) -> Result<SeriesPage> {
        let mut all = data::visible(&who(link)?);
        all.sort_by(|a, b| b.created.cmp(a.created));
        all.retain(|s| match filter {
            None => true,
            Some(SeriesFilter::Author(person)) => self.ids.of(s.author.id) == *person,
            Some(SeriesFilter::Collection(wanted)) => data::COLLECTIONS
                .iter()
                .any(|c| self.ids.of(c.id) == *wanted && c.series.contains(&s.id)),
        });
        let (rows, more) = slice(&all, page);
        Ok(SeriesPage {
            rows: rows.iter().map(|s| self.reference(s)).collect(),
            has_more: more,
            total: i32::try_from(all.len()).ok(),
        })
    }

    fn content_now(&self, link: &str, book: &str, limit: u64) -> Result<data::Book> {
        let account = who(link)?;
        let (_, b) = self
            .visible_book(&account, book)
            .map_err(|_| LibraryFailure::BOOK_NOT_FOUND)?;
        if !account.can_download {
            return Err(LibraryFailure::DOWNLOAD_DENIED);
        }
        if u64::try_from(b.content.len()).unwrap_or(u64::MAX) > limit {
            return Err(LibraryFailure::TOO_LARGE);
        }
        Ok(b)
    }

    fn add(&self, link: &str, list: &str, series: &str, book: Option<&str>) -> Result<()> {
        let mut l = self.own_list(link, list)?;
        let s = self.series_of(link, series)?;
        let added: Vec<(i32, i32)> = match book {
            None => s.books.iter().map(|b| (s.id, b.id)).collect(),
            Some(book) => vec![(s.id, self.visible_book(&who(link)?, book)?.1.id)],
        };
        for item in added {
            if !l.items.contains(&item) {
                l.items.push(item);
            }
        }
        self.state().lists.insert(l.id, l);
        Ok(())
    }

    fn remove(&self, link: &str, list: &str, item: &str) -> Result<()> {
        let mut l = self.own_list(link, list)?;
        let before = l.items.len();
        let id = l.id;
        l.items.retain(|(_, b)| self.item_id(id, *b) != item);
        if l.items.len() == before {
            return Err(LibraryFailure::NOT_FOUND);
        }
        self.state().lists.insert(l.id, l);
        Ok(())
    }
}

fn authors_of(account: &Account) -> Vec<data::Person> {
    let mut people: Vec<data::Person> = Vec::new();
    for s in data::visible(account) {
        if !people.contains(&s.author) {
            people.push(s.author);
        }
    }
    people
}

fn who(link: &str) -> Result<Account> {
    data::account(link).ok_or(LibraryFailure::KEY_REJECTED)
}

fn slice<T: Clone>(all: &[T], page: PageRequest) -> (Vec<T>, bool) {
    let size = usize::try_from(page.size).unwrap_or(usize::MAX);
    let from = usize::try_from(page.page - 1)
        .unwrap_or(usize::MAX)
        .saturating_mul(size);
    let rows = all.iter().skip(from).take(size).cloned().collect();
    (rows, from.saturating_add(size) < all.len())
}

impl LibraryProvider for InMemoryLibraryProvider {
    fn kind(&self) -> &'static str {
        "memory"
    }

    fn capabilities(&self) -> &[Capability] {
        &self.capabilities
    }

    fn installation<'a>(&'a self, owner: &'a str) -> Call<'a, LibraryInstallation> {
        ready(who(owner).map(|a| LibraryInstallation {
            install_id: a.administrator.then(|| data::INSTALL_ID.to_owned()),
            version: data::VERSION.into(),
            administrator: a.administrator,
        }))
    }

    fn exchange<'a>(&'a self, username: &'a str, password: &'a str) -> Call<'a, String> {
        ready(self.need(Capability::PasswordExchange).and_then(|()| {
            data::ACCOUNTS
                .into_iter()
                .find(|a| a.password == Some((username, password)))
                .map(|a| a.secret.to_owned())
                .ok_or(LibraryFailure::CREDENTIALS_REJECTED)
        }))
    }

    fn account<'a>(&'a self, link: &'a str) -> Call<'a, LinkedAccount> {
        ready(who(link).map(|a| LinkedAccount {
            id: self.ids.of(a.id),
            name: a.name.into(),
            created_at: a.created.into(),
            can_download: a.can_download,
            age_limit: a.age_limit.map(|rating| AgeLimit {
                rating,
                include_unrated: true,
            }),
        }))
    }

    fn libraries<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibrarySection>> {
        ready(who(link).map(|a| {
            data::SECTIONS
                .iter()
                .filter(|s| a.sections.contains(&s.id))
                .map(|s| LibrarySection {
                    id: self.ids.of(s.id),
                    name: s.name.into(),
                })
                .collect()
        }))
    }

    fn catalog<'a>(&'a self, link: &'a str, page: PageRequest) -> Call<'a, CatalogPage> {
        ready(who(link).map(|a| {
            let mut all = data::visible(&a);
            all.sort_by_key(|s| s.id);
            let (rows, more) = slice(&all, page);
            CatalogPage {
                rows: rows.iter().map(|s| self.listing(&a, s)).collect(),
                has_more: more,
            }
        }))
    }

    fn books<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookListing>> {
        ready(self.series_of(link, series).and_then(|s| {
            let a = who(link)?;
            Ok(s.books.iter().map(|b| self.book_listing(&a, &s, b)).collect())
        }))
    }

    fn reading_order<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, Vec<BookRef>> {
        ready(self.series_of(link, series).map(|s| {
            s.books
                .iter()
                .map(|b| BookRef {
                    id: self.ids.of(b.id),
                    title: Some(b.title.into()),
                })
                .collect()
        }))
    }

    fn series<'a>(
        &'a self,
        link: &'a str,
        page: PageRequest,
        filter: Option<&'a SeriesFilter>,
    ) -> Call<'a, SeriesPage> {
        ready(self.series_page(link, page, filter))
    }

    fn series_detail<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesRef> {
        ready(self.series_of(link, series).map(|s| self.reference(&s)))
    }

    fn series_metadata<'a>(&'a self, link: &'a str, series: &'a str) -> Call<'a, SeriesMetadata> {
        ready(self.series_of(link, series).map(|s| {
            SeriesMetadata {
                summary: Some(s.summary.into()),
                genres: s.genres.iter().map(|g| (*g).to_owned()).collect(),
                release_year: s
                    .books
                    .first()
                    .and_then(|b| b.released.get(..4))
                    .and_then(|year| year.parse().ok()),
                writers: vec![s.author.name.into()],
                total_count: None,
            }
        }))
    }

    fn search<'a>(&'a self, link: &'a str, query: &'a str) -> Call<'a, Vec<SeriesRef>> {
        let words = query.trim().to_lowercase();
        ready(who(link).map(|a| {
            data::visible(&a)
                .iter()
                .filter(|s| {
                    !words.is_empty()
                        && (s.name.to_lowercase().contains(&words) || s.author.name.to_lowercase().contains(&words))
                })
                .map(|s| self.reference(s))
                .collect()
        }))
    }

    fn authors<'a>(&'a self, link: &'a str) -> Call<'a, Vec<Person>> {
        ready(who(link).map(|a| {
            authors_of(&a)
                .iter()
                .map(|p| Person {
                    id: self.ids.of(p.id),
                    name: Some(p.name.into()),
                })
                .collect()
        }))
    }

    fn people<'a>(&'a self, link: &'a str) -> Call<'a, Vec<PersonDetail>> {
        ready(who(link).map(|a| {
            authors_of(&a)
                .iter()
                .map(|p| PersonDetail {
                    id: self.ids.of(p.id),
                    biography: p.biography.map(Into::into),
                    has_portrait: p.portrait,
                })
                .collect()
        }))
    }

    fn portrait<'a>(&'a self, link: &'a str, person: &'a str) -> Call<'a, Cover> {
        ready(who(link).and_then(|a| {
            authors_of(&a)
                .iter()
                .find(|p| self.ids.of(p.id) == person)
                .and_then(data::Person::picture)
                .map(|bytes| Cover {
                    content_type: "image/png".into(),
                    bytes,
                })
                .ok_or(LibraryFailure::NOT_FOUND)
        }))
    }

    fn collections<'a>(&'a self, link: &'a str) -> Call<'a, Vec<LibraryCollection>> {
        ready(who(link).map(|a| {
            let visible: Vec<i32> = data::visible(&a).iter().map(|s| s.id).collect();
            data::COLLECTIONS
                .iter()
                .map(|c| LibraryCollection {
                    id: self.ids.of(c.id),
                    title: Some(c.title.into()),
                    item_count: i32::try_from(c.series.iter().filter(|s| visible.contains(s)).count()).ok(),
                })
                .collect()
        }))
    }

    fn cover<'a>(&'a self, link: &'a str, series: &'a str, book: Option<&'a str>) -> Call<'a, Cover> {
        ready(self.series_of(link, series).and_then(|s| {
            if book.is_some_and(|book| s.books.iter().all(|b| self.ids.of(b.id) != book)) {
                return Err(LibraryFailure::NOT_FOUND);
            }
            Ok(Cover {
                content_type: "image/png".into(),
                bytes: s.cover,
            })
        }))
    }

    fn content<'a>(
        &'a self,
        link: &'a str,
        book: &'a str,
        limit: u64,
        sink: &'a mut dyn ContentSink,
    ) -> Call<'a, ContentReceipt> {
        Box::pin(async move {
            let b = self.content_now(link, book, limit)?;
            let mut digest = Sha256::new();
            for part in b.content.chunks(32 * 1024) {
                digest.update(part);
                sink.write(part).await?;
            }
            let length = u64::try_from(b.content.len()).map_err(|_| LibraryFailure::TOO_LARGE)?;
            Ok(ContentReceipt {
                bytes: length,
                sha256: data::hex(&digest.finalize()),
                declared_bytes: i64::try_from(length).ok(),
            })
        })
    }

    fn progress<'a>(&'a self, link: &'a str, book: &'a str) -> Call<'a, Option<ProgressLocator>> {
        ready(who(link).and_then(|a| {
            self.visible_book(&a, book)?;
            let key = (a.id, self.ids.parse(book).unwrap_or(-1));
            Ok(self.state().positions.get(&key).cloned())
        }))
    }

    fn write_progress<'a>(&'a self, link: &'a str, book: &'a str, position: &'a ProgressLocator) -> Call<'a, ()> {
        ready(self.need(Capability::ProgressWrite).and_then(|()| {
            let a = who(link)?;
            self.visible_book(&a, book)?;
            let key = (a.id, self.ids.parse(book).unwrap_or(-1));
            let saved = ProgressLocator {
                book: book.to_owned(),
                ..position.clone()
            };
            self.state().positions.insert(key, saved);
            Ok(())
        }))
    }

    fn changes<'a>(&'a self, link: &'a str, since: Option<&'a str>) -> Call<'a, ChangePage> {
        ready(self.need(Capability::ChangeFeed).and_then(|()| {
            let a = who(link)?;
            let changes = match since {
                None => data::visible(&a)
                    .iter()
                    .map(|s| CatalogChange::Changed(self.listing(&a, s)))
                    .collect(),
                Some(_) => Vec::new(),
            };
            Ok(ChangePage {
                changes,
                cursor: "c1".into(),
                has_more: false,
            })
        }))
    }

    fn reading_lists<'a>(&'a self, link: &'a str) -> Call<'a, Vec<ReadingList>> {
        ready(self.need(Capability::ReadingLists).and_then(|()| {
            let a = who(link)?;
            Ok(self
                .state()
                .lists
                .values()
                .filter(|l| l.owner == a.id)
                .map(|l| self.list(l))
                .collect())
        }))
    }

    fn reading_list_items<'a>(&'a self, link: &'a str, list: &'a str) -> Call<'a, Vec<ReadingListItem>> {
        ready(self.own_list(link, list).map(|l| {
            l.items
                .iter()
                .enumerate()
                .map(|(order, (series, book))| ReadingListItem {
                    id: self.item_id(l.id, *book),
                    order: i32::try_from(order).unwrap_or(i32::MAX),
                    series: self.ids.of(*series),
                    book: self.ids.of(*book),
                })
                .collect()
        }))
    }

    fn create_reading_list<'a>(&'a self, link: &'a str, title: &'a str) -> Call<'a, ReadingList> {
        ready(self.need(Capability::ReadingLists).and_then(|()| {
            let owner = who(link)?.id;
            let mut state = self.state();
            state.next += 1;
            let created = data::ReadingList {
                id: state.next,
                owner,
                title: title.into(),
                items: Vec::new(),
            };
            state.lists.insert(created.id, created.clone());
            drop(state);
            Ok(self.list(&created))
        }))
    }

    fn add_to_reading_list<'a>(
        &'a self,
        link: &'a str,
        list: &'a str,
        series: &'a str,
        book: Option<&'a str>,
    ) -> Call<'a, ()> {
        ready(self.add(link, list, series, book))
    }

    fn remove_from_reading_list<'a>(&'a self, link: &'a str, list: &'a str, item: &'a str) -> Call<'a, ()> {
        ready(self.remove(link, list, item))
    }
}
