use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_harness_api::Supply;
use wordperch_store::{Result, Store};

pub use wordperch_intelligence_api::providers::readers::{Agreement, Disclosure};

pub fn of(supply: &Supply) -> Option<Disclosure> {
    let shown = supply.disclosure.as_ref()?;
    let written = serde_json::json!([supply.name, supply.vendor, shown]).to_string();
    Some(Disclosure {
        version: wordperch_agents::sha256(written.as_bytes()),
        adults_only: shown.adults_only,
        points: shown.points.clone(),
        manage: shown.manage.clone(),
    })
}

pub fn given(db: &Connection, reader: &str, provider: &str, disclosure: &Disclosure) -> Result<Agreement> {
    let held = db.query_row(
        "SELECT disclosure,adult FROM reader_ai_agreement WHERE principal_id=? AND provider=?",
        params![reader, provider],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
    );
    let held = held.optional()?;
    Ok(match held {
        None => Agreement::NotGiven,
        Some((version, adult)) if version == disclosure.version && (adult || !disclosure.adults_only) => {
            Agreement::Given
        }
        Some(_) => Agreement::Outdated,
    })
}

pub fn agree(
    db: &Connection,
    reader: &str,
    provider: &str,
    disclosure: &Disclosure,
    adult: bool,
    now: i64,
) -> Result<()> {
    db.execute(
        "INSERT INTO reader_ai_agreement(principal_id,provider,disclosure,adult,agreed_at) VALUES(?,?,?,?,?)
         ON CONFLICT(principal_id,provider) DO UPDATE SET
         disclosure=excluded.disclosure,adult=excluded.adult,agreed_at=excluded.agreed_at",
        params![reader, provider, disclosure.version, adult, now],
    )?;
    Ok(())
}

pub fn forget(db: &Connection, reader: &str, provider: &str) -> Result<()> {
    db.execute(
        "DELETE FROM reader_ai_agreement WHERE principal_id=? AND provider=?",
        params![reader, provider],
    )?;
    Ok(())
}

#[derive(Clone)]
pub struct Agreements {
    pub disclosure: Disclosure,
    pub store: Arc<Store>,
}

impl std::fmt::Debug for Agreements {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Agreements({})", self.disclosure.version)
    }
}
