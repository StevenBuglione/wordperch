//! What the owner sees and sets for the readers of the active library (Kotlin `admin/AdminRoutes.kt`
//! `GET /admin/overview` and `GET /admin/readers`, `auth/SignInRoutes.kt` `readerName` and `lastGroups`, and
//! `auth/IdentitySetup.kt` `SignInEmails`), statement by statement.

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::Serialize;

use crate::Result;

/// The active library's connection and the address it reaches its library at (Kotlin's `activeSource`).
pub fn active_source(db: &Connection) -> Result<Option<(String, String)>> {
    Ok(db
        .query_row(
            "SELECT c.id,c.base_url FROM library_connection c JOIN library_active_source a ON a.connection_id=c.id
             WHERE a.singleton=1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

/// The counts Admin's overview shows (Kotlin `AdminOverview`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counts {
    /// The active library's address, if there is one.
    pub origin: Option<String>,
    /// The catalogue size the last time a reader opened the whole library, as `ServerSettings.catalogTotal` reads
    /// it; `Err` holds text Kotlin would read with digits of another script.
    pub books: std::result::Result<Option<i32>, String>,
    /// Active readers of the active library.
    pub readers: i64,
    /// Paired TVs that haven't expired, of every library.
    pub devices: i64,
}

/// Admin's overview counts at `now`.
pub fn counts(db: &Connection, now: i64) -> Result<Counts> {
    let source = active_source(db)?;
    let readers = match &source {
        None => 0,
        Some((id, _)) => db.query_row(
            "SELECT count(*) FROM library_reader WHERE connection_id=? AND active=1",
            [id],
            |row| row.get(0),
        )?,
    };
    let devices = db.query_row("SELECT count(*) FROM display_device WHERE expires_at>?", [now], |row| {
        row.get(0)
    })?;
    let total: Option<String> = db
        .query_row(
            "SELECT value FROM server_setting WHERE name='catalog_total'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let books = match total {
        None => Ok(None),
        Some(text) => match wordperch_domain::kotlin::to_long(&text) {
            Ok(value) => Ok(value.and_then(|v| i32::try_from(v).ok())),
            Err(_) => Err(text),
        },
    };
    Ok(Counts {
        origin: source.map(|(_, origin)| origin),
        books,
        readers,
        devices,
    })
}

/// A paired TV as Admin lists it under its reader (Kotlin `AdminDevice`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub expires_at: i64,
}

/// A secret a reader keeps in the vault: which one and its state, never a value or handle (`AdminCredential`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Credential {
    pub kind: String,
    pub provider: String,
    pub state: String,
    pub updated_at: i64,
}

/// One reader as Admin lists them (Kotlin `AdminReader`, every field written).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reader {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub signed_in: bool,
    pub devices: Vec<Device>,
    pub oidc_linked: bool,
    pub credentials: Vec<Credential>,
}

/// Admin's readers (`AdminReaders`).
#[derive(Debug, Clone, Serialize)]
pub struct Readers {
    pub readers: Vec<Reader>,
}

/// Every reader of the active library, active ones first, then by name; none without an active library.
pub fn list(db: &Connection, now: i64) -> Result<Readers> {
    let Some((source, _)) = active_source(db)? else {
        return Ok(Readers { readers: Vec::new() });
    };
    let mut devices: Vec<(String, Device)> = Vec::new();
    let mut query =
        db.prepare("SELECT id,principal_id,name,expires_at FROM display_device WHERE expires_at>? ORDER BY name")?;
    let mut rows = query.query([now])?;
    while let Some(row) = rows.next()? {
        devices.push((
            row.get(1)?,
            Device {
                id: row.get(0)?,
                name: row.get(2)?,
                expires_at: row.get(3)?,
            },
        ));
    }
    let credentials = credentials(db, now)?;
    let mut query = db.prepare(
        "SELECT r.id,r.name,r.active,
           EXISTS(SELECT 1 FROM reader_session s WHERE s.reader_id=r.id AND s.expiry>?),
           EXISTS(SELECT 1 FROM reader_oidc_identity o WHERE o.principal_id=r.id)
         FROM library_reader r WHERE r.connection_id=? ORDER BY r.active DESC, lower(r.name)",
    )?;
    let mut rows = query.query(params![now, source])?;
    let mut readers = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        readers.push(Reader {
            name: row.get(1)?,
            active: row.get::<_, i64>(2)? == 1,
            signed_in: row.get::<_, i64>(3)? == 1,
            devices: devices
                .iter()
                .filter(|(owner, _)| *owner == id)
                .map(|(_, device)| device.clone())
                .collect(),
            oidc_linked: row.get::<_, i64>(4)? == 1,
            credentials: credentials
                .iter()
                .filter(|(owner, _)| *owner == id)
                .map(|(_, credential)| credential.clone())
                .collect(),
            id,
        });
    }
    Ok(Readers { readers })
}

