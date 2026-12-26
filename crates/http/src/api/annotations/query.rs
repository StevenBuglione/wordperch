use axum::http::request::Parts;
use wordperch_core::utf16;
use wordperch_library_api::highlights::Filter;
use wordperch_store::Error;

use crate::api::account::Stop;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Number {
    Absent,
    Invalid,
    Is(i64),
}

pub(super) struct Query(crate::query::Query);

impl Query {
    pub(super) fn of(parts: &Parts) -> Self {
        Self(crate::query::Query::of(&parts.uri).unwrap_or_default())
    }

    pub(super) fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name)
    }

    pub(super) fn number(&self, name: &str) -> Number {
        match self.get(name).map(utf16::to_long) {
            None => Number::Absent,
            Some(None) => Number::Invalid,
            Some(Some(n)) => Number::Is(n),
        }
    }

    pub(super) fn revision(&self) -> Result<Option<i32>, Stop> {
        let wrong = || Stop::Fail(Error::Failure("invalid_note"));
        match self.number("expectedRevision") {
            Number::Absent => Ok(None),
            Number::Invalid => Err(wrong()),
            Number::Is(n) => i32::try_from(n).map(Some).map_err(|_| wrong()),
        }
    }

    pub(super) fn filter(&self) -> Result<Filter, Stop> {
        let seconds = |name| match self.number(name) {
            Number::Invalid => Err(Stop::Fail(Error::Failure("invalid_highlight_query"))),
            Number::Is(n) => Ok(Some(n)),
            Number::Absent => Ok(None),
        };
        let given = |name| self.get(name).filter(|v| !v.is_empty()).map(str::to_owned);
        Ok(Filter {
            q: self.get("q").unwrap_or_default().to_owned(),
            book: given("book"),
            tag: given("tag"),
            from: seconds("from")?,
            to: seconds("to")?,
        })
    }
}
