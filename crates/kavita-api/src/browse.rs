use wordperch_library_provider_api::SeriesRef;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Writer(i32),
    Collection(i32),
}

impl Filter {
    pub const fn statement(self) -> (i32, i32) {
        match self {
            Self::Writer(id) => (17, id),
            Self::Collection(id) => (7, id),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesPage {
    pub rows: Vec<SeriesRef>,
    pub more: bool,
    pub total: Option<i32>,
}
