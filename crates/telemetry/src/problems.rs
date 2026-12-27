use rusqlite::{Connection, OptionalExtension as _, Result, Row, params};
use serde_json::{Map, Value};
use wordperch_core::language::Language;
use wordperch_telemetry_api::{Before, Detail, Problem};

use crate::words;

const MOST_KINDS: u32 = 1000;
const MOST_STEPS: u32 = 12;
const BEFORE: i64 = 30 * 60 * 1000;

struct Cause {
    problem: Problem,
    code: String,
}

fn cause(row: &Row<'_>, language: Language) -> Result<Cause> {
    let (kind, what, reason): (String, Option<String>, Option<String>) = (row.get(0)?, row.get(1)?, row.get(2)?);
    let severity = if row.get(3)? { "error" } else { "warn" };
    let more = |at: usize| row.get::<_, Option<String>>(at);
    let (why, frame, setting) = (more(10)?, more(11)?, more(14)?);
    let plugin = more(12)?.map(|version| format!("plugin {version}"));
    let program = more(13)?.map(|version| format!("program {version}"));
    Ok(Cause {
        code: words::code(&[
            Some(&kind),
            what.as_deref(),
            reason.as_deref(),
            why.as_deref(),
            setting.as_deref(),
            frame.as_deref(),
            plugin.as_deref(),
            program.as_deref(),
        ]),
        problem: Problem {
            text: words::told((&kind, severity), what.as_deref(), reason.as_deref(), language),
            kind,
            severity: severity.to_owned(),
            count: row.get(4)?,
            first: row.get(5)?,
            last: row.get(6)?,
            reader: row.get(7)?,
            device: row.get(8)?,
            id: row.get(9)?,
        },
    })
}

fn causes(db: &Connection, reader: Option<&str>, language: Language) -> Result<Vec<Cause>> {
    db.prepare(
        "SELECT kind, what, reason, max(severity='error'), count(*), min(at), max(at), reader, device, max(id),
             fields->>'wordperch.ai.reason' AS why, fields->>'wordperch.ai.frame' AS frame,
             fields->>'wordperch.ai.plugin.version' AS plugin,
             fields->>'wordperch.ai.program.version' AS program,
             fields->>'wordperch.ai.setting' AS setting
         FROM record WHERE trouble=1 AND (?1 IS NULL OR reader=?1)
             AND NOT (kind='log' AND severity='warn' AND ifnull(trace,'') IN
                 (SELECT trace FROM record WHERE trouble=1 AND kind IN ('job','turn') AND trace IS NOT NULL))
         GROUP BY kind, what, reason, reader, device, why, setting, frame, plugin, program
         ORDER BY max(at) DESC, max(id) DESC LIMIT ?2",
    )?
    .query_map(params![reader, MOST_KINDS], |row| cause(row, language))?
    .collect()
}

fn same(one: &Problem, other: &Problem) -> bool {
    one.text == other.text && one.reader == other.reader && one.device == other.device
}

fn join(known: &mut Problem, more: &Problem) {
    known.count = known.count.saturating_add(more.count);
    known.first = known.first.min(more.first);
    if more.severity == "error" {
        known.severity.clone_from(&more.severity);
    }
}

pub(crate) fn all(db: &Connection, reader: Option<&str>, language: Language) -> Result<Vec<Problem>> {
    let mut found: Vec<Problem> = Vec::new();
    for Cause { problem, .. } in causes(db, reader, language)? {
        match found.iter_mut().find(|known| same(known, &problem)) {
            Some(known) => join(known, &problem),
            None => found.push(problem),
        }
    }
    Ok(found)
}

struct Latest {
    text: String,
    at: i64,
    trace: Option<String>,
    reader: Option<String>,
    device: Option<String>,
    fields: Map<String, Value>,
}

fn fields(text: &str) -> Map<String, Value> {
    serde_json::from_str(text).unwrap_or_default()
}

fn latest(db: &Connection, id: i64, language: Language) -> Result<Option<Latest>> {
    db.query_row(
        "SELECT kind, severity, what, reason, at, trace, reader, device, fields FROM record WHERE id=? AND trouble=1",
        [id],
        |row| {
            let (kind, severity): (String, String) = (row.get(0)?, row.get(1)?);
            let (what, reason): (Option<String>, Option<String>) = (row.get(2)?, row.get(3)?);
            let severity = if severity == "error" { "error" } else { "warn" };
            Ok(Latest {
                text: words::told((&kind, severity), what.as_deref(), reason.as_deref(), language),
                at: row.get(4)?,
                trace: row.get(5)?,
                reader: row.get(6)?,
                device: row.get(7)?,
                fields: fields(&row.get::<_, String>(8)?),
            })
        },
    )
    .optional()
}

