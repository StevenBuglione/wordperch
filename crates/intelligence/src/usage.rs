use rusqlite::{Connection, OptionalExtension as _, Row, params};
use serde::{Deserialize, Serialize};
use wordperch_store::{Error, Result};

use crate::consents;

pub use crate::gate::{DAY, MONTH};
const RETENTION: i64 = MONTH;

const RECEIPT: &str = "id,task,model,destination,state,started_at,provider,charge,input_units,output_units,cost,\
currency,reported_model,resolution,compares";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub id: String,
    pub task: String,
    pub model: String,
    pub destination: String,
    pub state: String,
    pub time: i64,
    pub provider: Option<String>,
    pub charge: String,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub cost: Option<i64>,
    pub currency: Option<String>,
    pub requested_model: Option<String>,
    pub resolution: Option<String>,
    pub compares: Option<String>,
}

fn receipt(row: &Row<'_>) -> rusqlite::Result<Receipt> {
    let model: String = row.get("model")?;
    let reported: Option<String> = row.get("reported_model")?;
    Ok(Receipt {
        id: row.get("id")?,
        task: row.get("task")?,
        requested_model: reported.as_ref().map(|_| model.clone()),
        model: reported.unwrap_or(model),
        destination: row.get("destination")?,
        state: row.get("state")?,
        time: row.get("started_at")?,
        provider: row.get("provider")?,
        charge: row.get("charge")?,
        input_tokens: row.get("input_units")?,
        output_tokens: row.get("output_units")?,
        cost: row.get("cost")?,
        currency: row.get("currency")?,
        resolution: row.get("resolution")?,
        compares: row.get("compares")?,
    })
}

pub fn usage(db: &Connection, reader: &str, now: i64) -> Result<Vec<Receipt>> {
    let sql = format!(
        "WITH recent AS (
            SELECT rowid FROM ai_operation WHERE principal_id=?1 AND started_at>=?2
            ORDER BY started_at DESC,rowid DESC LIMIT 20
        ), review AS (
            SELECT rowid FROM ai_operation WHERE principal_id=?1 AND started_at>=?2
                AND state='unknown' AND charge<>'none' AND resolution IS NULL
            ORDER BY started_at DESC,rowid DESC LIMIT 20
        )
        SELECT {RECEIPT} FROM ai_operation
        WHERE rowid IN (SELECT rowid FROM recent UNION SELECT rowid FROM review)
        ORDER BY started_at DESC,rowid DESC"
    );
    let mut statement = db.prepare(&sql)?;
    let rows = statement.query_map(params![reader, now - RETENTION], receipt)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn find(db: &Connection, reader: &str, id: &str) -> Result<Option<Receipt>> {
    Ok(db
        .query_row(
            &format!("SELECT {RECEIPT} FROM ai_operation WHERE principal_id=? AND id=?"),
            params![reader, id],
            receipt,
        )
        .optional()?)
}

