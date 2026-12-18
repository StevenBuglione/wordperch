//! Readers' automations (Kotlin `automation/Automations.kt` and the storage half of `AutomationService.kt`): what a
//! reader set up, the events waiting for each automation, and what came of each delivery. The statements are
//! Kotlin's, so either process reads what the other wrote.

use std::path::PathBuf;

use rusqlite::{Connection, OptionalExtension as _, params, params_from_iter};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;

pub const MARKDOWN: &str = "markdown";
pub const WEBHOOK: &str = "webhook";
pub const READWISE: &str = "readwise";
/// A plugin's hook: Kotlin's plugin host delivers to it until the front door runs plugins (M9, [`crate::hooks`]).
pub const HOOK: &str = "hook";

/// Every event a reader can automate, in the order Settings lists them (`ReaderEvents.KINDS`).
pub const KINDS: [&str; 6] = [
    "book.finished",
    "chapter.completed",
    "highlight.created",
    "note.created",
    "quiz.completed",
    "book.added",
];
/// The events that are the reader's text, and the only ones Readwise takes (`Automations.TEXT_EVENTS`).
pub const TEXT_EVENTS: [&str; 2] = ["highlight.created", "note.created"];
/// The most automations one reader keeps.
const MAX_PER_READER: i64 = 20;
/// Tries before a delivery is given up (`AutomationService.MAX_ATTEMPTS`).
pub const MAX_ATTEMPTS: i64 = 10;

/// What the owner decides about automations (`AutomationOptions`): the Markdown export root, whether webhooks may
/// reach the home network, and Readwise's address (changed only by tests).
#[derive(Debug, Clone)]
pub struct Options {
    pub export_root: Option<PathBuf>,
    pub allow_private: bool,
    pub readwise: String,
}

impl Options {
    /// As Kotlin's `Main.kt` reads `WORDPERCH_AUTOMATION_*`.
    pub fn read(var: &impl Fn(&str) -> Option<String>) -> Self {
        let set = |name: &str| var(name).filter(|v| !kotlin::is_blank(v));
        Self {
            export_root: set("WORDPERCH_AUTOMATION_EXPORT_DIR").map(|dir| absolute(kotlin::trim(&dir))),
            allow_private: var("WORDPERCH_AUTOMATION_ALLOW_PRIVATE").as_deref() == Some("true"),
            readwise: set("WORDPERCH_AUTOMATION_READWISE_URL")
                .map_or_else(|| "https://readwise.io/".into(), |u| kotlin::trim(&u).to_owned()),
        }
    }
}

/// `Path.of(dir).toAbsolutePath().normalize()`.
fn absolute(dir: &str) -> PathBuf {
    use std::path::Component;
    let path = std::path::absolute(dir).unwrap_or_else(|_| PathBuf::from(dir));
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// `AutomationView`, as Settings shows it. Secrets never appear here.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: String,
    pub target: String,
    pub label: String,
    pub events: Vec<String>,
    pub paused: bool,
    pub created_at: i64,
    pub url: Option<String>,
    pub folder: Option<String>,
    pub plugin: Option<String>,
    pub hook: Option<String>,
    pub last: Option<Last>,
    pub waiting: i64,
}

/// `AutomationResult`: the last delivery's result.
#[derive(Debug, Clone, Serialize)]
pub struct Last {
    pub state: String,
    pub at: i64,
    pub detail: Option<String>,
}

/// `AutomationInput`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub target: String,
    pub label: String,
    pub events: Vec<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub plugin: Option<String>,
    #[serde(default)]
    pub hook: Option<String>,
}

/// `AutomationChange`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    pub paused: Option<bool>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub events: Option<Vec<String>>,
}

/// `AutomationCreated`: a webhook's secret is shown this once.
#[derive(Debug, Clone, Serialize)]
pub struct Created {
    pub automation: View,
    pub secret: Option<String>,
}

/// `AutomationDeliveryView`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    pub event: String,
    pub kind: String,
    pub book_id: String,
    pub happened_at: i64,
    pub state: String,
    pub attempts: i64,
    pub detail: Option<String>,
    pub finished_at: Option<i64>,
    pub next_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Deliveries {
    pub deliveries: Vec<Delivery>,
}

