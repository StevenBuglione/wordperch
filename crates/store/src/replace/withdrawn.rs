use rusqlite::{Connection, Transaction, params};

const RECORDED: &str = "key-withdrawn:";

pub(super) struct Withdrawn {
    id: String,
    at: i64,
}

pub(super) fn known(from: &Connection) -> rusqlite::Result<Vec<Withdrawn>> {
    from.prepare(
        "SELECT id,revoked_at FROM api_key WHERE revoked_at IS NOT NULL
         UNION ALL SELECT id,revoked_at FROM reading_app_password WHERE revoked_at IS NOT NULL
         UNION ALL SELECT substr(action,length(?1)+1),occurred_at FROM installation_audit
           WHERE substr(action,1,length(?1))=?1",
    )?
    .query_map([RECORDED], |row| {
        Ok(Withdrawn {
            id: row.get(0)?,
            at: row.get(1)?,
        })
    })?
    .collect()
}

pub(super) fn keep(to: &Transaction<'_>, withdrawn: &[Withdrawn]) -> rusqlite::Result<()> {
    let mut key = to.prepare("UPDATE api_key SET revoked_at=COALESCE(revoked_at,?) WHERE id=?")?;
    let mut password = to.prepare("UPDATE reading_app_password SET revoked_at=COALESCE(revoked_at,?) WHERE id=?")?;
    let mut record = to.prepare(
        "INSERT INTO installation_audit(action,occurred_at) SELECT ?1,?2
         WHERE NOT EXISTS(SELECT 1 FROM installation_audit WHERE action=?1)",
    )?;
    for Withdrawn { id, at } in withdrawn {
        let held = key.execute(params![at, id])? + password.execute(params![at, id])?;
        if held == 0 {
            record.execute(params![format!("{RECORDED}{id}"), at])?;
        }
    }
    Ok(())
}
