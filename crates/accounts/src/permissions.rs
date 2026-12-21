mod service;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::Value;
use wordperch_store::CachedReads as _;

use crate::Result;
pub use wordperch_accounts_api::permissions::{ReaderPermissions, Stored, provider_id};

pub fn read(db: &Connection, principal: &str) -> Result<ReaderPermissions> {
    let row = db
        .query_row_cached(
            "SELECT libraries,download,upload,metadata,intelligence,daily_requests,monthly_requests FROM reader_permission WHERE principal_id=?",
            [principal],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, i64>(1)? == 1,
                    row.get::<_, i64>(2)? == 1,
                    row.get::<_, i64>(3)? == 1,
                    row.get::<_, i64>(4)? == 1,
                    row.get::<_, Option<i64>>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                ))
            },
        )
        .optional()?;
    let Some((libraries, download, upload, metadata, intelligence, daily_requests, monthly_requests)) = row else {
        return Ok(ReaderPermissions::default());
    };
    let libraries = libraries
        .map(|text| -> Result<Vec<Value>> {
            let ids: Vec<Value> = serde_json::from_str(&text).map_err(|_| crate::Error::Internal("ID expected"))?;
            ids.iter()
                .map(|id| match id {
                    Value::String(s) => Ok(provider_id(s)),
                    Value::Number(n) => Ok(provider_id(&n.to_string())),
                    Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => {
                        Err(crate::Error::Internal("ID expected"))
                    }
                })
                .collect()
        })
        .transpose()?;
    Ok(ReaderPermissions {
        libraries,
        download,
        upload,
        metadata,
        intelligence,
        daily_requests,
        monthly_requests,
    })
}

const MAX_LIBRARY_ID: usize = 256 + 19;
const MAX_REQUESTS: i64 = 100_000;

pub fn library_ids(text: &str) -> Result<Vec<String>> {
    let ids: Vec<Value> = serde_json::from_str(text).map_err(|_| crate::Error::Internal("ID expected"))?;
    ids.iter()
        .map(|id| match id {
            Value::Array(_) | Value::Object(_) => Err(crate::Error::Internal("ID expected")),
            Value::Null => Ok("null".to_owned()),
            other @ (Value::Bool(_) | Value::Number(_) | Value::String(_)) => {
                Ok(crate::identity::primitive_content(other).unwrap_or_default())
            }
        })
        .collect()
}

pub fn library_json(ids: &[String]) -> String {
    Value::Array(ids.iter().map(|id| provider_id(id)).collect()).to_string()
}

pub fn read_stored(db: &Connection, principal: &str) -> Result<Stored> {
    let row = db
        .query_row_cached(
            "SELECT libraries,download,upload,metadata,intelligence,daily_requests,monthly_requests FROM reader_permission WHERE principal_id=?",
            [principal],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, i64>(1)? == 1,
                    row.get::<_, i64>(2)? == 1,
                    row.get::<_, i64>(3)? == 1,
                    row.get::<_, i64>(4)? == 1,
                    row.get::<_, Option<i64>>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                ))
            },
        )
        .optional()?;
    let Some((libraries, download, upload, metadata, intelligence, daily_requests, monthly_requests)) = row else {
        return Ok(Stored::default());
    };
    Ok(Stored {
        libraries: libraries.as_deref().map(library_ids).transpose()?,
        download,
        upload,
        metadata,
        intelligence,
        daily_requests,
        monthly_requests,
    })
}

pub fn set_by(db: &Connection, principal: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT set_by FROM reader_permission WHERE principal_id=?",
            [principal],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
}

pub fn write(db: &Connection, principal: &str, permissions: &Stored, now: i64, set_by: &str) -> Result<()> {
    let libraries = permissions.libraries.as_ref().map(|l| {
        let mut ids: Vec<String> = Vec::new();
        for id in l {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        ids.sort_by(|a, b| crate::identity::utf16_order(a, b));
        ids
    });
    let valid_ids = libraries.as_ref().is_none_or(|l| {
        l.len() <= 1000
            && l.iter().all(|id| {
                !id.is_empty()
                    && wordperch_core::utf16::utf16_len(id) <= MAX_LIBRARY_ID
                    && !id.chars().any(wordperch_core::utf16::is_iso_control)
            })
    });
    let limit = |v: Option<i64>| v.is_none_or(|v| (1..=MAX_REQUESTS).contains(&v));
    let limits_valid = limit(permissions.daily_requests)
        && limit(permissions.monthly_requests)
        && match (permissions.daily_requests, permissions.monthly_requests) {
            (Some(d), Some(m)) => d <= m,
            _ => true,
        };
    if !valid_ids || !limits_valid {
        return Err(crate::Error::Internal("invalid_permissions"));
    }
    db.execute(
        "INSERT INTO reader_permission(principal_id,libraries,download,upload,metadata,intelligence,updated_at,daily_requests,monthly_requests,set_by)
         VALUES(?,?,?,?,?,?,?,?,?,?)
         ON CONFLICT(principal_id) DO UPDATE SET libraries=excluded.libraries,download=excluded.download,upload=excluded.upload,
             metadata=excluded.metadata,intelligence=excluded.intelligence,updated_at=excluded.updated_at,
             daily_requests=excluded.daily_requests,monthly_requests=excluded.monthly_requests,set_by=excluded.set_by",
        params![
            principal,
            libraries.as_deref().map(library_json),
            i64::from(permissions.download),
            i64::from(permissions.upload),
            i64::from(permissions.metadata),
            i64::from(permissions.intelligence),
            now,
            permissions.daily_requests,
            permissions.monthly_requests,
            set_by
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_written_as_numbers_or_strings() {
        assert_eq!(provider_id("12"), Value::from(12));
        assert_eq!(provider_id("0"), Value::from(0));
        assert_eq!(provider_id("012"), Value::from("012"));
        assert_eq!(provider_id("1234567890"), Value::from("1234567890"));
        assert_eq!(provider_id("Fiction"), Value::from("Fiction"));
    }
}
