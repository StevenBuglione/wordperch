use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use wordperch_core::java;
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

use super::{Listed, Options, failed, int};
use crate::archive;
use wordperch_reading_api::export::yes;

pub(super) fn files<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    o: &Options,
    now: i64,
    names: &mut archive::Names<'_>,
    files: &mut Vec<Listed>,
) -> Result<()> {
    let intelligence = intelligence::<L>(db, principal, o, now, names)?;
    if !intelligence.is_empty() {
        let text = serde_json::to_string(&Value::Object(intelligence)).map_err(failed)?;
        files.push((
            "intelligence.json",
            o.language.pick(
                "Model settings, private books, request history and what a voice service read aloud.",
                "Ajustes de modelos, libros privados, historial de solicitudes y lo que leyó en voz alta un servicio de voz.",
            ),
            text,
        ));
    }
    let asks = archive::pretty(&asks::<L>(db, principal, o, names)?).map_err(failed)?;
    files.push((
        "ask.json",
        o.language.pick(
            "The questions you asked and how far each answer was allowed to read. Answers are not kept.",
            "Las preguntas que hiciste y hasta dónde podía leer cada respuesta. Las respuestas no se guardan.",
        ),
        asks,
    ));
    Ok(())
}

fn asks<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    o: &Options,
    names: &mut archive::Names<'_>,
) -> Result<Vec<Value>> {
    let mut statement = db.prepare_cached(
        "SELECT book_id, question, up_to, created_at FROM ask_history WHERE principal_id=? ORDER BY created_at",
    )?;
    let mut rows = statement.query([principal])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        if o.book.as_ref().is_some_and(|b| *b != book) {
            continue;
        }
        let mut ask = Map::new();
        ask.insert("book".into(), Value::String(names.title::<L>(&book)?));
        ask.insert("question".into(), Value::String(r.get(1)?));
        if let Some(up_to) = r.get::<_, Option<i64>>(2)? {
            ask.insert("upToChapter".into(), json!(int(up_to)));
        }
        ask.insert("askedAt".into(), Value::String(java::instant(r.get(3)?)));
        out.push(Value::Object(ask));
    }
    Ok(out)
}

fn intelligence<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    o: &Options,
    now: i64,
    names: &mut archive::Names<'_>,
) -> Result<Map<String, Value>> {
    let wanted = |book: &str| o.book.as_deref().is_none_or(|b| b == book);
    let mut out = Map::new();
    if o.book.is_none()
        && let Some(settings) = preferences(db, principal)?
    {
        out.insert("preferences".into(), settings);
    }
    let mut statement = db.prepare_cached("SELECT book_id FROM ai_book_policy WHERE principal_id=? AND private=1")?;
    let mut private = Vec::new();
    for book in statement.query_map([principal], |r| r.get::<_, String>(0))? {
        let book = book?;
        if wanted(&book) {
            private.push(Value::String(names.title::<L>(&book)?));
        }
    }
    if !private.is_empty() {
        out.insert("privateBooks".into(), Value::Array(private));
    }
    let mut statement = db.prepare_cached(
        "SELECT book_id,task,model,destination,state,started_at FROM ai_operation
         WHERE principal_id=? AND started_at>=? ORDER BY started_at",
    )?;
    let mut rows = statement.query(rusqlite::params![principal, now - 30 * 86_400])?;
    let mut requests = Vec::new();
    while let Some(r) = rows.next()? {
        let book: Option<String> = r.get(0)?;
        if book.as_deref().is_some_and(|book| !wanted(book)) {
            continue;
        }
        let mut request = json!({
            "task": r.get::<_, String>(1)?, "model": r.get::<_, Option<String>>(2)?,
            "destination": r.get::<_, String>(3)?, "state": r.get::<_, String>(4)?, "startedAt": r.get::<_, i64>(5)?,
        });
        if let (Some(book), Some(fields)) = (book, request.as_object_mut()) {
            fields.insert("book".into(), json!(names.title::<L>(&book)?));
        }
        requests.push(request);
    }
    if !requests.is_empty() {
        out.insert("requests".into(), Value::Array(requests));
    }
    let aloud = aloud::<L>(db, principal, o, now, names)?;
    if !aloud.is_empty() {
        out.insert("readAloud".into(), Value::Array(aloud));
    }
    Ok(out)
}

