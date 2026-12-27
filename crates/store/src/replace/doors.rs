use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

const OPEN: [&str; 3] = ["true", "on", "kept"];
const CLOSED_UNLESS_TURNED_ON: [(&str, &str); 5] = [
    ("sign_in_covers", "false"),
    ("ai.claude_readers", "false"),
    ("ai.reader_opencode", "false"),
    ("ai.codex_voice", "false"),
    ("plugins.developer", "off"),
];
const LENDING: &str = "lending";
const OPERATOR: &str = "ai.codex_operator";
const OPERATORS_VOICE: &str = "ai.codex_voice";

const PROVIDER: [&str; 3] = ["oidc.issuer", "oidc.client_id", "oidc.role_claim"];
const PROVIDERS_NAME: &str = "oidc.name";
const ADMIN_GROUPS: &str = "oidc.admin_groups";
const READER_GROUPS: &str = "oidc.reader_groups";
const PROVIDERS_SECRET: &str = "oidc.client_secret";

pub(super) fn keep_settings_closed(
    from: &Connection,
    to: &Transaction<'_>,
    _: &HashSet<String>,
) -> rusqlite::Result<bool> {
    let complete = from.prepare("SELECT value FROM server_setting").is_ok();
    let today = |name: &str| setting(from, name).ok().flatten();
    for (name, closed) in CLOSED_UNLESS_TURNED_ON {
        let on = today(name).is_some_and(|value| OPEN.contains(&value.as_str()));
        if !on && setting(to, name)?.is_some() {
            put(to, name, closed)?;
        }
    }
    if today(LENDING).as_deref() == Some("false") {
        put(to, LENDING, "false")?;
    }
    if setting(to, OPERATOR)? != today(OPERATOR) {
        drop_setting(to, OPERATOR)?;
        drop_setting(to, OPERATORS_VOICE)?;
    }
    keep_single_sign_on(from, to)?;
    Ok(complete)
}

fn setting(db: &Connection, name: &str) -> rusqlite::Result<Option<String>> {
    db.query_row("SELECT value FROM server_setting WHERE name=?", [name], |row| {
        row.get(0)
    })
    .optional()
}

fn put(to: &Transaction<'_>, name: &str, value: &str) -> rusqlite::Result<()> {
    to.execute(
        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        [name, value],
    )
    .map(drop)
}

fn drop_setting(to: &Transaction<'_>, name: &str) -> rusqlite::Result<()> {
    to.execute("DELETE FROM server_setting WHERE name=?", [name]).map(drop)
}

