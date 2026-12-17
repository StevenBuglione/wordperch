//! What the owner lets each reader do (Kotlin `auth/ReaderPermissions.kt`).

use rusqlite::{Connection, OptionalExtension as _};
use serde::Serialize;
use serde_json::Value;

use crate::Result;

/// A reader's permissions, serialized in Kotlin's field order with every field present.
#[expect(clippy::struct_excessive_bools, reason = "the wire format's own fields")]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderPermissions {
    /// Kavita library IDs, or `None` for all of them. Written as Kotlin's `ProviderIdSerializer` writes them.
    pub libraries: Option<Vec<Value>>,
    pub download: bool,
    pub upload: bool,
    pub metadata: bool,
    pub intelligence: bool,
    pub daily_requests: Option<i64>,
    pub monthly_requests: Option<i64>,
}

impl Default for ReaderPermissions {
    fn default() -> Self {
        Self {
            libraries: None,
            download: true,
            upload: true,
            metadata: true,
            intelligence: true,
            daily_requests: None,
            monthly_requests: None,
        }
    }
}

/// A library's own ID in JSON: a plain number up to nine digits as a number, anything else as a string.
pub fn provider_id(id: &str) -> Value {
    let number = id == "0"
        || (id.len() <= 9
            && id.starts_with(|c: char| ('1'..='9').contains(&c))
            && id.bytes().all(|b| b.is_ascii_digit()));
    match id.parse::<i64>() {
        Ok(value) if number => Value::from(value),
        _ => Value::from(id),
    }
}

/// The permissions stored for `principal`, or everything allowed when the owner never narrowed them.
pub fn read(db: &Connection, principal: &str) -> Result<ReaderPermissions> {
    let row = db
        .query_row(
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
                    _ => Err(crate::Error::Internal("ID expected")),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_follow_kotlin() {
        assert_eq!(provider_id("12"), Value::from(12));
        assert_eq!(provider_id("0"), Value::from(0));
        assert_eq!(provider_id("012"), Value::from("012"));
        assert_eq!(provider_id("1234567890"), Value::from("1234567890"));
        assert_eq!(provider_id("Fiction"), Value::from("Fiction"));
    }
}
