use std::collections::HashSet;

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension as _, Transaction, params, params_from_iter};
use serde_json::{Map, Value as Json};

use super::carry::columns;
use super::passwords::has_table;
use super::{doors, helpers};

struct Consent {
    table: &'static str,
    held: &'static str,
    still_given: &'static str,
    withdraw: &'static str,
}

const CONSENTS: [Consent; 6] = [
    Consent {
        table: "reader_ai_agreement",
        held: "SELECT rowid,principal_id,principal_id,provider,disclosure,adult FROM reader_ai_agreement",
        still_given: "SELECT 1 FROM reader_ai_agreement WHERE principal_id=? AND provider=? AND disclosure=? AND adult>=?",
        withdraw: "DELETE FROM reader_ai_agreement WHERE rowid=?",
    },
    Consent {
        table: "reader_spend_consent",
        held: "SELECT rowid,principal_id,principal_id,provider FROM reader_spend_consent",
        still_given: "SELECT 1 FROM reader_spend_consent WHERE principal_id=? AND provider=?",
        withdraw: "DELETE FROM reader_spend_consent WHERE rowid=?",
    },
    Consent {
        table: "speech_consent",
        held: "SELECT rowid,principal_id,principal_id,speaker,destination FROM speech_consent",
        still_given: "SELECT 1 FROM speech_consent WHERE principal_id=? AND speaker=? AND destination=?",
        withdraw: "DELETE FROM speech_consent WHERE rowid=?",
    },
    Consent {
        table: "voice_consent",
        held: "SELECT rowid,principal_id,principal_id,agent,destination FROM voice_consent",
        still_given: "SELECT 1 FROM voice_consent WHERE principal_id=? AND agent=? AND destination=?",
        withdraw: "DELETE FROM voice_consent WHERE rowid=?",
    },
    Consent {
        table: "plugin_reader_choice",
        held: "SELECT rowid,principal_id,principal_id,plugin_id FROM plugin_reader_choice",
        still_given: "SELECT 1 FROM plugin_reader_choice WHERE principal_id=? AND plugin_id=?",
        withdraw: "DELETE FROM plugin_reader_choice WHERE rowid=?",
    },
    Consent {
        table: "reader_shelf",
        held: "SELECT rowid,principal_id,id FROM reader_shelf WHERE shared=1",
        still_given: "SELECT 1 FROM reader_shelf WHERE id=? AND shared=1",
        withdraw: "UPDATE reader_shelf SET shared=0 WHERE rowid=?",
    },
];

