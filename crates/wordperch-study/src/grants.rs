//! Who may use the local model and who curates shared metadata (Kotlin `study/LocalProviderGrants.kt` and
//! `metadata/EnrichmentOverlays.kt`): the checks the routes make, and the owner's curator list and changes.

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};

/// `canUseProvider`: the reader holds the model's grant (with scheduling, for `scheduled` work) and, for a registry
/// plugin's model, turned that plugin on.
pub fn can_use(db: &Connection, principal: &str, profile: &str, scheduled: bool) -> Result<bool> {
    let granted = db
        .query_row(
            "SELECT 1 FROM local_provider_grant WHERE principal_id=? AND profile=? AND (?=0 OR can_schedule=1)",
            params![principal, profile, scheduled],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    Ok(granted && plugin_chosen(db, principal, profile)?)
}

/// `registryPluginChosen`.
fn plugin_chosen(db: &Connection, principal: &str, profile: &str) -> Result<bool> {
    let Some(rest) = profile.strip_prefix("plugin:") else {
        return Ok(true);
    };
    let plugin = rest.split(':').next().unwrap_or_default();
    Ok(db.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM plugin_registry_install WHERE plugin_id=?)
            OR EXISTS (SELECT 1 FROM plugin_reader_choice WHERE principal_id=? AND plugin_id=?)",
        [plugin, principal, plugin],
        |r| r.get::<_, i64>(0),
    )? == 1)
}

/// `isCurator`.
pub fn is_curator(db: &Connection, principal: &str) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM enrichment_curator_grant WHERE principal_id=?",
            [principal],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// `CuratorGrant`.
#[derive(Debug, Clone, Serialize)]
pub struct Curator {
    pub id: String,
    pub name: String,
    pub curator: bool,
}

/// `CuratorGrantUpdate`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CuratorChange {
    pub curator: bool,
}

/// `listCuratorGrants`: the library's active readers by name, each with whether they curate.
pub fn curators(db: &Connection, source: &str) -> Result<Vec<Curator>> {
    Ok(db
        .prepare(
            "SELECT r.id, r.name, g.principal_id IS NOT NULL FROM library_reader r
            LEFT JOIN enrichment_curator_grant g ON g.principal_id=r.id
            WHERE r.connection_id=? AND r.active=1 ORDER BY lower(r.name), r.id",
        )?
        .query_map([source], |r| {
            Ok(Curator {
                id: r.get(0)?,
                name: r.get(1)?,
                curator: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// `setCuratorGrant`: a reader curates or stops; stopping cancels their shared work for good and pauses their shared
/// schedules.
pub fn set_curator(db: &Connection, source: &str, principal: &str, curator: bool, now: i64) -> Result<Curator> {
    let name: String = db
        .query_row(
            "SELECT name FROM library_reader WHERE id=? AND connection_id=? AND active=1",
            [principal, source],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(Error::Failure("provider_reader_not_found"))?;
    if curator {
        db.execute(
            "INSERT OR REPLACE INTO enrichment_curator_grant(principal_id, granted_at) VALUES(?,?)",
            params![principal, now],
        )?;
    } else {
        db.execute("DELETE FROM enrichment_curator_grant WHERE principal_id=?", [principal])?;
        db.execute(
            "UPDATE metadata_job SET state='cancelled', fence=NULL, lease_until=NULL,
                reason='curator_grant_required', updated_at=?
            WHERE principal_id=? AND visibility='shared' AND state IN ('queued','running')",
            params![now, principal],
        )?;
        db.execute(
            "UPDATE metadata_schedule SET paused=1, etag=lower(hex(randomblob(16))), updated_at=?
            WHERE principal_id=? AND visibility='shared' AND paused=0",
            params![now, principal],
        )?;
    }
    Ok(Curator {
        id: principal.to_owned(),
        name,
        curator,
    })
}
