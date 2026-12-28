use super::{Aead, Connection, KeyFailure, Linked, Result, Store, Transaction, Zeroizing};
use wordperch_accounts_api::upstream::{Binding, Library, Member};
use wordperch_store::Sqlite;

impl wordperch_accounts_api::upstream::Upstream<Sqlite> for crate::Accounts {
    #[inline]
    fn members(db: &Connection, principal: &str) -> Result<Vec<Member>> {
        super::members::list(db, principal)
    }
    #[inline]
    fn bind(tx: &Transaction<'_>, aead: &Aead, principal: &str, link: Binding<'_>, now: i64) -> Result<()> {
        super::members::bind(tx, aead, principal, &link, now)
    }
    #[inline]
    fn reject_member(tx: &Transaction<'_>, connection: &str, linked: &Linked, now: i64) -> Result<()> {
        super::members::reject(tx, connection, linked, now)
    }
    #[inline]
    fn scoped_sections(allowed: Option<&[String]>, connection: &str, sections: &[String]) -> Vec<String> {
        super::members::allowed(allowed, connection, sections)
    }
    #[inline]
    fn readers_of(db: &Connection, library: Library<'_>, now: i64) -> Result<Vec<String>> {
        super::members::readers_of(db, library, now)
    }
    #[inline]
    fn sources_of(db: &Connection, reader: &str, now: i64) -> Result<Vec<String>> {
        super::sources_of(db, reader, now)
    }
    #[inline]
    fn first_source_of(db: &Connection, reader: &str, now: i64) -> Result<String> {
        super::first_source_of(db, reader, now)
    }
    #[inline]
    fn refused_links(db: &Connection, reader: &str, now: i64) -> Result<Vec<String>> {
        super::members::refused_links(db, reader, now)
    }
    #[inline]
    fn scheduled(db: &Connection, reader: &str, connection: &str) -> Result<Linked> {
        super::scheduled(db, reader, connection)
    }

    #[inline]
    fn still_current(db: &Connection, linked: &Linked, connection: &str) -> Result<bool> {
        super::still_current(db, linked, connection)
    }

    #[inline]
    fn require_current(db: &Connection, linked: &Linked, connection: &str) -> Result<()> {
        super::require_current(db, linked, connection)
    }

    #[inline]
    fn key(
        store: &Store,
        aead: &Aead,
        linked: &Linked,
        connection: &str,
        now: i64,
    ) -> std::result::Result<Zeroizing<String>, KeyFailure> {
        super::key(store, aead, linked, connection, now)
    }

    #[inline]
    fn link_for(db: &Connection, grant: &crate::reader::Grant, connection: &str, now: i64) -> Result<Linked> {
        super::link_for(db, grant, connection, now)
    }

    #[inline]
    fn keep_created(tx: &Transaction<'_>, linked: &Linked, connection: &str, created: &str) -> Result<()> {
        super::keep_created(tx, linked, connection, created)
    }

    #[inline]
    fn keep_created_for(
        tx: &Transaction<'_>,
        grant: &crate::reader::Grant,
        linked: &Linked,
        connection: &str,
        created: &str,
        now: i64,
    ) -> Result<()> {
        super::keep_created_for(tx, grant, linked, connection, created, now)
    }

    #[inline]
    fn key_rejected(tx: &Transaction<'_>, linked: &Linked, now: i64) -> Result<()> {
        super::key_rejected(tx, linked, now)
    }
}
