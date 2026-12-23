use wordperch_store::rusqlite::{self, Connection, OptionalExtension as _, params};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Catalog,
    Blocked,
}

impl Kind {
    const fn name(self) -> &'static str {
        match self {
            Self::Catalog => "CATALOG",
            Self::Blocked => "BLOCKED",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Signed {
    pub serial: i64,
    pub digest: String,
    pub key: String,
}

pub(crate) fn newest(db: &Connection, kind: Kind, source: &str) -> rusqlite::Result<Option<Signed>> {
    db.query_row(
        "SELECT serial, digest, key_id FROM plugin_signed_list WHERE kind = ? AND source = ?",
        [kind.name(), source],
        |row| {
            Ok(Signed {
                serial: row.get(0)?,
                digest: row.get(1)?,
                key: row.get(2)?,
            })
        },
    )
    .optional()
}

pub(crate) fn keep(db: &Connection, kind: Kind, source: &str, taken: &Signed, at: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO plugin_signed_list(kind, source, serial, digest, key_id, seen_at) VALUES (?,?,?,?,?,?)
         ON CONFLICT(kind, source) DO UPDATE SET serial = excluded.serial, digest = excluded.digest,
             key_id = excluded.key_id, seen_at = excluded.seen_at",
        params![kind.name(), source, taken.serial, taken.digest, taken.key, at],
    )?;
    Ok(())
}

pub(crate) fn forget(db: &Connection, kind: Kind, source: &str) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM plugin_signed_list WHERE kind = ? AND source = ?",
        [kind.name(), source],
    )?;
    Ok(())
}