pub fn reconcilable(db: &Connection, reader: &str, id: &str) -> Result<Option<(String, String)>> {
    Ok(db
        .query_row(
            "SELECT provider,reference FROM ai_operation
             WHERE principal_id=? AND id=? AND state='unknown' AND charge='unknown' AND resolution IS NULL
                 AND provider IS NOT NULL AND reference IS NOT NULL",
            params![reader, id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Resolution {
    pub not_charged: bool,
}

pub fn resolve(db: &Connection, reader: &str, id: &str, not_charged: bool) -> Result<Receipt> {
    let updated = db.execute(
        "UPDATE ai_operation SET resolution=? WHERE principal_id=? AND id=? AND state='unknown' AND charge<>'none'",
        params![not_charged.then_some("not_charged"), reader, id],
    )?;
    if updated != 1 {
        return Err(Error::Failure("intelligence_conflict"));
    }
    find(db, reader, id)?.ok_or(Error::Failure("intelligence_conflict"))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Limits {
    pub daily: Option<i64>,
    pub monthly: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cost {
    pub currency: String,
    pub amount: i64,
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub day: i64,
    pub month: i64,
    pub limits: Limits,
    pub uncertain: i64,
    pub costs: Vec<Cost>,
    pub unpriced: i64,
    pub spend: Vec<consents::Spend>,
}

pub fn summary<C: crate::Config>(db: &Connection, reader: &str, now: i64) -> Result<Summary> {
    let permissions =
        <C::Permissions as wordperch_accounts_api::permissions::Permissions<wordperch_store::Sqlite>>::read(
            db, reader,
        )?;
    let (day, month, uncertain, unpriced) = db.query_row(
        "SELECT
            COALESCE(SUM(started_at>?2),0),
            COUNT(*),
            COALESCE(SUM(state='unknown' AND charge<>'none'),0),
            COALESCE(SUM(charge='unknown' OR (charge IN ('estimate','confirmed') AND cost IS NULL)),0)
        FROM ai_operation
        WHERE principal_id=?1 AND started_at>?3 AND state<>'refused' AND resolution IS NULL",
        params![reader, now - DAY, now - MONTH],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    let mut statement = db.prepare(
        "SELECT currency,charge='estimate',SUM(cost) FROM ai_operation
         WHERE principal_id=? AND started_at>? AND charge IN ('estimate','confirmed') AND cost IS NOT NULL
             AND currency IS NOT NULL AND resolution IS NULL
         GROUP BY currency,charge='estimate' ORDER BY currency,2",
    )?;
    let costs = statement
        .query_map(params![reader, now - MONTH], |row| {
            Ok(Cost {
                currency: row.get(0)?,
                amount: row.get(2)?,
                estimated: row.get::<_, i64>(1)? != 0,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Summary {
        day,
        month,
        limits: Limits {
            daily: permissions.daily_requests,
            monthly: permissions.monthly_requests,
        },
        uncertain,
        costs,
        unpriced,
        spend: consents::windows(db, reader, now - DAY)?,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct ReaderUsage {
    pub reader: String,
    pub name: String,
    pub usage: Summary,
}

pub fn readers<C: crate::Config>(db: &Connection, now: i64) -> Result<Vec<ReaderUsage>> {
    let source: Option<String> = db
        .query_row(
            "SELECT c.id FROM library_connection c JOIN library_active_source a ON a.connection_id=c.id
             WHERE a.singleton=1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    let Some(source) = source else { return Ok(Vec::new()) };
    let mut statement =
        db.prepare("SELECT id,name FROM library_reader WHERE connection_id=? ORDER BY name COLLATE NOCASE,id")?;
    let readers: Vec<(String, String)> = statement
        .query_map([source], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    readers
        .into_iter()
        .map(|(id, name)| {
            let mut usage = summary::<C>(db, &id, now)?;
            usage.spend.clear();
            Ok(ReaderUsage {
                reader: id,
                name,
                usage,
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Privacy {
    pub revision: i64,
    pub private: bool,
}

pub fn privacy(db: &Connection, reader: &str, book: &str) -> Result<Privacy> {
    Ok(db
        .query_row(
            "SELECT revision,private FROM ai_book_policy WHERE principal_id=? AND book_id=?",
            params![reader, book],
            |row| {
                Ok(Privacy {
                    revision: row.get(0)?,
                    private: row.get::<_, i64>(1)? != 0,
                })
            },
        )
        .optional()?
        .unwrap_or(Privacy {
            revision: 0,
            private: false,
        }))
}

pub fn set_privacy(db: &Connection, reader: &str, book: &str, change: &Privacy) -> Result<Privacy> {
    if privacy(db, reader, book)?.revision != change.revision {
        return Err(Error::Failure("intelligence_conflict"));
    }
    let changed = db.execute(
        "INSERT INTO ai_book_policy VALUES(?,?,?,1)
         ON CONFLICT(principal_id,book_id) DO UPDATE SET private=excluded.private,revision=revision+1 WHERE revision=?",
        params![reader, book, change.private, change.revision],
    )?;
    if changed != 1 {
        return Err(Error::Failure("intelligence_conflict"));
    }
    privacy(db, reader, book)
}
