use wordperch_core::reading::reach::ConfirmedReach;
use wordperch_store::{Result, Sqlite};

use rusqlite::Connection;

impl wordperch_study_api::reading::Reading<Sqlite> for crate::Reading {
    #[inline]
    fn confirmed_reach(db: &Connection, principal: &str, edition: &str) -> Result<ConfirmedReach> {
        super::confirmed_reach(db, principal, edition)
    }

    #[inline]
    fn evidence_text(db: &Connection, edition: &str, href: &str) -> Result<String> {
        super::evidence_text(db, edition, href)
    }
}
