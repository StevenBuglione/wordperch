use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_backup_storage_api::{
    Choices, Confirmed, Last, Opened, Place, Problem, Ready, Sent, Set, Shown, Status, Trouble,
};
use wordperch_crypto::aad;
use wordperch_crypto::copies::{RecoveryKey, SetKey};
use wordperch_crypto::tink::Aead;
use wordperch_store::{Error, Result, Sqlite};

use crate::BackupStorage;
use crate::copies::new_id;

const SEALING: Error = Error::Internal("the backup storage's keys could not be sealed");
const LOST: &str = "backups.storage_lost";

fn status(db: &Connection) -> Result<Option<Status>> {
    let read = |row: &Row<'_>| {
        let copy: Option<String> = row.get("copy_id")?;
        let problem: Option<String> = row.get("failure")?;
        let since: Option<i64> = row.get("failed_since")?;
        Ok(Status {
            address: row.get("address")?,
            bucket: row.get("bucket")?,
            region: row.get("region")?,
            key_id: row.get("key_id")?,
            on: row.get("is_on")?,
            unconfirmed: row.get("is_new")?,
            last: copy
                .map(|copy| {
                    Ok::<_, rusqlite::Error>(Last {
                        number: row.get("sent_number")?,
                        copy,
                        name: row.get("name")?,
                        made_at: row.get("made_at")?,
                        sent_at: row.get("sent_at")?,
                        bytes: u64::try_from(row.get::<_, i64>("bytes")?).unwrap_or(0),
                    })
                })
                .transpose()?,
            gone_at: row.get("gone_at")?,
            trouble: problem.zip(since).map(|(problem, since)| Trouble {
                problem: Problem::parse(&problem).unwrap_or(Problem::Failed),
                since,
            }),
            tried_at: row.get("tried_at")?,
        })
    };
    Ok(db
        .query_row(
            "SELECT *, set_id IS NOT NULL AS is_on, new_set_id IS NOT NULL AS is_new FROM backup_storage",
            [],
            read,
        )
        .optional()?)
}

fn place(db: &Connection, keys: &Aead) -> Result<Option<Place>> {
    let found: Option<(Place, Vec<u8>)> = db
        .query_row(
            "SELECT address,bucket,region,key_id,secret FROM backup_storage",
            [],
            |row| {
                let place = Place {
                    address: row.get(0)?,
                    bucket: row.get(1)?,
                    region: row.get(2)?,
                    key_id: row.get(3)?,
                    secret: String::new(),
                };
                Ok((place, row.get(4)?))
            },
        )
        .optional()?;
    Ok(found.and_then(|(place, sealed)| {
        let secret = keys.decrypt(&sealed, aad::BACKUP_STORAGE_SECRET).ok()?;
        Some(Place {
            secret: String::from_utf8(secret).ok()?,
            ..place
        })
    }))
}

fn set(keys: &Aead, id: String, sealed: &[u8]) -> Option<Set> {
    let key = zeroize::Zeroizing::new(keys.decrypt(sealed, &aad::backup_storage_set(&id)).ok()?);
    let key = SetKey::from_bytes(&key).ok()?;
    Some(Set { id, key })
}

fn open(db: &Connection, keys: &Aead) -> Result<Ready> {
    let current: Option<(Option<String>, Option<Vec<u8>>)> = db
        .query_row("SELECT set_id,set_key FROM backup_storage", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    let Some((id, sealed)) = current.and_then(|(id, sealed)| id.zip(sealed)) else {
        return Ok(Ready::Off);
    };
    let (Some(place), Some(current)) = (place(db, keys)?, set(keys, id, &sealed)) else {
        return Ok(Ready::Locked);
    };
    let former: Vec<(String, Vec<u8>)> = db
        .prepare("SELECT set_id,set_key FROM backup_storage_former ORDER BY since,set_id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Ready::On(Box::new(Opened {
        place,
        set: current,
        former: former
            .into_iter()
            .filter_map(|(id, sealed)| set(keys, id, &sealed))
            .collect(),
    })))
}