/// `AutomationTestResult`.
#[derive(Debug, Clone, Serialize)]
pub struct TestResult {
    pub state: String,
    pub detail: Option<String>,
}

/// `AutomationTarget`: something a reader can automate on this server, whether it is available here and why not.
/// Every field is written, as Ktor's JSON writes defaults and nulls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    pub target: String,
    pub label: String,
    pub events: Vec<String>,
    pub available: bool,
    pub reason: Option<String>,
    pub plugin: Option<String>,
    pub hook: Option<String>,
}

/// `AutomationList`: a reader's automations and what they can add.
#[derive(Debug, Clone, Serialize)]
pub struct List {
    pub automations: Vec<View>,
    pub targets: Vec<Target>,
}

/// `AutomationRecord`: an automation as delivery reads it.
#[derive(Debug, Clone)]
pub struct Record {
    pub id: String,
    pub principal: String,
    pub target: String,
    pub label: String,
    /// In the order stored, which is `KINDS` order.
    pub events: Vec<String>,
    pub config: Map<String, Value>,
    pub paused: bool,
}

impl Record {
    pub fn config(&self, key: &str) -> Option<String> {
        self.config.get(key).and_then(primitive)
    }
}

/// What came of one delivery (`Outcome`). Its detail is shown to the reader, so it never carries their text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Delivered(Option<String>),
    Skipped(String),
    Retry(String, Option<i64>),
    Failed(String),
}

impl Outcome {
    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Delivered(detail) => detail.as_deref(),
            Self::Skipped(detail) | Self::Retry(detail, _) | Self::Failed(detail) => Some(detail),
        }
    }

    /// The state a reader sees (`AutomationService.state`).
    pub fn state(&self) -> &'static str {
        match self {
            Self::Delivered(_) => "delivered",
            Self::Skipped(_) => "skipped",
            Self::Retry(..) => "retrying",
            Self::Failed(_) => "failed",
        }
    }
}

/// A JSON primitive's content, as Kotlin's `jsonPrimitive.content` reads it.
pub fn primitive(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null => Some("null".into()),
        _ => None,
    }
}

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

/// `Automations.record`.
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

/// `Automations.own`: another reader's automation is as missing as one that never existed.
pub fn own(db: &Connection, principal: &str, id: &str) -> Result<Record> {
    record(db, id)?
        .filter(|r| r.principal == principal)
        .ok_or(Error::Failure("automation_not_found"))
}

/// `Automations.list`.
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

/// `Automations.view`.
pub fn view(db: &Connection, principal: &str, id: &str) -> Result<View> {
    list(db, principal)?
        .into_iter()
        .find(|v| v.id == id)
        .ok_or(Error::Failure("automation_not_found"))
}

/// The targets built into the server, as `AutomationService.offered` lists them before plugin hooks: Markdown when the
/// owner set an export folder, the others once the key store is ready (always, here: Rust answers only then).
pub fn built_in_events(target: &str) -> Option<&'static [&'static str]> {
    match target {
        MARKDOWN | WEBHOOK => Some(&KINDS),
        READWISE => Some(&TEXT_EVENTS),
        _ => None,
    }
}

/// The targets built into the server, as `AutomationService.offered` lists them before plugin hooks: Markdown when the
/// owner set an export folder, the others once the installation key is ready (`vault_ready`).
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

/// The hook target among `hooks` (the reader's offered hooks) that names `plugin` and `hook`.
fn offered_hook<'a>(hooks: &'a [Target], plugin: Option<&str>, hook: Option<&str>) -> Option<&'a Target> {
    hooks
        .iter()
        .find(|t| t.target == HOOK && t.plugin.as_deref() == plugin && t.hook.as_deref() == hook)
}