fn keep_single_sign_on(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<()> {
    if setting(to, PROVIDER[0])?.is_none() {
        return Ok(());
    }
    let today = |name: &str| setting(from, name).ok().flatten();
    let mut same = true;
    for name in PROVIDER {
        same &= setting(to, name)? == today(name);
    }
    if same {
        let (then, now) = (groups(setting(to, ADMIN_GROUPS)?), groups(today(ADMIN_GROUPS)));
        put(to, ADMIN_GROUPS, &written(&shared(&then, &now)))?;
        let (then, now) = (groups(setting(to, READER_GROUPS)?), groups(today(READER_GROUPS)));
        let both = shared(&then, &now);
        let allowed = if now.is_empty() {
            then
        } else if both.is_empty() {
            now
        } else {
            both
        };
        return put(to, READER_GROUPS, &written(&allowed));
    }
    for name in PROVIDER
        .into_iter()
        .chain([PROVIDERS_NAME, ADMIN_GROUPS, READER_GROUPS])
    {
        match today(name) {
            Some(value) if today(PROVIDER[0]).is_some() => put(to, name, &value)?,
            _ => drop_setting(to, name)?,
        }
    }
    to.execute("DELETE FROM server_secret WHERE name=?", [PROVIDERS_SECRET])?;
    let sealed: Option<(Vec<u8>, i64)> = from
        .query_row(
            "SELECT ciphertext,updated_at FROM server_secret WHERE name=?",
            [PROVIDERS_SECRET],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .unwrap_or_default();
    if let Some((sealed, at)) = sealed {
        to.execute(
            "INSERT INTO server_secret(name,ciphertext,updated_at) VALUES(?,?,?)",
            params![PROVIDERS_SECRET, sealed, at],
        )?;
    }
    Ok(())
}

fn groups(written: Option<String>) -> Vec<String> {
    written
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn written(groups: &[String]) -> String {
    serde_json::json!(groups).to_string()
}

fn shared(then: &[String], now: &[String]) -> Vec<String> {
    then.iter().filter(|group| now.contains(group)).cloned().collect()
}

pub(super) fn keep_accounts_unlinked(
    from: &Connection,
    to: &Transaction<'_>,
    known: &HashSet<String>,
) -> rusqlite::Result<bool> {
    let mut complete = true;
    for (issuer, subject, reader) in linked(to)? {
        if !known.contains(&reader) {
            continue;
        }
        let role: rusqlite::Result<Option<String>> = from
            .query_row(
                "SELECT role FROM reader_oidc_identity WHERE issuer=? AND subject=? AND principal_id=?",
                [&issuer, &subject, &reader],
                |row| row.get(0),
            )
            .optional();
        complete &= role.is_ok();
        match role.unwrap_or_default().as_deref() {
            Some("administrator") => 0,
            Some(role) => to.execute(
                "UPDATE reader_oidc_identity SET role=? WHERE issuer=? AND subject=?",
                [role, &issuer, &subject],
            )?,
            None => to.execute(
                "DELETE FROM reader_oidc_identity WHERE issuer=? AND subject=?",
                [&issuer, &subject],
            )?,
        };
    }
    Ok(complete)
}

fn linked(to: &Connection) -> rusqlite::Result<Vec<(String, String, String)>> {
    to.prepare("SELECT issuer,subject,principal_id FROM reader_oidc_identity")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect()
}

pub(super) fn keep_emails_removed(
    from: &Connection,
    to: &Transaction<'_>,
    known: &HashSet<String>,
) -> rusqlite::Result<bool> {
    let mut complete = true;
    let held: Vec<(String, String)> = to
        .prepare("SELECT principal_id,email FROM reader_sign_in_email")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (reader, email) in held.into_iter().filter(|(reader, _)| known.contains(reader)) {
        let still = from
            .prepare("SELECT 1 FROM reader_sign_in_email WHERE principal_id=? AND email=?")
            .and_then(|mut there| there.exists([&reader, &email]));
        complete &= still.is_ok();
        if !still.unwrap_or_default() {
            to.execute("DELETE FROM reader_sign_in_email WHERE principal_id=?", [&reader])?;
        }
    }
    Ok(complete)
}

pub(super) fn keep_sources_off(from: &Connection, to: &Transaction<'_>, _: &HashSet<String>) -> rusqlite::Result<bool> {
    let off = turned_off(from.prepare("SELECT source FROM source_state WHERE enabled=0"));
    for source in off.iter().flatten() {
        to.execute("UPDATE source_state SET enabled=0 WHERE source=?", [source])?;
    }
    Ok(off.is_ok())
}

pub(super) fn keep_libraries_off(
    from: &Connection,
    to: &Transaction<'_>,
    _: &HashSet<String>,
) -> rusqlite::Result<bool> {
    let off = turned_off(from.prepare("SELECT connection_id FROM library_member WHERE enabled=0"));
    for library in off.iter().flatten() {
        to.execute("UPDATE library_member SET enabled=0 WHERE connection_id=?", [library])?;
    }
    Ok(off.is_ok())
}

fn turned_off(query: rusqlite::Result<rusqlite::Statement<'_>>) -> rusqlite::Result<Vec<String>> {
    query?.query_map([], |row| row.get(0))?.collect()
}

type Today = (i64, Option<i64>, Option<String>);

pub(super) fn keep_loans_ended(
    from: &Connection,
    to: &Transaction<'_>,
    known: &HashSet<String>,
) -> rusqlite::Result<bool> {
    let mut complete = true;
    let open: Vec<(String, String, String)> = to
        .prepare("SELECT id,lender_id,borrower_id FROM book_loan WHERE ended_at IS NULL")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (loan, lender, borrower) in open {
        if !known.contains(&lender) || !known.contains(&borrower) {
            continue;
        }
        let today: rusqlite::Result<Option<Today>> = from
            .query_row(
                "SELECT due_at,ended_at,ended_reason FROM book_loan WHERE id=?",
                [&loan],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional();
        complete &= today.is_ok();
        match today.unwrap_or_default() {
            Some((due, None, _)) => to.execute(
                "UPDATE book_loan SET due_at=min(due_at,?) WHERE id=?",
                params![due, loan],
            )?,
            Some((_, ended, reason)) => to.execute(
                "UPDATE book_loan SET ended_at=?,ended_reason=? WHERE id=?",
                params![ended, reason, loan],
            )?,
            None => to.execute(
                "UPDATE book_loan SET ended_at=lent_at,ended_reason='recalled' WHERE id=?",
                [&loan],
            )?,
        };
    }
    Ok(complete)
}
