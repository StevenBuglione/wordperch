use wordperch_contract::types as t;
use wordperch_creations_api::Creations as _;
use wordperch_creations_api::run::{Around, Language};
use wordperch_helpers_api::Helper;
use wordperch_store::{Error, Result};

use crate::Services;

pub(super) const FAILED: &str = "helper_failed";

pub(super) fn shown<T>(told: Result<T>) -> Result<Option<T>> {
    match told {
        Err(Error::Failure(FAILED)) => {
            tracing::warn!("a helper could not be read");
            Ok(None)
        }
        told => told.map(Some),
    }
}

pub(super) fn row<S: Services>(helper: Helper, language: Language) -> t::HelperRow {
    t::HelperRow {
        id: helper.id,
        example: helper.example,
        name: helper.name,
        icon: helper.icon,
        state: t::HelperState::Stopped,
        line: Some(S::Creations::around(Around::Unread, language)),
        books: Vec::new(),
        quote: None,
    }
}

pub(super) fn page<S: Services>(helper: Helper, language: Language) -> t::Helper {
    t::Helper {
        id: helper.id,
        example: helper.example,
        name: helper.name,
        icon: helper.icon,
        state: t::HelperState::Stopped,
        on_tv: helper.on_tv,
        messages: None,
        sentences: Vec::new(),
        also: Vec::new(),
        card: t::HelperCard {
            books: Vec::new(),
            quote: None,
            empty: None,
            press: None,
            diary: None,
        },
        before: String::new(),
        next: None,
        may: String::new(),
        stopped: Some(S::Creations::around(Around::Unread, language)),
        fingerprint: None,
    }
}
