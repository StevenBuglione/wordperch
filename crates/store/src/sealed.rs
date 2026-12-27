use std::collections::BTreeMap;

use rusqlite::Connection;

use crate::StoreError;

const SEALED: [(&str, &str, &str); 15] = [
    ("reader_vault_key", "wrapped_key", "TRUE"),
    ("reader_vault_key_before", "wrapped_key", "TRUE"),
    ("reader_credential", "ciphertext", "TRUE"),
    ("library_reader", "key_ciphertext", "key_in_vault=0"),
    ("library_member", "owner_link", "length(owner_link)>0"),
    ("oidc_sign_in", "refresh_ciphertext", "refresh_ciphertext IS NOT NULL"),
    ("server_secret", "ciphertext", "TRUE"),
    ("automation", "secret", "secret IS NOT NULL"),
    ("telemetry_collector", "sealed_key", "sealed_key IS NOT NULL"),
    ("server_setting", "value", "name='push.vapid.private'"),
    ("backup_storage", "secret", "TRUE"),
    ("backup_storage", "set_key", "set_key IS NOT NULL"),
    ("backup_storage", "new_set_key", "new_set_key IS NOT NULL"),
    ("backup_storage", "new_end", "new_end IS NOT NULL"),
    ("backup_storage_former", "set_key", "TRUE"),
];

pub fn sealed_columns() -> impl Iterator<Item = (&'static str, &'static str)> {
    SEALED.iter().map(|(table, column, _)| (*table, *column))
}

const LOCK: i64 = 5;

pub fn every_lock_opens(db: &Connection, opens: impl Fn(&[u8]) -> bool) -> Result<bool, StoreError> {
    let secrets: Vec<Vec<u8>> = db
        .prepare("SELECT DISTINCT substr(ciphertext,1,?1) FROM server_secret")?
        .query_map([LOCK], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut readers: BTreeMap<String, bool> = BTreeMap::new();
    let mut statement = db.prepare(
        "SELECT principal_id, substr(wrapped_key,1,?1) FROM reader_vault_key
         UNION SELECT principal_id, substr(wrapped_key,1,?1) FROM reader_vault_key_before",
    )?;
    let kept = statement.query_map([LOCK], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?)))?;
    for key in kept {
        let (reader, lock) = key?;
        *readers.entry(reader).or_default() |= opens(&lock);
    }
    Ok(secrets.iter().all(|lock| opens(lock)) && readers.values().all(|one_opens| *one_opens))
}

pub fn holds_sealed_data(db: &Connection) -> Result<bool, StoreError> {
    for (table, _, filled) in SEALED {
        let found = db.query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE {filled})"),
            [],
            |row| row.get(0),
        )?;
        if found {
            return Ok(true);
        }
    }
    Ok(false)
}
