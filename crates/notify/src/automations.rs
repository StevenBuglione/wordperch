mod service;

use rusqlite::{Connection, OptionalExtension as _, params, params_from_iter};
use serde_json::{Map, Value};
use wordperch_core::utf16;
pub use wordperch_notify_api::automations::{
    Change, Created, Deliveries, Delivery, Due, EventRow, HOOK, Input, Last, List, MARKDOWN, Options, Outcome,
    READWISE, Record, Target, TestResult, View, WEBHOOK, primitive,
};
use wordperch_store::{Error, Result};

pub const KINDS: [&str; 6] = [
    "book.finished",
    "chapter.completed",
    "highlight.created",
    "note.created",
    "quiz.completed",
    "book.added",
];
pub const TEXT_EVENTS: [&str; 2] = ["highlight.created", "note.created"];
const MAX_PER_READER: i64 = 20;
pub const MAX_ATTEMPTS: i64 = 10;

fn events(text: &str) -> Result<Vec<String>> {
    let parsed: Vec<Value> = serde_json::from_str(text).map_err(|_| Error::Failure("JsonDecodingException"))?;
    let mut out: Vec<String> = Vec::new();
    for value in &parsed {
        let kind = primitive(value).ok_or(Error::Failure("IllegalArgumentException"))?;
        if !out.contains(&kind) {
            out.push(kind);
        }
    }
    Ok(out)
}

fn config(text: &str) -> Result<Map<String, Value>> {
    match serde_json::from_str(text) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(Error::Failure("ClassCastException")),
    }
}

fn kind_order(kind: &str) -> i64 {
    KINDS
        .iter()
        .position(|k| *k == kind)
        .map_or(-1, |i| i64::try_from(i).unwrap_or(i64::MAX))
}

pub fn record(db: &Connection, id: &str) -> Result<Option<Record>> {
    let row = db
        .query_row(
            "SELECT id, principal_id, target, label, events, config, paused FROM automation WHERE id=?",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                ))
            },
        )
        .optional()?;
    let Some((id, principal, target, label, kinds, settings, paused)) = row else {
        return Ok(None);
    };
    Ok(Some(Record {
        id,
        principal,
        target,
        label,
        events: events(&kinds)?,
        config: config(&settings)?,
        paused: paused == 1,
    }))
}

pub fn own(db: &Connection, principal: &str, id: &str) -> Result<Record> {
    record(db, id)?
        .filter(|r| r.principal == principal)
        .ok_or(Error::Failure("automation_not_found"))
}

pub fn list(db: &Connection, principal: &str) -> Result<Vec<View>> {
    let mut statement = db.prepare(
        "SELECT a.id, a.target, a.label, a.events, a.config, a.paused, a.created_at, a.last_state, a.last_at, a.last_detail,
            (SELECT COUNT(*) FROM automation_delivery d WHERE d.automation_id=a.id AND d.state='pending')
         FROM automation a WHERE a.principal_id=? ORDER BY a.created_at, a.id",
    )?;
    let mut rows = statement.query([principal])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let settings = config(&r.get::<_, String>(4)?)?;
        let c = |key: &str| settings.get(key).and_then(primitive);
        let mut kinds = events(&r.get::<_, String>(3)?)?;
        kinds.sort_by_key(|k| kind_order(k));
        let last = r
            .get::<_, Option<String>>(7)?
            .map(|state| -> rusqlite::Result<Last> {
                Ok(Last {
                    state,
                    at: r.get::<_, Option<i64>>(8)?.unwrap_or(0),
                    detail: r.get(9)?,
                })
            })
            .transpose()?;
        out.push(View {
            id: r.get(0)?,
            target: r.get(1)?,
            label: r.get(2)?,
            events: kinds,
            paused: r.get::<_, i64>(5)? == 1,
            created_at: r.get(6)?,
            url: c("url"),
            folder: c("folder"),
            plugin: c("plugin"),
            hook: c("hook"),
            last,
            waiting: r.get(10)?,
        });
    }
    Ok(out)
}

pub fn view(db: &Connection, principal: &str, id: &str) -> Result<View> {
    list(db, principal)?
        .into_iter()
        .find(|v| v.id == id)
        .ok_or(Error::Failure("automation_not_found"))
}

pub fn built_in_events(target: &str) -> Option<&'static [&'static str]> {
    match target {
        MARKDOWN | WEBHOOK => Some(&KINDS),
        READWISE => Some(&TEXT_EVENTS),
        _ => None,
    }
}