fn label(text: &str) -> Result<String> {
    let trimmed = kotlin::trim(text);
    let length = kotlin::utf16_len(trimmed);
    if (1..=60).contains(&length) && !trimmed.chars().any(kotlin::is_iso_control) {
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

/// A Markdown folder inside the reader's own (`Automations.FOLDER`, and never `..`).
fn folder(input: Option<&str>) -> Result<String> {
    let refused = Error::Failure("invalid_automation");
    let folder = kotlin::trim(input.ok_or(Error::Failure("invalid_automation"))?);
    let mut chars = folder.chars();
    let first = chars.next().ok_or(Error::Failure("invalid_automation"))?;
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '.' | '-'));
    if !first.is_ascii_alphanumeric() || !rest_ok || folder.chars().count() > 60 || folder.contains("..") {
        return Err(refused);
    }
    Ok(folder.to_owned())
}

/// `WebhookTarget.checkForm`: an absolute https address (http only when the owner allows the home network), with no
/// credentials or fragment. The address as stored: trimmed, otherwise as written.
pub fn webhook_form(url: &str, allow_private: bool) -> Result<wordperch_accounts::identity::ServerUri<'_>> {
    let refused = Error::Failure("invalid_automation");
    let trimmed = kotlin::trim(url);
    let uri = wordperch_accounts::identity::java_server_uri(trimmed).ok_or(Error::Failure("invalid_automation"))?;
    if kotlin::utf16_len(url) > 1000 || uri.host.is_empty() {
        return Err(refused);
    }
    if uri.scheme != "https" && !(uri.scheme == "http" && allow_private) {
        return Err(refused);
    }
    Ok(uri)
}

/// `Automations.create`: checks `input` against what the server offers and writes the automation. `hooks` are the
/// hook targets offered to the reader ([`crate::hooks::targets`]); none while Kotlin runs plugins, which then answers
/// for hooks. The caller seals a Readwise token or a webhook's new secret in the same transaction.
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
            // The offer's own names, in Kotlin's order: plugin, then hook.
            let offer = offer.ok_or(Error::Failure("invalid_automation"))?;
            settings.insert("plugin".into(), Value::String(offer.plugin.clone().unwrap_or_default()));
            settings.insert("hook".into(), Value::String(offer.hook.clone().unwrap_or_default()));
        }
        WEBHOOK => {
            let url = input.url.as_deref().ok_or(Error::Failure("invalid_automation"))?;
            webhook_form(url, options.allow_private)?;
            settings.insert("url".into(), Value::String(kotlin::trim(url).to_owned()));
        }
        MARKDOWN => {
            settings.insert("folder".into(), Value::String(folder(input.folder.as_deref())?));
        }
        _ => {
            if input.token.as_deref().is_none_or(kotlin::is_blank) {
                return Err(Error::Failure("invalid_automation"));
            }
        }
    }
    let id = wordperch_accounts::uuid()?;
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

/// The associated data a secret is sealed with (`AutomationService.context`).
fn context(record: &Record) -> String {
    format!("wordperch.automation-secret/v1/{}/{}", record.principal, record.id)
}

/// Keeps a webhook's signing secret or a Readwise token sealed with the installation key.
pub fn seal(db: &Connection, aead: &wordperch_crypto::tink::Aead, record: &Record, secret: &str) -> Result<()> {
    let sealed = aead
        .encrypt(secret.as_bytes(), context(record).as_bytes())
        .map_err(|_| Error::Internal("the automation's secret could not be sealed"))?;
    db.execute("UPDATE automation SET secret=? WHERE id=?", params![sealed, record.id])?;
    Ok(())
}

/// A webhook's secret or a Readwise token, for sending only; `None` when it can't be read.
pub fn secret(db: &Connection, aead: &wordperch_crypto::tink::Aead, record: &Record) -> Result<Option<String>> {
    let sealed: Option<Vec<u8>> = db
        .query_row("SELECT secret FROM automation WHERE id=?", [&record.id], |r| r.get(0))
        .optional()?
        .flatten();
    Ok(sealed
        .and_then(|s| aead.decrypt(&s, context(record).as_bytes()).ok())
        .map(|plain| String::from_utf8_lossy(&plain).into_owned()))
}

/// A Readwise token as `AutomationService.create` keeps it: trimmed, at most 400 characters, no control characters.
pub fn readwise_token(token: Option<&str>) -> Result<String> {
    let token = kotlin::trim(token.unwrap_or_default());
    if kotlin::utf16_len(token) > 400 || token.chars().any(kotlin::is_iso_control) {
        return Err(Error::Failure("invalid_automation"));
    }
    Ok(token.to_owned())
}

