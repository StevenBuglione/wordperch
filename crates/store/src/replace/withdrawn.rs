use rusqlite::{Connection, OptionalExtension as _, Statement, Transaction, params};

pub const KEY_WITHDRAWN: &str = "key-withdrawn:";
pub const PASSKEY_REMOVED: &str = "passkey-removed:";
const AGENT_READ_ONLY: &str = "agent-read-only:";

struct Record {
    id: String,
    at: i64,
}

pub(super) struct Withdrawn {
    keys: Vec<Record>,
    read_only: Vec<Record>,
    passkeys: Vec<Record>,
    passkeys_known: bool,
    pub(super) complete: bool,
}

pub(super) fn known(from: &Connection) -> Withdrawn {
    let keys = [
        records(
            from.prepare("SELECT id,revoked_at,?1 FROM api_key WHERE revoked_at IS NOT NULL"),
            "",
        ),
        records(
            from.prepare("SELECT id,revoked_at,?1 FROM reading_app_password WHERE revoked_at IS NOT NULL"),
            "",
        ),
        records(
            from.prepare(
                "SELECT substr(action,length(?1)+1),occurred_at FROM installation_audit
             WHERE substr(action,1,length(?1))=?1",
            ),
            KEY_WITHDRAWN,
        ),
    ];
    let read_only = [
        records(
            from.prepare("SELECT id,unixepoch(),?1 FROM api_key WHERE kind='agent' AND allow_changes=0"),
            "",
        ),
        records(
            from.prepare(
                "SELECT substr(action,length(?1)+1),occurred_at FROM installation_audit
             WHERE substr(action,1,length(?1))=?1 AND substr(action,length(?1)+1) NOT IN (SELECT id FROM api_key)",
            ),
            AGENT_READ_ONLY,
        ),
    ];
    let passkeys = records(
        from.prepare(
            "SELECT substr(action,length(?1)+1),occurred_at FROM installation_audit
         WHERE substr(action,1,length(?1))=?1
           AND substr(action,length(?1)+1) NOT IN (SELECT lower(hex(credential_id)) FROM reader_passkey)",
        ),
        PASSKEY_REMOVED,
    );
    let passkeys_known = passkeys.is_ok();
    Withdrawn {
        complete: passkeys_known && keys.iter().chain(&read_only).all(Result::is_ok),
        keys: keys.into_iter().flatten().flatten().collect(),
        read_only: read_only.into_iter().flatten().flatten().collect(),
        passkeys: passkeys.unwrap_or_default(),
        passkeys_known,
    }
}

fn records(query: rusqlite::Result<Statement<'_>>, prefix: &str) -> rusqlite::Result<Vec<Record>> {
    query?
        .query_map([prefix], |row| {
            Ok(Record {
                id: row.get(0)?,
                at: row.get(1)?,
            })
        })?
        .collect()
}

impl Withdrawn {
    pub(super) fn passkey_holders(&self, then: &Connection) -> rusqlite::Result<Option<Vec<String>>> {
        if !self.passkeys_known {
            return Ok(None);
        }
        if !super::passwords::has_table(then, "reader_passkey")? {
            return Ok(Some(Vec::new()));
        }
        let mut holder = then.prepare(
            "SELECT r.name FROM reader_passkey p JOIN library_reader r ON r.id=p.principal_id
             WHERE lower(hex(p.credential_id))=?",
        )?;
        let mut names = Vec::new();
        for Record { id, .. } in &self.passkeys {
            names.extend(holder.query_row([id], |row| row.get::<_, String>(0)).optional()?);
        }
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        Ok(Some(names))
    }

    pub(super) fn keep(&self, to: &Transaction<'_>) -> rusqlite::Result<()> {
        let mut key = to.prepare("UPDATE api_key SET revoked_at=COALESCE(revoked_at,?) WHERE id=?")?;
        let mut password =
            to.prepare("UPDATE reading_app_password SET revoked_at=COALESCE(revoked_at,?) WHERE id=?")?;
        for Record { id, at } in &self.keys {
            if key.execute(params![at, id])? + password.execute(params![at, id])? == 0 {
                remember(to, KEY_WITHDRAWN, id, *at)?;
            }
        }
        let mut token = to.prepare("UPDATE api_key SET allow_changes=0 WHERE kind='agent' AND id=?")?;
        for Record { id, at } in &self.read_only {
            if token.execute([id])? == 0 {
                remember(to, AGENT_READ_ONLY, id, *at)?;
            }
        }
        let mut passkey = to.prepare("DELETE FROM reader_passkey WHERE lower(hex(credential_id))=?")?;
        for Record { id, at } in &self.passkeys {
            passkey.execute([id])?;
            remember(to, PASSKEY_REMOVED, id, *at)?;
        }
        Ok(())
    }
}

fn remember(to: &Transaction<'_>, kind: &str, id: &str, at: i64) -> rusqlite::Result<()> {
    to.execute(
        "INSERT INTO installation_audit(action,occurred_at) SELECT ?1,?2
         WHERE NOT EXISTS(SELECT 1 FROM installation_audit WHERE action=?1)",
        params![format!("{kind}{id}"), at],
    )?;
    Ok(())
}
