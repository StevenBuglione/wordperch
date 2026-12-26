mod pair;
pub use pair::Pair;
use std::path::Path;
use tokio::io::AsyncWriteExt as _;
use wordperch_library_provider_api::{LibraryFailure, LibraryProvider, PageRequest, SeriesFilter};

use wordperch_library_provider_api::{
    BookListing, ContentSink, LibraryCollection, LibrarySection, LinkedAccount, Part, Person, PersonDetail,
    ProgressLocator, SeriesMetadata, SeriesRef, Span,
};

use crate::browse::{Filter, SeriesPage};
use crate::catalog::{Page, ReadingList, ReadingListItem, Series};
use crate::cover::Cover;
use crate::download::Receipt;
use crate::setup::{Found, Installation};
use crate::{Account, Failure, Kavita, TrustError};

#[derive(Clone)]
pub enum LibraryClient<P> {
    Legacy(Kavita),
    Connected(P),
}
impl<P: LibraryProvider> std::fmt::Debug for LibraryClient<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Legacy(_) => "Kavita",
            Self::Connected(p) => p.kind(),
        })
    }
}
impl<P: LibraryProvider> From<P> for LibraryClient<P> {
    fn from(provider: P) -> Self {
        Self::Connected(provider)
    }
}

fn failed(error: LibraryFailure) -> Failure {
    Failure(error.reason())
}

fn known_cover(data: wordperch_library_provider_api::Cover) -> Result<Cover, Failure> {
    let content_type = wordperch_kavita_api::COVER_TYPES
        .into_iter()
        .find(|c| *c == data.content_type)
        .ok_or(Failure("upstream_contract"))?;
    if data.bytes.len() > wordperch_kavita_api::MAX_COVER {
        return Err(Failure("upstream_contract"));
    }
    Ok(Cover {
        content_type,
        bytes: data.bytes,
    })
}

