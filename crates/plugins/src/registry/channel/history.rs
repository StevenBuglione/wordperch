use wordperch_artifacts::sha256;
use wordperch_store::rusqlite::{Connection, OptionalExtension as _, params};

use super::{Failure, Request, reject};
use crate::registry::{Error, Registries};

fn record(db: &Connection, key: &str, serial: u64, hash: &str) -> Result<(), Error> {
    let prior: Option<String> = db
        .query_row("SELECT value FROM server_setting WHERE name=?", [key], |row| row.get(0))
        .optional()?;
    if let Some(value) = prior {
        let (seen, digest): (u64, String) =
            serde_json::from_str(&value).map_err(|_| reject("The channel record is unreadable."))?;
        if seen > serial || (seen == serial && digest != hash) {
            return Err(reject("A previous check found a newer or conflicting channel revision.").into());
        }
        if seen == serial {
            return Ok(());
        }
    }
    let next = serde_json::to_string(&(serial, hash)).map_err(|_| reject("Could not record the channel."))?;
    db.execute(
        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        params![key, next],
    )?;
    Ok(())
}

impl Registries {
    pub(super) async fn observe(&self, request: &Request<'_>, serial: u64, digest: String) -> Result<(), Failure> {
        let scope = serde_json::to_vec(&(request.address, request.namespace, request.channel))
            .map_err(|_| reject("Invalid channel name."))?;
        let key = format!("plugin.channel.{}", sha256(&scope));
        self.blocking_write(move |db| record(db, &key, serial, &digest))
            .await
            .map_err(|error| match error {
                Error::Refused(failure) => failure,
                Error::Store(_) => Failure::new("storage_unavailable", 503, "Could not record the channel."),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freshness_survives_a_new_connection_and_rejects_equivocation() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("history.db");
        let db = Connection::open(&path).unwrap();
        db.execute(
            "CREATE TABLE server_setting(name TEXT PRIMARY KEY, value TEXT NOT NULL)",
            [],
        )
        .unwrap();
        record(&db, "alpha", 2, "a").unwrap();
        drop(db);
        let db = Connection::open(&path).unwrap();
        assert!(record(&db, "alpha", 1, "a").is_err());
        assert!(record(&db, "alpha", 2, "b").is_err());
        record(&db, "alpha", 2, "a").unwrap();
        record(&db, "beta", 1, "other").unwrap();
        record(&db, "alpha", 3, "b").unwrap();
        assert!(record(&db, "alpha", 2, "a").is_err());
    }
}