pub fn built_in_targets(options: &Options, vault_ready: bool) -> Vec<Target> {
    let target = |target: &str, label: &str, events: &[&str], available: bool, reason: Option<&str>| Target {
        target: target.to_owned(),
        label: label.to_owned(),
        events: events.iter().map(|&kind| kind.to_owned()).collect(),
        available,
        reason: reason.filter(|_| !available).map(str::to_owned),
        plugin: None,
        hook: None,
    };
    let exports = options.export_root.is_some();
    let vault = "The server's key store isn't ready.";
    vec![
        target(
            MARKDOWN,
            "Markdown folder",
            &KINDS,
            exports,
            Some("The owner hasn't set a folder for exports on this server."),
        ),
        target(WEBHOOK, "Signed webhook", &KINDS, vault_ready, Some(vault)),
        target(READWISE, "Readwise", &TEXT_EVENTS, vault_ready, Some(vault)),
    ]
}

fn offered_hook<'a>(hooks: &'a [Target], plugin: Option<&str>, hook: Option<&str>) -> Option<&'a Target> {
    hooks
        .iter()
        .find(|t| t.target == HOOK && t.plugin.as_deref() == plugin && t.hook.as_deref() == hook)
}

fn label(text: &str) -> Result<String> {
    let trimmed = utf16::trim(text);
    let length = utf16::utf16_len(trimmed);
    if (1..=60).contains(&length) && !trimmed.chars().any(utf16::is_iso_control) {
        Ok(trimmed.to_owned())
    } else {
        Err(Error::Failure("invalid_automation"))
    }
}

fn chosen(requested: &[String], allowed: &[&str]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for kind in requested {
        if !out.contains(kind) {
            out.push(kind.clone());
        }
    }
    if out.is_empty() || out.iter().any(|k| !allowed.contains(&k.as_str())) {
        return Err(Error::Failure("invalid_automation"));
    }
    out.sort_by_key(|k| kind_order(k));
    Ok(out)
}

fn folder(input: Option<&str>) -> Result<String> {
    let refused = Error::Failure("invalid_automation");
    let folder = utf16::trim(input.ok_or(Error::Failure("invalid_automation"))?);
    let mut chars = folder.chars();
    let first = chars.next().ok_or(Error::Failure("invalid_automation"))?;
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '.' | '-'));
    if !first.is_ascii_alphanumeric() || !rest_ok || folder.chars().count() > 60 || folder.contains("..") {
        return Err(refused);
    }
    Ok(folder.to_owned())
}

pub fn webhook_form(url: &str, allow_private: bool) -> Result<wordperch_accounts_api::identity::ServerUri<'_>> {
    let refused = Error::Failure("invalid_automation");
    let trimmed = utf16::trim(url);
    let uri = wordperch_accounts_api::identity::java_server_uri(trimmed).ok_or(Error::Failure("invalid_automation"))?;
    if utf16::utf16_len(url) > 1000 || uri.host.is_empty() {
        return Err(refused);
    }
    if uri.scheme != "https" && !(uri.scheme == "http" && allow_private) {
        return Err(refused);
    }
    Ok(uri)
}

pub fn create(
    db: &Connection,
    principal: &str,
    input: &Input,
    options: &Options,
    hooks: &[Target],
    now: i64,
) -> Result<Record> {
    let count: i64 = db.query_row(
        "SELECT COUNT(*) FROM automation WHERE principal_id=?",
        [principal],
        |r| r.get(0),
    )?;
    if count >= MAX_PER_READER {
        return Err(Error::Failure("automation_limit"));
    }
    let offer = (input.target == HOOK)
        .then(|| offered_hook(hooks, input.plugin.as_deref(), input.hook.as_deref()))
        .flatten();
    let allowed: Vec<&str> = match offer {
        Some(offer) => offer.events.iter().map(String::as_str).collect(),
        None => built_in_events(&input.target)
            .filter(|_| input.plugin.is_none() && input.hook.is_none())
            .ok_or(Error::Failure("invalid_automation"))?
            .to_vec(),
    };
    if input.target == MARKDOWN && options.export_root.is_none() {
        return Err(Error::Failure("automation_target_unavailable"));
    }
    let name = label(&input.label)?;
    let kinds = chosen(&input.events, &allowed)?;
    let mut settings = Map::new();
    match input.target.as_str() {
        HOOK => {
            let offer = offer.ok_or(Error::Failure("invalid_automation"))?;
            settings.insert("plugin".into(), Value::String(offer.plugin.clone().unwrap_or_default()));
            settings.insert("hook".into(), Value::String(offer.hook.clone().unwrap_or_default()));
        }
        WEBHOOK => {
            let url = input.url.as_deref().ok_or(Error::Failure("invalid_automation"))?;
            webhook_form(url, options.allow_private)?;
            settings.insert("url".into(), Value::String(utf16::trim(url).to_owned()));
        }
        MARKDOWN => {
            settings.insert("folder".into(), Value::String(folder(input.folder.as_deref())?));
        }
        _ => {
            if input.token.as_deref().is_none_or(utf16::is_blank) {
                return Err(Error::Failure("invalid_automation"));
            }
        }
    }
    let id = wordperch_store::uuid()?;
    db.execute(
        "INSERT INTO automation(id, principal_id, target, label, events, config, paused, created_at, updated_at) VALUES(?,?,?,?,?,?,0,?,?)",
        params![
            id,
            principal,
            input.target,
            name,
            serde_json::to_string(&kinds).map_err(|_| Error::Failure("invalid_automation"))?,
            Value::Object(settings).to_string(),
            now,
            now
        ],
    )?;
    own(db, principal, &id)
}