type Rule = fn(&Connection, &Transaction<'_>, &HashSet<String>) -> rusqlite::Result<bool>;

pub(super) fn keep(from: &Connection, to: &Transaction<'_>, known: &HashSet<String>) -> rusqlite::Result<bool> {
    if known.is_empty() {
        return Ok(true);
    }
    let mut complete = true;
    for consent in &CONSENTS {
        if has_table(to, consent.table)? {
            complete &= keep_withdrawn(from, to, consent, known)?;
        }
    }
    let rules: [(&str, Rule); 15] = [
        ("source_agreement", |from, to, _| keep_sources_unasked(from, to)),
        ("reader_spend_consent", |from, to, _| keep_bounds(from, to)),
        ("voice_consent", |from, to, _| keep_talks_unsaved(from, to)),
        ("ai_book_policy", |from, to, _| keep_books_from_ai(from, to)),
        ("watch_off_tv", |from, to, _| keep_films_off_the_tv(from, to)),
        ("notebook_pair", |from, to, _| keep_links_removed(from, to)),
        ("automation", keep_automations_off),
        ("helper", helpers::do_no_more),
        ("server_setting", doors::keep_settings_closed),
        ("reader_oidc_identity", doors::keep_accounts_unlinked),
        ("reader_sign_in_email", doors::keep_emails_removed),
        ("source_state", doors::keep_sources_off),
        ("library_member", doors::keep_libraries_off),
        ("book_loan", doors::keep_loans_ended),
        ("ai_preference", keep_ai_settings),
    ];
    for (table, keep) in rules {
        if has_table(to, table)? {
            complete &= keep(from, to, known)?;
        }
    }
    Ok(complete)
}

fn rows(db: &Connection, sql: &str) -> rusqlite::Result<Vec<Vec<Value>>> {
    let mut query = db.prepare(sql)?;
    let width = query.column_count();
    query
        .query_map([], |row| (0..width).map(|at| row.get(at)).collect())?
        .collect()
}

fn every(
    from: &Connection,
    sql: &str,
    mut put: impl FnMut(Vec<Value>) -> rusqlite::Result<()>,
) -> rusqlite::Result<bool> {
    let today = rows(from, sql);
    let complete = today.is_ok();
    for row in today.unwrap_or_default() {
        put(row)?;
    }
    Ok(complete)
}

fn is_known(reader: Option<&Value>, known: &HashSet<String>) -> bool {
    matches!(reader, Some(Value::Text(id)) if known.contains(id))
}

fn keep_withdrawn(
    from: &Connection,
    to: &Transaction<'_>,
    consent: &Consent,
    known: &HashSet<String>,
) -> rusqlite::Result<bool> {
    let mut complete = true;
    let mut withdraw = to.prepare(consent.withdraw)?;
    for row in rows(to, consent.held)? {
        let [id, reader, terms @ ..] = row.as_slice() else {
            continue;
        };
        if !is_known(Some(reader), known) {
            continue;
        }
        let given = from
            .prepare_cached(consent.still_given)
            .and_then(|mut still| still.exists(params_from_iter(terms)));
        complete &= given.is_ok();
        if !given.unwrap_or(false) {
            withdraw.execute([id])?;
        }
    }
    Ok(complete)
}

fn keep_sources_unasked(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<bool> {
    let agreed = "SELECT source,asks FROM source_agreement";
    let today = rows(from, agreed);
    let complete = today.is_ok();
    let today = today.unwrap_or_default();
    for row in rows(to, agreed)?.iter().filter(|row| !today.contains(row)) {
        to.execute("DELETE FROM source_agreement WHERE source=?", [row.first()])?;
    }
    Ok(complete)
}

fn keep_bounds(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<bool> {
    let mut lower = to.prepare(
        "UPDATE reader_spend_consent SET per_task=min(per_task,?),daily=min(daily,?) WHERE principal_id=? AND provider=?",
    )?;
    every(
        from,
        "SELECT per_task,daily,principal_id,provider FROM reader_spend_consent WHERE per_task IS NOT NULL",
        |row| lower.execute(params_from_iter(row)).map(drop),
    )
}

fn keep_talks_unsaved(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<bool> {
    if !columns(to, "voice_consent")?.contains(&"saves".to_owned()) {
        return Ok(true);
    }
    let mut unsaved = to.prepare("UPDATE voice_consent SET saves=0 WHERE principal_id=? AND agent=?")?;
    every(
        from,
        "SELECT principal_id,agent FROM voice_consent WHERE saves=0",
        |row| unsaved.execute(params_from_iter(row)).map(drop),
    )
}

fn keep_books_from_ai(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<bool> {
    let mut hide = to.prepare(
        "INSERT INTO ai_book_policy(principal_id,book_id,private,revision)
         SELECT r.id,b.id,1,?3 FROM library_reader r, library_series b WHERE r.id=?1 AND b.id=?2
         ON CONFLICT(principal_id,book_id) DO UPDATE SET private=1,revision=max(revision,excluded.revision)+1
           WHERE private=0",
    )?;
    let mut forget = has_table(to, "reader_catch_up")?
        .then(|| to.prepare("DELETE FROM reader_catch_up WHERE principal_id=? AND book_id=?"))
        .transpose()?;
    every(
        from,
        "SELECT principal_id,book_id,revision FROM ai_book_policy WHERE private=1",
        |row| {
            if let Some(forget) = &mut forget {
                forget.execute(params_from_iter(row.iter().take(2)))?;
            }
            hide.execute(params_from_iter(row)).map(drop)
        },
    )
}

fn keep_films_off_the_tv(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<bool> {
    let mut hide = to.prepare(
        "INSERT OR IGNORE INTO watch_off_tv(principal_id,work)
         SELECT r.id,w.id FROM library_reader r, screen_works w WHERE r.id=? AND w.id=?",
    )?;
    every(from, "SELECT principal_id,work FROM watch_off_tv", |row| {
        hide.execute(params_from_iter(row)).map(drop)
    })
}

fn keep_links_removed(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<bool> {
    let mut remember = to.prepare(
        "INSERT OR IGNORE INTO notebook_pair(id,principal_id,page_id,block_id,book_id,source,quote,other_page_id,
           other_block_id,other_book_id,other_source,other_quote,why,places,created_at,removed_at)
         SELECT ?1,p.principal_id,p.id,?4,?5,?6,'',o.id,?8,?9,?10,'','',?11,?12,?13
         FROM notebook_page p JOIN notebook_page o ON o.principal_id=p.principal_id
         WHERE p.principal_id=?2 AND p.id=?3 AND o.id=?7",
    )?;
    let mut remove = to.prepare(
        "UPDATE notebook_pair SET removed_at=?13,why='',quote='',other_quote=''
         WHERE removed_at IS NULL AND principal_id=?2 AND (id=?1
           OR page_id=?3 AND other_page_id=?7 OR page_id=?7 AND other_page_id=?3
           OR source=?6 AND other_source=?10 OR source=?10 AND other_source=?6)",
    )?;
    every(
        from,
        "SELECT id,principal_id,page_id,block_id,book_id,source,other_page_id,other_block_id,other_book_id,
           other_source,places,created_at,removed_at FROM notebook_pair WHERE removed_at IS NOT NULL",
        |row| {
            remember.execute(params_from_iter(row.iter()))?;
            remove.execute(params_from_iter(row)).map(drop)
        },
    )
}

fn keep_automations_off(from: &Connection, to: &Transaction<'_>, known: &HashSet<String>) -> rusqlite::Result<bool> {
    let mut complete = true;
    let mut narrow = to.prepare(
        "UPDATE automation SET events=(SELECT json_group_array(value) FROM json_each(automation.events)
           WHERE value IN (SELECT value FROM json_each(?2))) WHERE id=?1 AND json_valid(events)",
    )?;
    let mut pause = to.prepare("UPDATE automation SET paused=1 WHERE id=?")?;
    for row in rows(
        to,
        "SELECT principal_id,id,target,config FROM automation WHERE paused=0",
    )? {
        let [reader, automation @ ..] = row.as_slice() else {
            continue;
        };
        if !is_known(Some(reader), known) {
            continue;
        }
        let today = from
            .query_row(
                "SELECT events FROM automation WHERE id=? AND target=? AND config=? AND paused=0 AND json_valid(events)",
                params_from_iter(automation),
                |row| row.get::<_, String>(0),
            )
            .optional();
        complete &= today.is_ok();
        let id = automation.first();
        let sent = match today.unwrap_or_default() {
            Some(events) => {
                narrow.execute(params![id, events])?;
                to.query_row("SELECT events<>'[]' FROM automation WHERE id=?", [id], |row| row.get(0))?
            }
            None => false,
        };
        if !sent {
            pause.execute([id])?;
        }
    }
    Ok(complete)
}

fn ai_settings(db: &Connection, reader: &str) -> rusqlite::Result<Option<Map<String, Json>>> {
    let text: Option<String> = db
        .query_row(
            "SELECT settings FROM ai_preference WHERE principal_id=?",
            [reader],
            |row| row.get(0),
        )
        .optional()?;
    Ok(text.map(|text| serde_json::from_str(&text).unwrap_or_default()))
}

fn keep_ai_settings(from: &Connection, to: &Transaction<'_>, known: &HashSet<String>) -> rusqlite::Result<bool> {
    let mut complete = true;
    let mut put = to.prepare(
        "INSERT INTO ai_preference(principal_id,revision,settings) VALUES(?,1,?)
         ON CONFLICT(principal_id) DO UPDATE SET revision=revision+1,settings=excluded.settings",
    )?;
    for reader in known {
        let today = ai_settings(from, reader);
        complete &= today.is_ok();
        let today = today.ok().flatten().unwrap_or_default();
        let held = ai_settings(to, reader)?.unwrap_or_default();
        let stricter = stricter(&held, &today);
        if stricter != held {
            put.execute(params![reader, Json::Object(stricter).to_string()])?;
        }
    }
    Ok(complete)
}

fn stricter(held: &Map<String, Json>, today: &Map<String, Json>) -> Map<String, Json> {
    let mut settings = held.clone();
    let off = Some(&Json::Bool(false));
    for limit in ["localOnly", "openRouterFreeOnly"] {
        if today.get(limit) != off {
            settings.remove(limit);
        }
    }
    if today.get("openRouterFreeAcceptedAt").is_none_or(Json::is_null) {
        settings.remove("openRouterFreeAcceptedAt");
    }
    if today.get("keepNotes") == off {
        settings.insert("keepNotes".to_owned(), Json::Bool(false));
    }
    let agreed = |of: &Map<String, Json>| of.get("lookForBooks").and_then(Json::as_bool);
    match (agreed(today), agreed(held)) {
        (Some(false), _) => drop(settings.insert("lookForBooks".to_owned(), Json::Bool(false))),
        (None, Some(true)) => drop(settings.remove("lookForBooks")),
        _ => {}
    }
    settings
}
