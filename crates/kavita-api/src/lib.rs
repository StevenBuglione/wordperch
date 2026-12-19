use workspace_hack as _;

pub mod browse;
pub mod catalog;
pub mod client;
#[cfg(feature = "contract")]
pub mod contract;
pub mod cover;
pub mod download;
pub mod setup;

pub use browse::Filter;
pub use browse::SeriesPage;
pub use catalog::Page;
pub use catalog::ReadingList;
pub use catalog::ReadingListItem;
pub use catalog::Series;
pub use cover::COVER_TYPES;
pub use cover::Cover;
pub use cover::MAX_COVER;
pub use download::MAX_ORIGINAL_BYTES;
pub use download::Receipt;

pub const VERSION: &str = "0.9.1.4";

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Failure(pub &'static str);

#[derive(Debug, thiserror::Error)]
#[error("invalid Kavita CA bundle: {0}")]
pub struct TrustError(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub created: String,
}

#[must_use]
pub fn is_key(value: &str) -> bool {
    (8..=128).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b))
}

impl From<Failure> for wordperch_library_provider_api::LibraryFailure {
    fn from(failure: Failure) -> Self {
        Self::of(failure.0).unwrap_or(Self::CONTRACT)
    }
}