fn context(record: &Record) -> String {
    format!("wordperch.automation-secret/v1/{}/{}", record.principal, record.id)
}

pub fn seal(db: &Connection, aead: &wordperch_crypto::tink::Aead, record: &Record, secret: &str) -> Result<()> {
    let sealed = aead
        .encrypt(secret.as_bytes(), context(record).as_bytes())
        .map_err(|_| Error::Internal("the automation's secret could not be sealed"))?;
    db.execute("UPDATE automation SET secret=? WHERE id=?", params![sealed, record.id])?;
    Ok(())
}

pub fn secret(db: &Connection, aead: &wordperch_crypto::tink::Aead, record: &Record) -> Result<Option<String>> {
    let sealed: Option<Vec<u8>> = db
        .query_row("SELECT secret FROM automation WHERE id=?", [&record.id], |r| r.get(0))
        .optional()?
        .flatten();
    Ok(sealed
        .and_then(|s| aead.decrypt(&s, context(record).as_bytes()).ok())
        .map(|plain| String::from_utf8_lossy(&plain).into_owned()))
}

pub fn readwise_token(token: Option<&str>) -> Result<String> {
    let token = utf16::trim(token.unwrap_or_default());
    if utf16::utf16_len(token) > 400 || token.chars().any(utf16::is_iso_control) {
        return Err(Error::Failure("invalid_automation"));
    }
    Ok(token.to_owned())
}

pub fn change(db: &Connection, record: &Record, change: &Change, hooks: &[Target], now: i64) -> Result<()> {
    let name = change
        .label
        .as_deref()
        .map_or_else(|| Ok(record.label.clone()), label)?;
    let kinds = match &change.events {
        Some(requested) => {
            let plugin = record.config("plugin");
            let hook = record.config("hook");
            let offer = (record.target == HOOK)
                .then(|| offered_hook(hooks, plugin.as_deref(), hook.as_deref()))
                .flatten();
            let allowed: Vec<&str> = match (offer, built_in_events(&record.target)) {
                (Some(offer), _) => offer.events.iter().map(String::as_str).collect(),
                (None, Some(events)) => events.to_vec(),
                (None, None) => record.events.iter().map(String::as_str).collect(),
            };
            chosen(requested, &allowed)?
        }
        None => record.events.clone(),
    };
    db.execute(
        "UPDATE automation SET label=?, events=?, paused=?, updated_at=? WHERE id=?",
        params![
            name,
            serde_json::to_string(&kinds).map_err(|_| Error::Failure("invalid_automation"))?,
            i64::from(change.paused.unwrap_or(record.paused)),
            now,
            record.id
        ],
    )?;
    if change.events.is_some() {
        let marks = vec!["?"; kinds.len()].join(", ");
        let sql = format!(
            "UPDATE automation_delivery SET state='skipped', detail='No longer chosen', finished_at=?
             WHERE automation_id=? AND state='pending' AND event_id IN (SELECT id FROM automation_event WHERE kind NOT IN ({marks}))"
        );
        let mut args = vec![
            rusqlite::types::Value::Integer(now),
            rusqlite::types::Value::Text(record.id.clone()),
        ];
        args.extend(kinds.into_iter().map(rusqlite::types::Value::Text));
        db.execute(&sql, params_from_iter(args))?;
    }
    Ok(())
}

