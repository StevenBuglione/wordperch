use super::{Aead, Connection, Error, Linked, Result, Transaction, params, vault};
use rusqlite::OptionalExtension as _;
use wordperch_accounts_api::upstream::{Binding, Member};
use wordperch_store::CachedReads as _;

pub(super) fn slot(connection: &str) -> vault::CredentialSlot<'_> {
    if connection.starts_with("member-") {
        vault::CredentialSlot {
            provider: connection,
            ..vault::KAVITA
        }
    } else {
        vault::KAVITA
    }
}

pub(crate) fn linked_sources(db: &Connection, principal: &str, now: i64) -> Result<Vec<String>> {
    let mut stmt=db.prepare_cached("SELECT m.connection_id FROM library_member m
        JOIN library_member_account a ON a.connection_id=m.connection_id
        JOIN reader_credential c ON c.principal_id=a.reader_id AND c.provider=m.connection_id AND c.kind='library'
        WHERE m.enabled=1 AND m.reader_accounts=1 AND a.reader_id=? AND c.state='linked' AND (c.expires_at IS NULL OR c.expires_at>?) ORDER BY m.position")?;
    Ok(stmt
        .query_map(params![principal, now], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn scheduled(db: &Connection, reader: &str, source: &str) -> Result<Option<Linked>> {
    Ok(db
        .query_row_cached(
            "SELECT a.upstream_id,a.account_name,a.upstream_created,c.ciphertext FROM library_member_account a
        JOIN library_member m ON m.connection_id=a.connection_id
        JOIN reader_credential c ON c.principal_id=a.reader_id AND c.kind='library' AND c.provider=m.connection_id
        WHERE m.enabled=1 AND m.reader_accounts=1 AND a.reader_id=? AND a.connection_id=? AND c.state='linked'
        AND (c.expires_at IS NULL OR c.expires_at>?)",
            params![reader, source, wordperch_store::now()],
            |r| {
                Ok(Linked {
                    id: reader.to_owned(),
                    upstream_id: r.get(0)?,
                    name: r.get(1)?,
                    created: r.get(2)?,
                    fence: r.get(3)?,
                    in_vault: true,
                })
            },
        )
        .optional()?)
}

pub(super) fn reject(tx: &Transaction<'_>, source: &str, linked: &Linked, now: i64) -> Result<()> {
    if super::still_current(tx, linked, source)? {
        vault::needs_relink(tx, &linked.id, slot(source), now)?;
    }
    Ok(())
}

pub(super) fn list(db: &Connection, principal: &str) -> Result<Vec<Member>> {
    let mut stmt = db.prepare_cached(
        "SELECT m.key,m.name, CASE WHEN a.reader_id IS NULL OR c.handle IS NULL THEN 'not_linked'
        WHEN c.state='linked' AND (c.expires_at IS NULL OR c.expires_at>?) THEN 'linked' ELSE 'needs_relink' END,
        a.account_name,a.linked_at FROM library_member m
        LEFT JOIN library_member_account a ON a.connection_id=m.connection_id AND a.reader_id=?
        LEFT JOIN reader_credential c ON c.principal_id=a.reader_id AND c.kind='library' AND c.provider=m.connection_id
        WHERE m.enabled=1 AND m.reader_accounts=1 ORDER BY m.position",
    )?;
    Ok(stmt
        .query_map(params![wordperch_store::now(), principal], |r| {
            Ok(Member {
                id: r.get(0)?,
                name: r.get(1)?,
                state: r.get(2)?,
                account: r.get(3)?,
                linked_at: r.get(4)?,
                credential: "API key",
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn bind(tx: &Transaction<'_>, aead: &Aead, principal: &str, link: &Binding<'_>, now: i64) -> Result<()> {
    let source = link.source;
    if !source.starts_with("member-") || !crate::local::enrolled(tx, principal)? {
        return Err(Error::Failure("library_not_found"));
    }
    let wrote=tx.execute("INSERT INTO library_member_account(reader_id,connection_id,upstream_id,account_name,linked_at,upstream_created)
        SELECT ?,connection_id,?,?,?,? FROM library_member WHERE connection_id=? AND enabled=1 AND reader_accounts=1
        ON CONFLICT(reader_id,connection_id) DO UPDATE SET upstream_id=excluded.upstream_id,account_name=excluded.account_name,
        linked_at=excluded.linked_at,upstream_created=excluded.upstream_created",params![principal,link.upstream,link.name,now,link.created,source])?;
    if wrote != 1 {
        return Err(Error::Failure("library_not_found"));
    }
    vault::link_labelled(
        tx,
        aead,
        principal,
        vault::Entry {
            slot: slot(source),
            secret: link.secret,
            label: link.label,
        },
        now,
    )?;
    Ok(())
}

pub(super) fn allowed(db: &Connection, principal: &str, connection: &str, sections: &[String]) -> Result<Vec<String>> {
    let Some(key) = connection.strip_prefix("member-") else {
        return super::allowed_sections(db, principal, sections);
    };
    let permissions = crate::permissions::read_stored(db, principal)?;
    Ok(sections
        .iter()
        .filter(|id| {
            permissions
                .libraries
                .as_ref()
                .is_none_or(|allowed| allowed.contains(&format!("@{key}/{id}")))
        })
        .cloned()
        .collect())
}
