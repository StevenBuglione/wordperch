use rusqlite::{Connection, OptionalExtension as _, Result, params};
use wordperch_sources_api::source::Introduction;
use wordperch_store::CachedReads as _;

pub(crate) fn agree(db: &Connection, source: &str, asks: &[String]) -> Result<()> {
    db.execute(
        "INSERT INTO source_agreement(source, asks) VALUES(?,?) ON CONFLICT DO UPDATE SET asks=excluded.asks",
        params![source, serde_json::json!(asks).to_string()],
    )?;
    Ok(())
}

pub(crate) fn agree_at_first(db: &Connection, source: &str, asks: &[String]) -> Result<()> {
    db.execute(
        "INSERT INTO source_agreement(source, asks) VALUES(?,?) ON CONFLICT DO NOTHING",
        params![source, serde_json::json!(asks).to_string()],
    )?;
    Ok(())
}

pub(crate) fn withdraw(db: &Connection, source: &str) -> Result<()> {
    db.execute("DELETE FROM source_agreement WHERE source=?", [source])?;
    Ok(())
}

pub(crate) fn covers(db: &Connection, source: &str, asks: &[String]) -> Result<bool> {
    let agreed: Option<String> = db
        .query_row_cached("SELECT asks FROM source_agreement WHERE source=?", [source], |r| {
            r.get(0)
        })
        .optional()?;
    let agreed: Option<Vec<String>> = agreed.and_then(|agreed| serde_json::from_str(&agreed).ok());
    Ok(agreed.is_some_and(|agreed| asks.iter().all(|asked| agreed.contains(asked))))
}

pub(crate) fn allowed(db: &Connection, sources: &[&Introduction]) -> Result<Vec<String>> {
    let mut allowed = Vec::new();
    for source in sources {
        let on = db
            .query_row_cached("SELECT enabled FROM source_state WHERE source=?", [&source.id], |r| {
                r.get::<_, bool>(0)
            })
            .optional()?;
        if on == Some(true) && covers(db, &source.id, &source.asks)? {
            allowed.push(source.id.clone());
        }
    }
    Ok(allowed)
}
