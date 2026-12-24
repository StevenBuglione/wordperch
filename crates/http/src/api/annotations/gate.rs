use axum::http::request::Parts;
use rusqlite::Connection;
use wordperch_accounts_api::display::Display as _;
use wordperch_accounts_api::reader::Grant;
use wordperch_store::Error;

use crate::Services;

#[derive(Default)]
pub(super) struct Gate {
    pub(super) expected: Option<Vec<u8>>,
    pub(super) refusal: Option<&'static str>,
}

pub(super) fn expected(parts: &Parts, name: &str) -> Option<Vec<u8>> {
    parts.headers.get(name).map(|v| v.as_bytes().to_vec())
}

impl Gate {
    pub(super) fn passed<S: Services>(&self, db: &Connection, grant: &Grant) -> wordperch_store::Result<()> {
        if let Some(expected) = &self.expected {
            let owner = if grant.display {
                S::AccountsDisplay::device_for(db, grant.digest.as_slice())?
                    .ok_or(Error::Failure("sign_in_required"))?
            } else {
                grant.id.clone()
            };
            if *expected != owner.as_bytes() {
                return Err(Error::Failure("checkpoint_reader_changed"));
            }
        }
        self.refusal.map_or(Ok(()), |code| Err(Error::Failure(code)))
    }
}
