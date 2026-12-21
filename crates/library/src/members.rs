mod service;

use rusqlite::{Connection, OptionalExtension as _, params};
pub use wordperch_library_api::members::{AdminLibraries, AdminLibrary, LibraryKind};
use wordperch_store::{Error, Result};

#[derive(Debug)]
struct Member {
    connection: String,
    name: String,
    provider: String,
    location: String,
    enabled: bool,
    reader_accounts: bool,
    linked_readers: i32,
}

fn members(db: &Connection) -> rusqlite::Result<Vec<Member>> {
    let mut query = db.prepare(
        "SELECT m.connection_id, m.key, m.name, m.provider, c.base_url, m.enabled, m.reader_accounts,
            (SELECT count(*) FROM library_member_account a WHERE a.connection_id=m.connection_id)
         FROM library_member m JOIN library_connection c ON c.id=m.connection_id ORDER BY m.position",
    )?;
    let rows = query.query_map([], |r| {
        Ok(Member {
            connection: r.get(0)?,
            name: r.get(2)?,
            provider: r.get(3)?,
            location: r.get(4)?,
            enabled: r.get::<_, i64>(5)? == 1,
            reader_accounts: r.get::<_, i64>(6)? == 1,
            linked_readers: r.get(7)?,
        })
    })?;
    rows.collect()
}

fn active_source(db: &Connection) -> rusqlite::Result<Option<(String, String)>> {
    db.query_row(
        "SELECT c.id,c.base_url FROM library_connection c JOIN library_active_source a ON a.connection_id=c.id
         WHERE a.singleton=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

fn books(db: &Connection, connection: &str) -> rusqlite::Result<Option<i32>> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM catalog_sync WHERE connection_id=?1 AND finished_at IS NOT NULL),
                (SELECT count(*) FROM catalog_book WHERE connection_id=?1)",
        [connection],
        |r| Ok((r.get::<_, i64>(0)? == 1).then_some(r.get(1)?)),
    )
}

pub fn libraries(db: &Connection, served: bool) -> rusqlite::Result<AdminLibraries> {
    let mut libraries = Vec::new();
    if let Some((id, origin)) = active_source(db)? {
        libraries.push(AdminLibrary {
            books: books(db, &id)?,
            id,
            name: "Kavita".into(),
            kind: "Kavita".into(),
            location: origin,
            first: true,
            state: if served { "connected" } else { "unavailable" },
            accounts: false,
            reader_accounts: false,
            linked_readers: 0,
        });
    }
    for m in members(db)? {
        let native = matches!(m.provider.as_str(), "folder" | "managed");
        let available = native
            && db.query_row(
                "SELECT EXISTS(SELECT 1 FROM folder_source WHERE connection_id=? AND failure IS NULL)",
                [&m.connection],
                |r| r.get::<_, bool>(0),
            )?;
        let count = if native {
            Some(db.query_row(
                "SELECT count(*) FROM folder_entry WHERE connection_id=? AND missing_since IS NULL",
                [&m.connection],
                |r| r.get(0),
            )?)
        } else {
            books(db, &m.connection)?
        };
        libraries.push(AdminLibrary {
            books: count,
            id: m.connection,
            name: m.name,
            kind: m.provider,
            location: m.location,
            first: false,
            state: if !m.enabled {
                "disabled"
            } else if available {
                "connected"
            } else {
                "unavailable"
            },
            accounts: false,
            reader_accounts: m.reader_accounts,
            linked_readers: m.linked_readers,
        });
    }
    Ok(AdminLibraries {
        libraries,
        kinds: vec![
            LibraryKind {
                id: "managed",
                name: "WordPerch",
                location: "Folder name",
                example: "Books",
                credential: None,
                accounts: false,
            },
            LibraryKind {
                id: "folder",
                name: "Read-only folder",
                location: "Mounted folder name",
                example: "Archive",
                credential: None,
                accounts: false,
            },
        ],
    })
}

pub fn names(db: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
    Ok(libraries(db, false)?
        .libraries
        .into_iter()
        .map(|l| (l.id, l.name))
        .collect())
}

fn audit(db: &Connection, action: &str, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO installation_audit(action, occurred_at) VALUES(?, ?)",
        params![action, now],
    )?;
    Ok(())
}

fn renumber(db: &Connection, ids: &[String]) -> rusqlite::Result<()> {
    db.execute("UPDATE library_member SET position = position + 1000000", [])?;
    let mut update = db.prepare("UPDATE library_member SET position=? WHERE connection_id=?")?;
    for (i, id) in (1_i64..).zip(ids) {
        update.execute(params![i, id])?;
    }
    Ok(())
}

