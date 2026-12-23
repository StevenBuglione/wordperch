use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_store::{Error, Result, Sqlite};
use wordperch_voice_api::{Choices, Chosen, Consent, KeyChange, Saved, Service};

use crate::{Intelligence, settings};

const SERVICE: &str = "voice.service";
const KEY: &str = "voice.key";
const FIRST: &str = "voice.agent";

fn put(db: &Connection, name: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        [name, value],
    )?;
    Ok(())
}

fn remove(db: &Connection, name: &str) -> Result<()> {
    db.execute("DELETE FROM server_setting WHERE name=?", [name])?;
    Ok(())
}

impl Choices<Sqlite> for Intelligence {
    fn service(db: &Connection) -> Result<Option<Saved>> {
        let Some(stored) = settings::value(db, SERVICE)? else {
            return Ok(None);
        };
        let service = serde_json::from_str(&stored).map_err(|_| Error::Internal("the stored voice service"))?;
        let sealed_key = db
            .query_row("SELECT ciphertext FROM server_secret WHERE name=?", [KEY], |r| r.get(0))
            .optional()?;
        Ok(Some(Saved { service, sealed_key }))
    }

    fn save(db: &Connection, service: &Service, key: KeyChange<'_>, now: i64) -> Result<()> {
        let value = serde_json::to_string(service).map_err(|_| Error::Internal("the voice service to store"))?;
        put(db, SERVICE, &value)?;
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
        remove(db, SERVICE)?;
        db.execute("DELETE FROM server_secret WHERE name=?", [KEY])?;
        Ok(())
    }

    fn allowed(db: &Connection, principal: &str, agent: &str, destination: &str) -> Result<bool> {
        Ok(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM voice_consent WHERE principal_id=? AND agent=? AND destination=?)",
            [principal, agent, destination],
            |r| r.get(0),
        )?)
    }

    fn saves(db: &Connection, principal: &str, agent: &str, destination: &str) -> Result<bool> {
        Ok(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM voice_consent WHERE principal_id=? AND agent=? AND destination=? AND saves=1)",
            [principal, agent, destination],
            |r| r.get(0),
        )?)
    }

    fn allow(db: &Connection, given: &Consent<'_>, now: i64) -> Result<()> {
        db.execute(
            "INSERT INTO voice_consent(principal_id,agent,destination,given_at,saves) VALUES(?,?,?,?,?)
             ON CONFLICT(principal_id,agent) DO UPDATE SET
                saves=CASE WHEN destination=excluded.destination THEN max(saves,excluded.saves) ELSE excluded.saves END,
                destination=excluded.destination,given_at=excluded.given_at",
            params![given.principal, given.agent, given.destination, now, given.saves],
        )?;
        Ok(())
    }

    fn withdraw(db: &Connection, principal: &str, agent: &str) -> Result<()> {
        db.execute(
            "DELETE FROM voice_consent WHERE principal_id=? AND agent=?",
            [principal, agent],
        )?;
        Ok(())
    }

    fn chosen(db: &Connection, principal: &str) -> Result<Option<Chosen>> {
        Ok(db
            .query_row(
                "SELECT agent,voice FROM voice_choice WHERE principal_id=?",
                [principal],
                |r| {
                    Ok(Chosen {
                        agent: r.get(0)?,
                        voice: r.get(1)?,
                    })
                },
            )
            .optional()?)
    }

    fn choose(db: &Connection, principal: &str, chosen: &Chosen, now: i64) -> Result<()> {
        db.execute(
            "INSERT INTO voice_choice(principal_id,agent,voice,chosen_at) VALUES(?,?,?,?)
             ON CONFLICT(principal_id) DO UPDATE SET agent=excluded.agent,voice=excluded.voice,chosen_at=excluded.chosen_at",
            params![principal, chosen.agent, chosen.voice, now],
        )?;
        Ok(())
    }

    fn first(db: &Connection) -> Result<Option<String>> {
        settings::value(db, FIRST)
    }

    fn set_first(db: &Connection, agent: Option<&str>) -> Result<()> {
        match agent {
            Some(agent) => put(db, FIRST, agent),
            None => remove(db, FIRST),
        }
    }
}
