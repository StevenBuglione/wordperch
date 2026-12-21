use serde::Deserialize;
use wordperch_plugin_library::{
    AgeLimit, BookListing, BookRef, CatalogPage, LibraryCollection, LibraryInstallation, LibrarySection, LinkedAccount,
    Person, ProgressLocator, SeriesDescription, SeriesListing, SeriesPage, SeriesRef,
};

macro_rules! wire {
    ($name:ident => $theirs:ident { $($field:ident: $kind:ty,)* }) => {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub(crate) struct $name {
            $($field: $kind,)*
        }

        impl From<$name> for $theirs {
            fn from(sent: $name) -> Self {
                Self {
                    $($field: sent.$field.into(),)*
                }
            }
        }
    };
}

wire!(Installation => LibraryInstallation {
    install_id: Option<String>,
    version: String,
    administrator: bool,
});

wire!(Section => LibrarySection {
    id: String,
    name: String,
});

wire!(Series => SeriesRef {
    id: String,
    section: String,
    name: String,
});

wire!(Author => Person {
    id: String,
    name: Option<String>,
});

wire!(Collection => LibraryCollection {
    id: String,
    title: Option<String>,
    item_count: Option<i32>,
});

wire!(Titled => BookRef {
    id: String,
    title: Option<String>,
});

wire!(Metadata => SeriesDescription {
    summary: Option<String>,
    genres: Vec<String>,
    release_year: Option<i32>,
    writers: Vec<String>,
    total_count: Option<i32>,
});

wire!(Place => ProgressLocator {
    book: String,
    section: Option<i32>,
    anchor: Option<String>,
    fraction: Option<f64>,
    locator: Option<String>,
    updated_at: Option<String>,
});

wire!(Row => SeriesListing {
    id: String,
    section: String,
    name: String,
    sort_name: Option<String>,
    created_at: String,
    revision: String,
    word_count: i64,
    pages: i32,
    pages_read: i32,
    last_read_at: Option<String>,
});

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Limit {
    rating: i32,
    include_unrated: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Account {
    id: String,
    name: String,
    created_at: String,
    can_download: bool,
    age_limit: Option<Limit>,
}

impl From<Account> for LinkedAccount {
    fn from(sent: Account) -> Self {
        Self {
            id: sent.id,
            name: sent.name,
            created_at: sent.created_at,
            can_download: sent.can_download,
            age_limit: sent.age_limit.map(|limit| AgeLimit {
                rating: limit.rating,
                include_unrated: limit.include_unrated,
            }),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Catalog {
    rows: Vec<Row>,
    has_more: bool,
}

impl From<Catalog> for CatalogPage {
    fn from(sent: Catalog) -> Self {
        Self {
            rows: sent.rows.into_iter().map(SeriesListing::from).collect(),
            has_more: sent.has_more,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Listed {
    rows: Vec<Series>,
    has_more: bool,
    total: Option<i32>,
}

impl From<Listed> for SeriesPage {
    fn from(sent: Listed) -> Self {
        Self {
            rows: sent.rows.into_iter().map(SeriesRef::from).collect(),
            has_more: sent.has_more,
            total: sent.total,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Book {
    id: String,
    number: Option<f64>,
    volume_name: Option<String>,
    title: Option<String>,
    title_name: Option<String>,
    range: Option<String>,
    special: bool,
    pages: i32,
    pages_read: i32,
    last_read_at: Option<String>,
    summary: Option<String>,
    writers: Vec<Author>,
    genres: Vec<String>,
    age_rating: i32,
    release_date: Option<String>,
    language: Option<String>,
    isbn: Option<String>,
    word_count: i64,
    formats: Vec<String>,
    created_at: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
}

impl From<Book> for BookListing {
    fn from(sent: Book) -> Self {
        Self {
            id: sent.id,
            number: sent.number,
            volume_name: sent.volume_name,
            title: sent.title,
            title_name: sent.title_name,
            range: sent.range,
            special: sent.special,
            pages: sent.pages,
            pages_read: sent.pages_read,
            last_read_at: sent.last_read_at,
            summary: sent.summary,
            writers: sent.writers.into_iter().map(Person::from).collect(),
            genres: sent.genres,
            age_rating: sent.age_rating,
            release_date: sent.release_date,
            language: sent.language,
            isbn: sent.isbn,
            word_count: sent.word_count,
            formats: sent.formats,
            created_at: sent.created_at,
            tags: sent.tags,
        }
    }
}