pub fn order(db: &Connection, ids: &[String], now: i64) -> Result<()> {
    let current: Vec<String> = members(db)?.into_iter().map(|m| m.connection).collect();
    let wanted: std::collections::HashSet<&String> = ids.iter().collect();
    let have: std::collections::HashSet<&String> = current.iter().collect();
    if ids.len() != current.len() || wanted != have {
        return Err(Error::Failure("library_order_changed"));
    }
    renumber(db, ids)?;
    Ok(audit(db, "library-order-changed", now)?)
}

fn first(db: &Connection, id: &str) -> Result<()> {
    if active_source(db)?.is_some_and(|(active, _)| active == id) {
        return Err(Error::Failure("first_library_fixed"));
    }
    Ok(())
}

pub fn change(db: &Connection, id: &str, enabled: Option<bool>, reader_accounts: Option<bool>, now: i64) -> Result<()> {
    first(db, id)?;
    if enabled.is_none() && reader_accounts.is_none() {
        return Err(Error::Failure("invalid_library"));
    }
    if let Some(on) = reader_accounts {
        let entry = members(db)?
            .into_iter()
            .find(|m| m.connection == id)
            .ok_or(Error::Failure("library_not_found"))?;
        if on {
            return Err(Error::Failure("invalid_library"));
        }
        if entry.reader_accounts {
            db.execute(
                "UPDATE library_member SET reader_accounts=0 WHERE connection_id=?",
                [id],
            )?;
            audit(db, "library-reader-accounts-off", now)?;
        }
    }
    if let Some(on) = enabled {
        let changed = db.execute(
            "UPDATE library_member SET enabled=? WHERE connection_id=?",
            params![i64::from(on), id],
        )?;
        if changed == 0 {
            return Err(Error::Failure("library_not_found"));
        }
        audit(db, if on { "library-enabled" } else { "library-disabled" }, now)?;
    }
    Ok(())
}

pub fn remove(db: &Connection, id: &str, now: i64) -> Result<()> {
    first(db, id)?;
    if db.execute("DELETE FROM library_member WHERE connection_id=?", [id])? == 0 {
        return Err(Error::Failure("library_not_found"));
    }
    let ids: Vec<String> = members(db)?.into_iter().map(|m| m.connection).collect();
    renumber(db, &ids)?;
    Ok(audit(db, "library-removed", now)?)
}

pub fn unlink_account(db: &Connection, reader: &str, key: &str, now: i64) -> Result<()> {
    let shaped = (1..=16).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    if !shaped {
        return Err(Error::Failure("library_not_found"));
    }
    let connection = format!("member-{key}");
    let row = db.execute(
        "DELETE FROM library_member_account WHERE reader_id=? AND connection_id=?",
        params![reader, connection],
    )?;
    let handle: Option<String> = db
        .query_row(
            "SELECT handle FROM reader_credential WHERE principal_id=? AND kind='library' AND provider=?",
            params![reader, connection],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(handle) = &handle {
        let slot: Option<(String, String)> = db
            .query_row(
                "DELETE FROM reader_credential WHERE principal_id=? AND handle=? RETURNING kind,provider",
                params![reader, handle],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (kind, provider) = slot.ok_or(Error::Failure("credential_not_found"))?;
        db.execute(
            "INSERT INTO credential_audit(principal_id,handle,kind,provider,action,actor,occurred_at)
             VALUES(?,?,?,?,'removed','reader',?)",
            params![reader, handle, kind, provider, now],
        )?;
    }
    if row == 0 && handle.is_none() {
        return Err(Error::Failure("library_not_found"));
    }
    Ok(())
}

pub fn register(db: &Connection, name: &str, location: &str, provider: &str, now: i64) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err(Error::Failure("invalid_library"));
    }
    let key: String = wordperch_store::uuid()?
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(16)
        .collect();
    let id = format!("member-{key}");
    db.execute(
        "INSERT OR IGNORE INTO library_connection(id,base_url) VALUES('native-folders','folder:')",
        [],
    )?;
    db.execute(
        "INSERT INTO library_connection(id,base_url) VALUES(?,?)",
        params![id, location],
    )?;
    db.execute(
        "INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
          SELECT ?,?,?,?,coalesce(max(position),0)+1,X'',? FROM library_member",
        params![id, key, name, provider, now],
    )?;
    audit(db, "library-added", now)?;
    Ok(id)
}