pub fn delete(db: &Connection, principal: &str, id: &str) -> Result<()> {
    own(db, principal, id)?;
    db.execute("DELETE FROM automation_delivery WHERE automation_id=?", [id])?;
    db.execute("DELETE FROM automation WHERE id=?", [id])?;
    drop_delivered_events(db)
}

pub fn retry(db: &Connection, principal: &str, id: &str, now: i64) -> Result<()> {
    own(db, principal, id)?;
    db.execute(
        "UPDATE automation_delivery SET state='pending', attempts=0, next_at=?, finished_at=NULL WHERE automation_id=? AND state='failed'",
        params![now, id],
    )?;
    Ok(())
}

pub fn deliveries(db: &Connection, principal: &str, id: &str) -> Result<Vec<Delivery>> {
    own(db, principal, id)?;
    let mut statement = db.prepare(
        "SELECT d.event_id, e.kind, e.book_id, e.at, d.state, d.attempts, d.detail, d.finished_at, d.next_at
         FROM automation_delivery d JOIN automation_event e ON e.id=d.event_id WHERE d.automation_id=? ORDER BY d.seq DESC LIMIT 50",
    )?;
    let rows = statement.query_map([id], |r| {
        let state: String = r.get(4)?;
        let next: Option<i64> = r.get(8)?;
        Ok(Delivery {
            event: r.get(0)?,
            kind: r.get(1)?,
            book_id: r.get(2)?,
            happened_at: r.get(3)?,
            next_at: if state == "pending" {
                Some(next.unwrap_or(0))
            } else {
                None
            },
            state,
            attempts: r.get(5)?,
            detail: r.get(6)?,
            finished_at: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn drop_delivered_events(db: &Connection) -> Result<()> {
    db.execute(
        "DELETE FROM automation_event WHERE NOT EXISTS (SELECT 1 FROM automation_delivery d WHERE d.event_id=automation_event.id)",
        [],
    )?;
    Ok(())
}

pub fn prune(db: &Connection) -> Result<()> {
    db.execute(
        "DELETE FROM automation_delivery WHERE state<>'pending' AND seq NOT IN (
            SELECT seq FROM (SELECT seq, ROW_NUMBER() OVER (PARTITION BY automation_id ORDER BY seq DESC) AS n
                FROM automation_delivery WHERE state<>'pending') WHERE n<=?)",
        [100],
    )?;
    drop_delivered_events(db)
}

pub fn due(db: &Connection, now: i64, limit: i64, hooks: bool) -> Result<Vec<Due>> {
    let others = if hooks { "" } else { "AND a.target<>'hook'" };
    let mut statement = db.prepare(&format!(
        "SELECT d.seq, d.automation_id, d.event_id, d.attempts FROM automation_delivery d JOIN automation a ON a.id=d.automation_id
         WHERE d.state='pending' AND a.paused=0 AND d.next_at<=? {others}
           AND d.seq=(SELECT MIN(seq) FROM automation_delivery h WHERE h.automation_id=d.automation_id AND h.state='pending')
         ORDER BY d.next_at, d.seq LIMIT ?"
    ))?;
    let rows = statement.query_map(params![now, limit], |r| {
        Ok(Due {
            seq: r.get(0)?,
            automation: r.get(1)?,
            event: r.get(2)?,
            attempts: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn event_row(db: &Connection, id: &str) -> Result<Option<EventRow>> {
    let row = db
        .query_row(
            "SELECT id, principal_id, kind, book_id, data, at FROM automation_event WHERE id=?",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            },
        )
        .optional()?;
    let Some((id, principal, kind, book, data, at)) = row else {
        return Ok(None);
    };
    Ok(Some(EventRow {
        id,
        principal,
        kind,
        book,
        data: config(&data)?,
        at,
    }))
}

pub fn backoff(attempts: i64, retry_after: Option<i64>, jitter: f64) -> i64 {
    let shift = (attempts - 1).clamp(0, 20);
    let base = (30_i64 << shift).min(6 * 3600);
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "a double's whole part, saturating"
    )]
    let jittered = base + (base as f64 * jitter) as i64;
    jittered.max(retry_after.unwrap_or(0).min(24 * 3600))
}

pub fn jitter() -> f64 {
    let mut bytes = [0_u8; 8];
    if wordperch_crypto::random(&mut bytes).is_err() {
        return 0.0;
    }
    #[expect(clippy::cast_precision_loss, reason = "53 random bits")]
    let unit = (u64::from_le_bytes(bytes) >> 11) as f64 / (1_u64 << 53) as f64;
    unit * 0.25
}

pub fn finish(db: &Connection, item: &Due, outcome: &Outcome, now: i64, jitter: f64) -> Result<()> {
    let attempts = item.attempts + 1;
    let (state, next) = match outcome {
        Outcome::Delivered(_) => ("delivered", now),
        Outcome::Skipped(_) => ("skipped", now),
        Outcome::Failed(_) => ("failed", now),
        Outcome::Retry(_, after) => {
            if attempts >= MAX_ATTEMPTS {
                ("failed", now)
            } else {
                ("pending", now + backoff(attempts, *after, jitter))
            }
        }
    };
    let detail = match outcome {
        Outcome::Retry(detail, _) if state == "failed" => Some(format!("{detail} Gave up after {attempts} tries.")),
        other => other.detail().map(str::to_owned),
    };
    let finished = (state != "pending").then_some(now);
    db.execute(
        "UPDATE automation_delivery SET state=?, attempts=?, next_at=?, detail=?, finished_at=? WHERE seq=?",
        params![state, attempts, next, detail, finished, item.seq],
    )?;
    let shown = if state == "pending" { "retrying" } else { state };
    db.execute(
        "UPDATE automation SET last_state=?, last_at=?, last_detail=? WHERE id=?",
        params![shown, now, detail, item.automation],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn the_backoff_doubles_from_thirty_seconds_up_to_six_hours() {
        assert_eq!(backoff(1, None, 0.0), 30);
        assert_eq!(backoff(1, None, 0.249), 37);
        assert_eq!(backoff(3, None, 0.0), 120);
        assert_eq!(backoff(30, None, 0.0), 21_600);
        assert_eq!(backoff(1, Some(600), 0.0), 600);
        assert_eq!(backoff(1, Some(999_999), 0.0), 86_400);
        assert!((0.0..0.25).contains(&jitter()));
    }

    #[test]
    fn built_in_targets_are_written_in_the_offered_order() {
        let none = Options::read(&|_| None);
        let targets = serde_json::to_value(built_in_targets(&none, false)).unwrap();
        assert_eq!(
            targets,
            serde_json::json!([
                {"target": "markdown", "label": "Markdown folder", "events": KINDS, "available": false,
                 "reason": "The owner hasn't set a folder for exports on this server.", "plugin": null, "hook": null},
                {"target": "webhook", "label": "Signed webhook", "events": KINDS, "available": false,
                 "reason": "The server's key store isn't ready.", "plugin": null, "hook": null},
                {"target": "readwise", "label": "Readwise", "events": TEXT_EVENTS, "available": false,
                 "reason": "The server's key store isn't ready.", "plugin": null, "hook": null},
            ])
        );
        let exports = Options {
            export_root: Some(PathBuf::from("/exports")),
            ..none
        };
        assert!(
            built_in_targets(&exports, true)
                .iter()
                .all(|t| t.available && t.reason.is_none())
        );
    }

    #[test]
    fn labels_events_and_folders_are_checked() {
        assert_eq!(label("  Book club ").unwrap(), "Book club");
        assert!(label(" ").is_err());
        assert!(label(&"x".repeat(61)).is_err());
        assert!(label("a\u{85}b").is_err());
        let picked = chosen(
            &["note.created".into(), "book.finished".into(), "note.created".into()],
            &KINDS,
        )
        .unwrap();
        assert_eq!(picked, ["book.finished", "note.created"]);
        assert!(chosen(&[], &KINDS).is_err());
        assert!(chosen(&["book.finished".into()], &TEXT_EVENTS).is_err());
        assert_eq!(folder(Some(" Reading notes ")).unwrap(), "Reading notes");
        for refused in ["", ".hidden", "a/b", "a..b", &"x".repeat(61)] {
            assert!(folder(Some(refused)).is_err(), "{refused}");
        }
        assert!(webhook_form("https://hooks.example/x", false).is_ok());
        assert!(webhook_form("http://hooks.example/x", false).is_err());
        assert!(webhook_form("http://hooks.example/x", true).is_ok());
        assert!(webhook_form("https://u:p@hooks.example/x", true).is_err());
        assert!(webhook_form("https://hooks.example/x#f", true).is_err());
        assert!(webhook_form("not a url", true).is_err());
    }
}
