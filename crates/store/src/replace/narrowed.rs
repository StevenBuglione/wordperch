use rusqlite::types::Value;
use rusqlite::{Connection, Statement, Transaction, params_from_iter};

pub(super) struct Permissions {
    readers: Vec<Vec<Value>>,
    groups: Vec<Vec<Value>>,
}

pub(super) fn known(from: &Connection) -> rusqlite::Result<Permissions> {
    Ok(Permissions {
        readers: rows(from.prepare(
            "SELECT principal_id,libraries,download,upload,metadata,intelligence,updated_at,daily_requests,
               monthly_requests,set_by FROM reader_permission",
        )?)?,
        groups: rows(from.prepare(
            "SELECT group_name,libraries,download,upload,metadata,intelligence,updated_at FROM oidc_group_permission",
        )?)?,
    })
}

fn rows(mut query: Statement<'_>) -> rusqlite::Result<Vec<Vec<Value>>> {
    let width = query.column_count();
    query
        .query_map([], |row| (0..width).map(|at| row.get(at)).collect())?
        .collect()
}

pub(super) fn keep(to: &Transaction<'_>, today: Permissions) -> rusqlite::Result<()> {
    readers(to, today.readers)?;
    groups(to, today.groups)
}

fn readers(to: &Transaction<'_>, today: Vec<Vec<Value>>) -> rusqlite::Result<()> {
    let mut narrow = to.prepare(
        "INSERT INTO reader_permission AS held(principal_id,libraries,download,upload,metadata,intelligence,updated_at,
           daily_requests,monthly_requests,set_by)
         SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10 WHERE EXISTS(SELECT 1 FROM library_reader WHERE id=?1)
         ON CONFLICT(principal_id) DO UPDATE SET
           libraries=CASE WHEN excluded.libraries IS NULL THEN held.libraries
             WHEN held.libraries IS NULL THEN excluded.libraries
             ELSE (SELECT json_group_array(value) FROM json_each(held.libraries)
               WHERE value IN (SELECT value FROM json_each(excluded.libraries))) END,
           download=min(held.download,excluded.download),upload=min(held.upload,excluded.upload),
           metadata=min(held.metadata,excluded.metadata),intelligence=min(held.intelligence,excluded.intelligence),
           daily_requests=COALESCE(min(held.daily_requests,excluded.daily_requests),held.daily_requests,
             excluded.daily_requests),
           monthly_requests=COALESCE(min(held.monthly_requests,excluded.monthly_requests),held.monthly_requests,
             excluded.monthly_requests),
           updated_at=excluded.updated_at,
           set_by=CASE WHEN 'owner' IN (held.set_by,excluded.set_by) THEN 'owner' ELSE 'groups' END
         WHERE excluded.updated_at<>held.updated_at",
    )?;
    for row in today {
        narrow.execute(params_from_iter(row))?;
    }
    to.execute(
        "UPDATE reader_permission SET daily_requests=monthly_requests WHERE daily_requests>monthly_requests",
        [],
    )?;
    Ok(())
}

fn groups(to: &Transaction<'_>, today: Vec<Vec<Value>>) -> rusqlite::Result<()> {
    let saved: Value = to.query_row("SELECT max(updated_at) FROM oidc_group_permission", [], |row| {
        row.get(0)
    })?;
    if today.iter().all(|row| row.last() == Some(&saved)) {
        return Ok(());
    }
    let mut narrow = to.prepare(
        "INSERT INTO oidc_group_permission AS held(group_name,libraries,download,upload,metadata,intelligence,updated_at)
         VALUES(?,?,?,?,?,?,?)
         ON CONFLICT(group_name) DO UPDATE SET
           libraries=CASE WHEN excluded.libraries IS NULL THEN held.libraries
             WHEN held.libraries IS NULL THEN excluded.libraries
             ELSE (SELECT json_group_array(value) FROM json_each(held.libraries)
               WHERE value IN (SELECT value FROM json_each(excluded.libraries))) END,
           download=min(held.download,excluded.download),upload=min(held.upload,excluded.upload),
           metadata=min(held.metadata,excluded.metadata),intelligence=min(held.intelligence,excluded.intelligence),
           updated_at=excluded.updated_at",
    )?;
    for row in today {
        narrow.execute(params_from_iter(row))?;
    }
    to.execute("DELETE FROM oidc_group_permission WHERE updated_at=?", [saved])?;
    Ok(())
}