fn overwriting<T>(db: &Connection, work: impl FnOnce() -> Result<T>) -> Result<T> {
    db.query_row("PRAGMA secure_delete=ON", [], |_| Ok(()))?;
    let done = work();
    db.query_row("PRAGMA secure_delete=OFF", [], |_| Ok(()))?;
    done
}

fn offer(db: &Connection, keys: &Aead) -> Result<Shown> {
    let recovery = RecoveryKey::generate().map_err(|_| SEALING)?;
    let id = new_id().ok_or(SEALING)?;
    let key = SetKey::new(&recovery, &id).map_err(|_| SEALING)?;
    let key = keys
        .encrypt(key.as_bytes(), &aad::backup_storage_set(&id))
        .map_err(|_| SEALING)?;
    let end = keys
        .encrypt(recovery.end().as_bytes(), aad::BACKUP_STORAGE_END)
        .map_err(|_| SEALING)?;
    db.execute(
        "UPDATE backup_storage SET new_set_id=?,new_set_key=?,new_end=?",
        params![id, key, end],
    )?;
    Ok(Shown(recovery))
}

fn restored(db: &Connection) -> Result<bool> {
    let lost = status(db)?.is_none();
    if lost {
        db.execute(
            "INSERT INTO server_setting(name,value) VALUES(?,'yes') ON CONFLICT(name) DO NOTHING",
            [LOST],
        )?;
    } else {
        db.execute("DELETE FROM server_setting WHERE name=?", [LOST])?;
    }
    Ok(lost)
}

fn lost(db: &Connection) -> Result<bool> {
    let query = "SELECT EXISTS(SELECT 1 FROM server_setting WHERE name=?) AND NOT EXISTS(SELECT 1 FROM backup_storage)";
    Ok(db.query_row(query, [LOST], |row| row.get(0))?)
}

fn enter(db: &Connection, keys: &Aead, place: &Place) -> Result<Option<Shown>> {
    let before = status(db)?;
    db.execute("DELETE FROM server_setting WHERE name=?", [LOST])?;
    let secret = keys
        .encrypt(place.secret.as_bytes(), aad::BACKUP_STORAGE_SECRET)
        .map_err(|_| SEALING)?;
    db.execute(
        "INSERT INTO backup_storage(singleton,address,bucket,region,key_id,secret) VALUES(1,?,?,?,?,?)
         ON CONFLICT(singleton) DO UPDATE SET address=excluded.address,bucket=excluded.bucket,region=excluded.region,
             key_id=excluded.key_id,secret=excluded.secret,failure=NULL,failed_since=NULL,tried_at=NULL",
        params![place.address, place.bucket, place.region, place.key_id, secret],
    )?;
    let elsewhere = before
        .as_ref()
        .is_some_and(|before| before.address != place.address || before.bucket != place.bucket);
    if elsewhere {
        db.execute(
            "UPDATE backup_storage SET sent_number=NULL,copy_id=NULL,name=NULL,made_at=NULL,sent_at=NULL,bytes=NULL,gone_at=NULL",
            [],
        )?;
        db.execute("DELETE FROM backup_storage_former", [])?;
    }
    if before.is_some_and(|before| before.on) {
        return Ok(None);
    }
    offer(db, keys).map(Some)
}

fn renew(db: &Connection, keys: &Aead) -> Result<Option<Shown>> {
    match status(db)? {
        Some(_) => offer(db, keys).map(Some),
        None => Ok(None),
    }
}

fn confirm(db: &Connection, keys: &Aead, typed: &str, now: i64) -> Result<Confirmed> {
    let end: Option<Vec<u8>> = db
        .query_row("SELECT new_end FROM backup_storage", [], |row| row.get(0))
        .optional()?
        .flatten();
    let Some(end) = end else {
        return Ok(Confirmed::NothingToConfirm);
    };
    let end = keys.decrypt(&end, aad::BACKUP_STORAGE_END).map_err(|_| SEALING)?;
    if !wordperch_crypto::copies::same_end(&end, typed) {
        return Ok(Confirmed::Mistyped);
    }
    db.execute(
        "INSERT INTO backup_storage_former(set_id,set_key,since)
         SELECT set_id,set_key,? FROM backup_storage WHERE set_id IS NOT NULL",
        [now],
    )?;
    db.execute(
        "UPDATE backup_storage SET set_id=new_set_id,set_key=new_set_key,new_set_id=NULL,new_set_key=NULL,new_end=NULL,
             sent_number=NULL,copy_id=NULL,name=NULL,made_at=NULL,sent_at=NULL,bytes=NULL,gone_at=NULL,failure=NULL,
             failed_since=NULL,tried_at=NULL",
        [],
    )?;
    Ok(Confirmed::Done)
}

