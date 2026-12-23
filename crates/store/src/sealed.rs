use rusqlite::Connection;

use crate::StoreError;

const SEALED: [(&str, &str, &str); 9] = [
    ("reader_vault_key", "wrapped_key", "TRUE"),
    ("reader_credential", "ciphertext", "TRUE"),
    ("library_reader", "key_ciphertext", "key_in_vault=0"),
    ("library_member", "owner_link", "length(owner_link)>0"),
    ("oidc_sign_in", "refresh_ciphertext", "refresh_ciphertext IS NOT NULL"),
    ("server_secret", "ciphertext", "TRUE"),
    ("automation", "secret", "secret IS NOT NULL"),
    ("telemetry_collector", "sealed_key", "sealed_key IS NOT NULL"),
    ("server_setting", "value", "name='push.vapid.private'"),
];

pub fn sealed_columns() -> impl Iterator<Item = (&'static str, &'static str)> {
    SEALED.iter().map(|(table, column, _)| (*table, *column))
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