fn server(db: &Connection, at: i64) -> Result<Option<String>> {
    let started: Option<String> = db
        .query_row(
            "SELECT fields FROM record WHERE level=0 AND kind='started' AND at<=? ORDER BY at DESC LIMIT 1",
            [at],
            |row| row.get(0),
        )
        .optional()?;
    Ok(started.and_then(|text| said(&fields(&text), "service.version")))
}

fn said(fields: &Map<String, Value>, name: &str) -> Option<String> {
    let text = fields.get(name)?.as_str()?;
    (!text.is_empty() && text != "unknown").then(|| text.to_owned())
}

fn step(row: &Row<'_>, language: Language) -> Result<Before> {
    let (kind, severity): (String, String) = (row.get(1)?, row.get(2)?);
    let (trouble, took): (bool, Option<i64>) = (row.get(3)?, row.get(4)?);
    let (what, reason): (Option<String>, Option<String>) = (row.get(5)?, row.get(6)?);
    let fields = fields(&row.get::<_, String>(7)?);
    let named = |name| said(&fields, name);
    let detail = what.clone().or_else(|| named("gen_ai.tool.name"));
    let detail = detail.or_else(|| named("service.version"));
    let screen = named("app.screen.name");
    let took = took.map(|took| format!("{took} ms"));
    Ok(Before {
        at: row.get(0)?,
        text: if trouble {
            words::told((&kind, &severity), what.as_deref(), reason.as_deref(), language)
        } else {
            words::step(&kind, language).to_owned()
        },
        code: words::code(&[
            Some(&kind),
            detail.as_deref(),
            reason.as_deref(),
            screen.as_deref(),
            took.as_deref(),
        ]),
    })
}

fn before(db: &Connection, id: i64, latest: &Latest, language: Language) -> Result<Vec<Before>> {
    let mut steps: Vec<Before> = db
        .prepare(
            "SELECT at, kind, severity, trouble, took, what, reason, fields FROM record
             WHERE level=0 AND at BETWEEN ?1 AND ?2 AND (at, id) < (?2, ?3)
               AND (trace=?4 OR (reader IS ?5 AND device IS ?6))
             ORDER BY at DESC, id DESC LIMIT ?7",
        )?
        .query_map(
            params![
                latest.at - BEFORE,
                latest.at,
                id,
                latest.trace,
                latest.reader,
                latest.device,
                MOST_STEPS
            ],
            |row| step(row, language),
        )?
        .collect::<Result<_>>()?;
    steps.reverse();
    Ok(steps)
}

pub(crate) fn one(db: &Connection, id: i64, version: &str, language: Language) -> Result<Option<Detail>> {
    let Some(latest) = latest(db, id, language)? else {
        return Ok(None);
    };
    let mut codes = Vec::new();
    let mut found: Option<Problem> = None;
    for Cause { problem, code } in causes(db, latest.reader.as_deref(), language)? {
        let ours = problem.text == latest.text && problem.reader == latest.reader && problem.device == latest.device;
        if !ours {
            continue;
        }
        codes.push((code, problem.count));
        match &mut found {
            Some(known) => join(known, &problem),
            None => found = Some(problem),
        }
    }
    let Some(problem) = found else {
        return Ok(None);
    };
    let named = |name| said(&latest.fields, name);
    let system = [
        named("os.name").map(|name| words::system(name, language)),
        named("os.version"),
    ];
    let system: Vec<String> = system.into_iter().flatten().collect();
    let stack = named("exception.stacktrace").unwrap_or_default();
    Ok(Some(Detail {
        problem,
        codes,
        places: stack.lines().map(str::to_owned).collect(),
        app: named("app.version"),
        system: (!system.is_empty()).then(|| system.join(" ")),
        model: named("device.model.identifier"),
        server: server(db, latest.at)?.unwrap_or_else(|| version.to_owned()),
        before: before(db, id, &latest, language)?,
    }))
}