fn forget(db: &Connection) -> Result<()> {
    db.execute("DELETE FROM backup_storage", [])?;
    db.execute("DELETE FROM backup_storage_former", [])?;
    Ok(())
}

fn begin(db: &Connection, set: &str, now: i64) -> Result<Option<i64>> {
    Ok(db
        .query_row(
            "UPDATE backup_storage SET number=number+1,tried_at=? WHERE set_id=? RETURNING number",
            params![now, set],
            |row| row.get(0),
        )
        .optional()?)
}

fn sent(db: &Connection, set: &str, copy: &Sent) -> Result<bool> {
    let last = &copy.last;
    let bytes = i64::try_from(last.bytes).unwrap_or(i64::MAX);
    let gone = copy.earlier_gone.then_some(last.sent_at);
    let saved = db.execute(
        "UPDATE backup_storage SET sent_number=?,copy_id=?,name=?,made_at=?,sent_at=?,bytes=?,
             gone_at=coalesce(?,gone_at),failure=NULL,failed_since=NULL WHERE set_id=?",
        params![
            last.number,
            last.copy,
            last.name,
            last.made_at,
            last.sent_at,
            bytes,
            gone,
            set
        ],
    )?;
    Ok(saved == 1)
}

fn failed(db: &Connection, problem: Problem, now: i64) -> Result<()> {
    db.execute(
        "UPDATE backup_storage SET failure=?1,failed_since=coalesce(failed_since,?2),tried_at=?2",
        params![problem.name(), now],
    )?;
    Ok(())
}

impl Choices<Sqlite> for BackupStorage {
    #[inline]
    fn restored(db: &Connection) -> Result<bool> {
        restored(db)
    }

    #[inline]
    fn lost(db: &Connection) -> Result<bool> {
        lost(db)
    }

    #[inline]
    fn status(db: &Connection) -> Result<Option<Status>> {
        status(db)
    }

    #[inline]
    fn place(db: &Connection, keys: &Aead) -> Result<Option<Place>> {
        place(db, keys)
    }

    #[inline]
    fn open(db: &Connection, keys: &Aead) -> Result<Ready> {
        open(db, keys)
    }

    #[inline]
    fn enter(db: &Connection, keys: &Aead, place: &Place) -> Result<Option<Shown>> {
        overwriting(db, || enter(db, keys, place))
    }

    #[inline]
    fn renew(db: &Connection, keys: &Aead) -> Result<Option<Shown>> {
        overwriting(db, || renew(db, keys))
    }

    #[inline]
    fn confirm(db: &Connection, keys: &Aead, end: &str, now: i64) -> Result<Confirmed> {
        overwriting(db, || confirm(db, keys, end, now))
    }

    #[inline]
    fn forget(db: &Connection) -> Result<()> {
        overwriting(db, || forget(db))
    }

    #[inline]
    fn begin(db: &Connection, set: &str, now: i64) -> Result<Option<i64>> {
        begin(db, set, now)
    }

    #[inline]
    fn sent(db: &Connection, set: &str, copy: &Sent) -> Result<bool> {
        sent(db, set, copy)
    }

    #[inline]
    fn failed(db: &Connection, problem: Problem, now: i64) -> Result<()> {
        failed(db, problem, now)
    }

    #[inline]
    fn emptied(db: &Connection, former: &str) -> Result<()> {
        overwriting(db, || {
            db.execute("DELETE FROM backup_storage_former WHERE set_id=?", [former])?;
            Ok(())
        })
    }
}
