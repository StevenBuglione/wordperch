use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_speech_api::{Choices, Connect, Connected, KeyChange, Saved, Service};
use wordperch_store::{Error, Result, Sqlite};

use crate::{Endpoint, Speech};

const SERVICE: &str = "speech.service";
const KEY: &str = "speech.key";

fn service(db: &Connection) -> Result<Option<Saved>> {
    let stored: Option<String> = db
        .query_row("SELECT value FROM server_setting WHERE name=?", [SERVICE], |r| r.get(0))
        .optional()?;
    let Some(stored) = stored else {
        return Ok(None);
    };
    let service = serde_json::from_str(&stored).map_err(|_| Error::Internal("the stored speech service"))?;
    let sealed_key = db
        .query_row("SELECT ciphertext FROM server_secret WHERE name=?", [KEY], |r| r.get(0))
        .optional()?;
    Ok(Some(Saved { service, sealed_key }))
}

fn save(db: &Connection, service: &Service, key: KeyChange<'_>, now: i64) -> Result<()> {
    let value = serde_json::to_string(service).map_err(|_| Error::Internal("the speech service to store"))?;
    db.execute(
        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        params![SERVICE, value],
    )?;
    match key {
        KeyChange::Keep => {}
        KeyChange::Set(sealed) => {
            db.execute(
                "INSERT INTO server_secret(name,ciphertext,updated_at) VALUES(?,?,?) ON CONFLICT(name) DO UPDATE SET ciphertext=excluded.ciphertext,updated_at=excluded.updated_at",
                params![KEY, sealed, now],
            )?;
        }
        KeyChange::Remove => {
            db.execute("DELETE FROM server_secret WHERE name=?", [KEY])?;
        }
    }
    Ok(())
}

fn forget(db: &Connection) -> Result<()> {
    db.execute("DELETE FROM server_setting WHERE name=?", [SERVICE])?;
    db.execute("DELETE FROM server_secret WHERE name=?", [KEY])?;
    Ok(())
}

fn allowed(db: &Connection, principal: &str, speaker: &str, destination: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM speech_consent WHERE principal_id=? AND speaker=? AND destination=?)",
        [principal, speaker, destination],
        |r| r.get(0),
    )?)
}

fn allow(db: &Connection, principal: &str, speaker: &str, destination: &str, now: i64) -> Result<()> {
    db.execute(
        "INSERT INTO speech_consent(principal_id,speaker,destination,given_at) VALUES(?,?,?,?)
         ON CONFLICT(principal_id,speaker) DO UPDATE SET destination=excluded.destination,given_at=excluded.given_at",
        params![principal, speaker, destination, now],
    )?;
    Ok(())
}

fn withdraw(db: &Connection, principal: &str, speaker: &str) -> Result<()> {
    db.execute(
        "DELETE FROM speech_consent WHERE principal_id=? AND speaker=?",
        [principal, speaker],
    )?;
    Ok(())
}

impl Choices<Sqlite> for Speech {
    #[inline]
    fn service(db: &Connection) -> Result<Option<Saved>> {
        service(db)
    }

    #[inline]
    fn save(db: &Connection, chosen: &Service, key: KeyChange<'_>, now: i64) -> Result<()> {
        save(db, chosen, key, now)
    }

    #[inline]
    fn forget(db: &Connection) -> Result<()> {
        forget(db)
    }

    #[inline]
    fn allowed(db: &Connection, principal: &str, speaker: &str, destination: &str) -> Result<bool> {
        allowed(db, principal, speaker, destination)
    }

    #[inline]
    fn allow(db: &Connection, principal: &str, speaker: &str, destination: &str, now: i64) -> Result<()> {
        allow(db, principal, speaker, destination, now)
    }

    #[inline]
    fn withdraw(db: &Connection, principal: &str, speaker: &str) -> Result<()> {
        withdraw(db, principal, speaker)
    }
}

impl Connect for Speech {
    fn connect(service: &Service, key: Option<&str>) -> std::result::Result<Connected, String> {
        let endpoint = Endpoint::new(service, key)?;
        Ok(Connected {
            destination: endpoint.host(),
            speaker: Arc::new(endpoint),
        })
    }
}