/// Every reader's vault entries, by kind and provider (Kotlin `CredentialVault.summaries`).
fn credentials(db: &Connection, now: i64) -> Result<Vec<(String, Credential)>> {
    let mut query = db.prepare(
        "SELECT principal_id,kind,provider,state,expires_at,updated_at FROM reader_credential ORDER BY kind,provider",
    )?;
    let mut rows = query.query([])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let expired = row.get::<_, Option<i64>>(4)?.is_some_and(|at| at <= now);
        out.push((
            row.get(0)?,
            Credential {
                kind: row.get(1)?,
                provider: row.get(2)?,
                state: if expired { "expired".into() } else { row.get(3)? },
                updated_at: row.get(5)?,
            },
        ));
    }
    Ok(out)
}

/// The name of reader `id` of the active library, or `None` (Kotlin's `readerName`).
pub fn name(db: &Connection, id: &str) -> Result<Option<String>> {
    let Some((source, _)) = active_source(db)? else {
        return Ok(None);
    };
    Ok(db
        .query_row(
            "SELECT name FROM library_reader WHERE id=? AND connection_id=?",
            params![id, source],
            |row| row.get(0),
        )
        .optional()?)
}

/// Whether the reader linked an account at any identity provider.
pub fn oidc_linked(db: &Connection, id: &str) -> Result<bool> {
    Ok(db
        .query_row("SELECT 1 FROM reader_oidc_identity WHERE principal_id=?", [id], |_| {
            Ok(())
        })
        .optional()?
        .is_some())
}

/// The groups the provider named at the reader's last sign-in, each once, in the order first named; none when they
/// don't read as a list of strings (Kotlin's `lastGroups`).
pub fn last_groups(db: &Connection, id: &str) -> Result<Vec<String>> {
    let text: Option<String> = db
        .query_row(
            "SELECT groups FROM reader_oidc_identity WHERE principal_id=? AND groups IS NOT NULL ORDER BY signed_in_at DESC LIMIT 1",
            [id],
            |row| row.get(0),
        )
        .optional()?;
    let named: Vec<String> = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut groups: Vec<String> = Vec::with_capacity(named.len());
    for group in named {
        if !groups.contains(&group) {
            groups.push(group);
        }
    }
    Ok(groups)
}

/// The email the owner expects the reader to sign in with (Kotlin `SignInEmails.of`).
pub fn sign_in_email(db: &Connection, id: &str) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT email FROM reader_sign_in_email WHERE principal_id=?",
            [id],
            |row| row.get(0),
        )
        .optional()?)
}

/// Sets or clears the reader's email; `false` when another reader has it (Kotlin `SignInEmails.set`).
pub fn set_sign_in_email(tx: &Transaction<'_>, id: &str, email: Option<&str>, now: i64) -> Result<bool> {
    let Some(email) = email else {
        tx.execute("DELETE FROM reader_sign_in_email WHERE principal_id=?", [id])?;
        return Ok(true);
    };
    if crate::identity::reader_for_email(tx, email)?.is_some_and(|other| other != id) {
        return Ok(false);
    }
    tx.execute(
        "INSERT INTO reader_sign_in_email VALUES(?,?,?) ON CONFLICT(principal_id) DO UPDATE SET email=excluded.email,set_at=excluded.set_at",
        params![id, email, now],
    )?;
    Ok(true)
}