impl<P: LibraryProvider + Clone + 'static> wordperch_kavita_api::client::Client for LibraryClient<P> {
    #[inline]
    fn new(base: &str, ca: Option<&Path>) -> Result<Self, TrustError> {
        Kavita::new(base, ca).map(Self::Legacy)
    }
    #[inline]
    async fn newest_series(
        &self,
        key: &str,
        page: u32,
        size: u32,
        filter: Option<Filter>,
    ) -> Result<SeriesPage, Failure> {
        match self {
            Self::Legacy(client) => {
                wordperch_kavita_api::client::Client::newest_series(client, key, page, size, filter).await
            }
            Self::Connected(p) => {
                let filter = filter.map(|f| match f {
                    Filter::Writer(id) => SeriesFilter::Author(id.to_string()),
                    Filter::Collection(id) => SeriesFilter::Collection(id.to_string()),
                });
                let data = p
                    .series(
                        key,
                        PageRequest::new(page, size).ok_or(Failure("upstream_contract"))?,
                        filter.as_ref(),
                    )
                    .await
                    .map_err(failed)?;
                Ok(SeriesPage {
                    rows: data.rows,
                    more: data.has_more,
                    total: data.total,
                })
            }
        }
    }
    #[inline]
    async fn writers(&self, key: &str) -> Result<Vec<Person>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::writers(client, key).await,
            Self::Connected(p) => p.authors(key).await.map_err(failed),
        }
    }
    #[inline]
    async fn people(&self, key: &str) -> Result<Vec<PersonDetail>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::people(client, key).await,
            Self::Connected(p) => p.people(key).await.map_err(failed),
        }
    }
    #[inline]
    async fn portrait(&self, key: &str, person: &str) -> Result<Cover, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::portrait(client, key, person).await,
            Self::Connected(p) => known_cover(p.portrait(key, person).await.map_err(failed)?),
        }
    }
    #[inline]
    async fn collections(&self, key: &str) -> Result<Vec<LibraryCollection>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::collections(client, key).await,
            Self::Connected(p) => p.collections(key).await.map_err(failed),
        }
    }
    #[inline]
    async fn search(&self, key: &str, query: &str) -> Result<Vec<SeriesRef>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::search(client, key, query).await,
            Self::Connected(p) => p.search(key, query).await.map_err(failed),
        }
    }
    #[inline]
    async fn metadata(&self, key: &str, series: &str) -> Result<SeriesMetadata, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::metadata(client, key, series).await,
            Self::Connected(p) => p.series_metadata(key, series).await.map_err(failed),
        }
    }
    #[inline]
    async fn progress(&self, key: &str, book: &str) -> Result<Option<ProgressLocator>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::progress(client, key, book).await,
            Self::Connected(p) => p.progress(key, book).await.map_err(failed),
        }
    }
    #[inline]
    async fn linked(&self, key: &str) -> Result<LinkedAccount, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::linked(client, key).await,
            Self::Connected(p) => p.account(key).await.map_err(failed),
        }
    }
    #[inline]
    async fn libraries(&self, key: &str) -> Result<Vec<LibrarySection>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::libraries(client, key).await,
            Self::Connected(p) => p.libraries(key).await.map_err(failed),
        }
    }
    #[inline]
    async fn catalog_page(&self, key: &str, page: u32, size: u32) -> Result<Page, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::catalog_page(client, key, page, size).await,
            Self::Connected(p) => {
                let data = p
                    .catalog(key, PageRequest::new(page, size).ok_or(Failure("upstream_contract"))?)
                    .await
                    .map_err(failed)?;
                Ok(Page {
                    rows: data.rows,
                    more: data.has_more,
                })
            }
        }
    }
    #[inline]
    async fn reading_lists(&self, key: &str) -> Result<Vec<ReadingList>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::reading_lists(client, key).await,
            Self::Connected(p)
                if p.capabilities()
                    .contains(&wordperch_library_provider_api::Capability::ReadingLists) =>
            {
                p.reading_lists(key)
                    .await
                    .map_err(failed)?
                    .into_iter()
                    .map(convert_list)
                    .collect()
            }
            Self::Connected(_) => Ok(Vec::new()),
        }
    }
    #[inline]
    async fn reading_list_items(&self, key: &str, list: &str) -> Result<Vec<ReadingListItem>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::reading_list_items(client, key, list).await,
            Self::Connected(p) => p
                .reading_list_items(key, list)
                .await
                .map_err(failed)?
                .iter()
                .map(convert_item)
                .collect(),
        }
    }
    #[inline]
    async fn create_reading_list(&self, key: &str, title: &str) -> Result<ReadingList, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::create_reading_list(client, key, title).await,
            Self::Connected(p) => convert_list(p.create_reading_list(key, title).await.map_err(failed)?),
        }
    }
    #[inline]
    async fn add_to_reading_list(
        &self,
        key: &str,
        list: &str,
        series: &str,
        chapter: Option<&str>,
    ) -> Result<(), Failure> {
        match self {
            Self::Legacy(client) => {
                wordperch_kavita_api::client::Client::add_to_reading_list(client, key, list, series, chapter).await
            }
            Self::Connected(p) => p.add_to_reading_list(key, list, series, chapter).await.map_err(failed),
        }
    }
    #[inline]
    async fn remove_from_reading_list(&self, key: &str, list: &str, item: &str) -> Result<(), Failure> {
        match self {
            Self::Legacy(client) => {
                wordperch_kavita_api::client::Client::remove_from_reading_list(client, key, list, item).await
            }
            Self::Connected(p) => p.remove_from_reading_list(key, list, item).await.map_err(failed),
        }
    }
    #[inline]
    async fn books(&self, key: &str, series: &str) -> Result<Vec<BookListing>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::books(client, key, series).await,
            Self::Connected(p) => p.books(key, series).await.map_err(failed),
        }
    }
    #[inline]
    async fn reading_order(&self, key: &str, series: &str) -> Result<Vec<String>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::reading_order(client, key, series).await,
            Self::Connected(p) => Ok(p
                .reading_order(key, series)
                .await
                .map_err(failed)?
                .into_iter()
                .map(|b| b.id)
                .collect()),
        }
    }
    #[inline]
    async fn files(&self, key: &str, series: &str) -> Result<Vec<(String, Option<String>)>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::files(client, key, series).await,
            Self::Connected(p) => Ok(p
                .reading_order(key, series)
                .await
                .map_err(failed)?
                .into_iter()
                .map(|b| (b.id, b.title))
                .collect()),
        }
    }
    #[inline]
    async fn series(&self, key: &str, series: &str) -> Result<Series, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::series(client, key, series).await,
            Self::Connected(p) => {
                let row = p.series_detail(key, series).await.map_err(failed)?;
                Ok(Series {
                    id: row.id,
                    library_id: row.section,
                    name: row.name,
                })
            }
        }
    }
    #[inline]
    async fn reader_progress(
        &self,
        key: &str,
        chapter: &str,
    ) -> Option<wordperch_core::reading::kavita::ProgressLocator> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::reader_progress(client, key, chapter).await,
            Self::Connected(p) => p.progress(key, chapter).await.ok().flatten().map(|value| {
                wordperch_core::reading::kavita::ProgressLocator {
                    section: value.section,
                    anchor: value.anchor,
                    updated_at: value.updated_at,
                }
            }),
        }
    }
    #[inline]
    async fn cover(&self, key: &str, series: &str, chapter: Option<&str>) -> Result<Cover, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::cover(client, key, series, chapter).await,
            Self::Connected(p) => known_cover(p.cover(key, series, chapter).await.map_err(failed)?),
        }
    }
    #[inline]
    async fn download(&self, key: &str, chapter: &str, path: &Path, limit: u64) -> Result<Receipt, Failure> {
        match self {
            Self::Legacy(client) => {
                wordperch_kavita_api::client::Client::download(client, key, chapter, path, limit).await
            }
            Self::Connected(_) => {
                let file = tokio::fs::File::create(path)
                    .await
                    .map_err(|_| Failure("upstream_unavailable"))?;
                let mut sink = crate::download::FileSink(file);
                let receipt = self.stream(key, chapter, limit, &mut sink).await?;
                sink.0.flush().await.map_err(|_| Failure("upstream_unavailable"))?;
                Ok(receipt)
            }
        }
    }
    #[inline]
    async fn stream(
        &self,
        key: &str,
        chapter: &str,
        limit: u64,
        sink: &mut dyn ContentSink,
    ) -> Result<Receipt, Failure> {
        match self {
            Self::Legacy(client) => {
                wordperch_kavita_api::client::Client::stream(client, key, chapter, limit, sink).await
            }
            Self::Connected(p) => {
                let data = p.content(key, chapter, limit, sink).await.map_err(failed)?;
                Ok(Receipt {
                    bytes: data.bytes,
                    sha256: data.sha256,
                    declared_bytes: data.declared_bytes,
                })
            }
        }
    }
    #[inline]
    async fn part(&self, key: &str, chapter: &str, span: Span) -> Result<Part, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::part(client, key, chapter, span).await,
            Self::Connected(p) => p.part(key, chapter, span).await.map_err(failed),
        }
    }
    #[inline]
    async fn account(&self, key: &str) -> Result<Account, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::account(client, key).await,
            Self::Connected(p) => {
                let row = p.account(key).await.map_err(failed)?;
                Ok(Account {
                    id: row.id,
                    name: row.name,
                    created: row.created_at,
                })
            }
        }
    }
    #[inline]
    async fn login(&self, username: &str, password: &str) -> Result<String, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::login(client, username, password).await,
            Self::Connected(p) => p.exchange(username, password).await.map_err(failed),
        }
    }
    #[inline]
    async fn installation(&self, key: &str) -> Result<Installation, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::installation(client, key).await,
            Self::Connected(p) => {
                let data = p.installation(key).await.map_err(failed)?;
                Ok(Installation {
                    install_id: data.install_id,
                    version: data.version,
                    administrator: data.administrator,
                })
            }
        }
    }
    #[inline]
    async fn library_names(&self, key: &str) -> Result<Vec<String>, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::library_names(client, key).await,
            Self::Connected(p) => Ok(p
                .libraries(key)
                .await
                .map_err(failed)?
                .into_iter()
                .map(|s| s.name)
                .collect()),
        }
    }
    #[inline]
    async fn found(&self, key: &str) -> Result<Found, Failure> {
        match self {
            Self::Legacy(client) => wordperch_kavita_api::client::Client::found(client, key).await,
            Self::Connected(_) => Err(failed(LibraryFailure::UNSUPPORTED)),
        }
    }
}

fn number(value: &str) -> Result<i32, Failure> {
    value.parse().map_err(|_| failed(LibraryFailure::CONTRACT))
}
fn convert_list(row: wordperch_library_provider_api::ReadingList) -> Result<ReadingList, Failure> {
    Ok(ReadingList {
        id: number(&row.id)?,
        title: row.title,
        item_count: row.item_count,
        promoted: row.promoted,
        owner_user_name: row.owner,
    })
}
fn convert_item(row: &wordperch_library_provider_api::ReadingListItem) -> Result<ReadingListItem, Failure> {
    Ok(ReadingListItem {
        id: number(&row.id)?,
        order: row.order,
        chapter_id: number(&row.book)?,
        series_id: number(&row.series)?,
    })
}