/// `Automations.change`. A hook's events are checked against what its hook takes now when it is offered (`hooks`),
/// else against those the automation already has.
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
    // Events this automation no longer takes are not sent.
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

/// `Automations.delete`: the automation and everything it still had to send.
pub fn delete(db: &Connection, principal: &str, id: &str) -> Result<()> {
    own(db, principal, id)?;
    db.execute("DELETE FROM automation_delivery WHERE automation_id=?", [id])?;
    db.execute("DELETE FROM automation WHERE id=?", [id])?;
    drop_delivered_events(db)
}

/// `Automations.retry`: failed deliveries back in the queue, in their order, to try now.
pub fn retry(db: &Connection, principal: &str, id: &str, now: i64) -> Result<()> {
    own(db, principal, id)?;
    db.execute(
        "UPDATE automation_delivery SET state='pending', attempts=0, next_at=?, finished_at=NULL WHERE automation_id=? AND state='failed'",
        params![now, id],
    )?;
    Ok(())
}

/// `Automations.deliveries`: the latest 50, newest first.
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

/// `Automations.dropDeliveredEvents`.
pub fn drop_delivered_events(db: &Connection) -> Result<()> {
    db.execute(
        "DELETE FROM automation_event WHERE NOT EXISTS (SELECT 1 FROM automation_delivery d WHERE d.event_id=automation_event.id)",
        [],
    )?;
    Ok(())
}

/// `Automations.prune`: the newest 100 finished deliveries of each automation are kept.
pub fn prune(db: &Connection) -> Result<()> {
    db.execute(
        "DELETE FROM automation_delivery WHERE state<>'pending' AND seq NOT IN (
            SELECT seq FROM (SELECT seq, ROW_NUMBER() OVER (PARTITION BY automation_id ORDER BY seq DESC) AS n
                FROM automation_delivery WHERE state<>'pending') WHERE n<=?)",
        [100],
    )?;
    drop_delivered_events(db)
}

/// A delivery that is due.
#[derive(Debug, Clone)]
pub struct Due {
    pub seq: i64,
    pub automation: String,
    pub event: String,
    pub attempts: i64,
}

/// The next waiting event of each automation that is due, oldest first (`AutomationService.round`). Plugin hooks are
/// included only with `hooks` (the front door runs plugins); otherwise Kotlin's round sends those.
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

/// An event as stored (`automation_event`).
#[derive(Debug, Clone)]
pub struct EventRow {
    pub id: String,
    pub principal: String,
    pub kind: String,
    pub book: String,
    pub data: Map<String, Value>,
    pub at: i64,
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

/// 30 seconds, doubling to six hours, with up to a quarter more at random (`jitter` in `[0, 0.25)`); a longer
/// `Retry-After` wins, up to a day (`AutomationService.backoff`).
pub fn backoff(attempts: i64, retry_after: Option<i64>, jitter: f64) -> i64 {
    let shift = (attempts - 1).clamp(0, 20);
    let base = (30_i64 << shift).min(6 * 3600);
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "Kotlin's toLong of a double"
    )]
    let jittered = base + (base as f64 * jitter) as i64;
    jittered.max(retry_after.unwrap_or(0).min(24 * 3600))
}

/// A random fraction in `[0, 0.25)`, as `Random.nextDouble(0.0, 0.25)`.
pub fn jitter() -> f64 {
    let mut bytes = [0_u8; 8];
    if wordperch_crypto::random(&mut bytes).is_err() {
        return 0.0;
    }
    #[expect(clippy::cast_precision_loss, reason = "53 random bits")]
    let unit = (u64::from_le_bytes(bytes) >> 11) as f64 / (1_u64 << 53) as f64;
    unit * 0.25
}

/// Keeps what one delivery came to (`AutomationService.record`).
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
    fn built_in_targets_are_written_as_kotlins_list_writes_them() {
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
    fn labels_events_and_folders_are_checked_as_kotlin_checks_them() {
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