fn aloud<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    o: &Options,
    now: i64,
    names: &mut archive::Names<'_>,
) -> Result<Vec<Value>> {
    let mut statement = db.prepare_cached(
        "SELECT book_id,name,destination,characters,started_at,last_at FROM speech_receipt
         WHERE principal_id=? AND last_at>=? ORDER BY started_at,rowid",
    )?;
    let mut rows = statement.query(rusqlite::params![principal, now - 30 * 86_400])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let book: String = r.get(0)?;
        if o.book.as_ref().is_some_and(|wanted| *wanted != book) {
            continue;
        }
        out.push(json!({
            "book": names.title::<L>(&book)?, "service": r.get::<_, String>(1)?, "destination": r.get::<_, String>(2)?,
            "characters": r.get::<_, i64>(3)?, "startedAt": r.get::<_, i64>(4)?, "endedAt": r.get::<_, i64>(5)?,
        }));
    }
    Ok(out)
}

const FREE_TERMS_SINCE: i64 = 1_797_268_027;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelChoice {
    account: String,
    #[serde(default)]
    model: Option<String>,
}

fn auto() -> String {
    "auto".into()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[expect(clippy::struct_excessive_bools, reason = "the stored preferences' own fields")]
struct Preferences {
    #[serde(default = "auto")]
    default_model: String,
    #[serde(default)]
    tasks: Map<String, Value>,
    #[serde(default)]
    favorites: Vec<String>,
    #[serde(default = "yes")]
    local_only: bool,
    #[serde(default)]
    rank_favorites: bool,
    #[serde(default = "yes")]
    open_router_free_only: bool,
    #[serde(default)]
    open_router_free_model: Option<String>,
    #[serde(default)]
    open_router_free_accepted_at: Option<i64>,
    #[serde(default)]
    chat_favorites: Vec<ModelChoice>,
    #[serde(default = "yes")]
    keep_notes: bool,
    #[serde(default)]
    ask_about_chapters: Option<bool>,
    #[serde(default)]
    look_for_books: Option<bool>,
}

fn preferences(db: &Connection, principal: &str) -> Result<Option<Value>> {
    use rusqlite::OptionalExtension as _;
    let row: Option<(i64, String)> = db
        .query_row_cached(
            "SELECT revision,settings FROM ai_preference WHERE principal_id=?",
            [principal],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((_, settings)) = row.filter(|(revision, _)| *revision > 0) else {
        return Ok(None);
    };
    let unread = || Error::Internal("the model settings don't read");
    let p: Preferences = serde_json::from_str(&settings).map_err(|_| unread())?;
    if !p.tasks.values().all(Value::is_string) {
        return Err(unread());
    }
    let mut out = Map::new();
    if p.default_model != "auto" {
        out.insert("defaultModel".into(), Value::String(p.default_model));
    }
    if !p.tasks.is_empty() {
        out.insert("tasks".into(), Value::Object(p.tasks));
    }
    if !p.favorites.is_empty() {
        out.insert("favorites".into(), json!(p.favorites));
    }
    for (key, value, default) in [
        ("localOnly", p.local_only, true),
        ("rankFavorites", p.rank_favorites, false),
        ("openRouterFreeOnly", p.open_router_free_only, true),
        ("keepNotes", p.keep_notes, true),
    ] {
        if value != default {
            out.insert(key.into(), Value::Bool(value));
        }
    }
    if let Some(chosen) = p.ask_about_chapters {
        out.insert("askAboutChapters".into(), Value::Bool(chosen));
    }
    if let Some(agreed) = p.look_for_books {
        out.insert("lookForBooks".into(), Value::Bool(agreed));
    }
    if let Some(model) = p.open_router_free_model {
        out.insert("openRouterFreeModel".into(), Value::String(model));
    }
    if let Some(at) = p.open_router_free_accepted_at.filter(|a| *a >= FREE_TERMS_SINCE) {
        out.insert("openRouterFreeAcceptedAt".into(), json!(at));
    }
    if !p.chat_favorites.is_empty() {
        let choices: Vec<Value> = p
            .chat_favorites
            .into_iter()
            .map(|c| match c.model {
                Some(model) => json!({"account": c.account, "model": model}),
                None => json!({"account": c.account}),
            })
            .collect();
        out.insert("chatFavorites".into(), Value::Array(choices));
    }
    Ok(Some(Value::Object(out)))
}
