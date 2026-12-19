use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Serialize;
use wordperch_store::{Error, Result};

pub use crate::gate::CURRENCY;
pub use wordperch_intelligence_api::consents::Bounds;
pub use wordperch_intelligence_api::consents::Change;
use wordperch_intelligence_api::consents::MAXIMUM;
pub use wordperch_intelligence_api::consents::Spend;
pub use wordperch_intelligence_api::consents::{Consent, Terms};

struct Known {
    id: &'static str,
    label: &'static str,
    recipients: &'static [&'static str],
    data_handling: &'static str,
    cost: &'static str,
    keys_page: &'static str,
    metered: bool,
    limits_page: Option<&'static str>,
}

const KNOWN: [Known; 2] = [
    Known {
        id: "openrouter",
        label: "OpenRouter",
        recipients: &["openrouter.ai"],
        data_handling: "The passages go through OpenCode to OpenRouter and the one endpoint WordPerch names. Your key \
                        stays in your vault on this server and never enters OpenCode.",
        cost: "With Free models only on, WordPerch checks that the endpoint's every price is zero before sending. \
               Turned off, a zero-retention endpoint answers from your own credits, within the limits you set. A key \
               without a credit limit is refused.",
        keys_page: "https://openrouter.ai/settings/keys",
        metered: true,
        limits_page: None,
    },
    Known {
        id: "openai",
        label: "OpenAI API",
        recipients: &["api.openai.com"],
        data_handling: "The passage goes to OpenAI's API with storage off. Your API organization's data settings apply.",
        cost: "Billed to your own OpenAI API account at OpenAI's prices. WordPerch and your household pay nothing.",
        keys_page: "https://platform.openai.com/api-keys",
        metered: false,
        limits_page: Some("https://platform.openai.com/settings/organization/limits"),
    },
];

fn known(provider: &str) -> Result<&'static Known> {
    KNOWN
        .iter()
        .find(|k| k.id == provider)
        .ok_or(Error::Failure("ai_provider_not_found"))
}

const DEFAULT: Bounds = Bounds {
    per_task: 20_000,
    daily: 200_000,
};

pub fn terms(db: &Connection, reader: &str, provider: &str) -> Result<Terms> {
    let entry = known(provider)?;
    Ok(Terms {
        provider: provider.to_owned(),
        label: entry.label,
        recipients: entry.recipients,
        data_handling: entry.data_handling,
        cost: entry.cost,
        keys_page: entry.keys_page,
        metered: entry.metered,
        limits_page: entry.limits_page,
        currency: CURRENCY,
        defaults: DEFAULT,
        consent: read(db, reader, provider)?,
    })
}

pub fn read(db: &Connection, reader: &str, provider: &str) -> Result<Option<Consent>> {
    Ok(db
        .query_row(
            "SELECT per_task,daily,currency,accepted_at,revision FROM reader_spend_consent
             WHERE principal_id=? AND provider=?",
            params![reader, provider],
            |row| {
                Ok(Consent {
                    provider: provider.to_owned(),
                    per_task: row.get(0)?,
                    daily: row.get(1)?,
                    currency: row.get(2)?,
                    accepted_at: row.get(3)?,
                    revision: row.get(4)?,
                })
            },
        )
        .optional()?)
}

pub fn accept(db: &Connection, reader: &str, provider: &str, change: &Change, now: i64) -> Result<Consent> {
    let entry = known(provider)?;
    let bounds = match (change.per_task, change.daily) {
        (Some(per_task), Some(daily)) => Some(Bounds { per_task, daily }),
        _ => None,
    };
    if entry.metered != bounds.is_some()
        || bounds.is_some_and(|b| !b.valid())
        || (bounds.is_none() && (change.per_task.is_some() || change.daily.is_some()))
    {
        return Err(Error::Failure("intelligence_spend_invalid"));
    }
    let (per_task, daily) = (bounds.map(|b| b.per_task), bounds.map(|b| b.daily));
    let updated = match change.revision {
        None => db.execute(
            "INSERT OR IGNORE INTO reader_spend_consent(principal_id,provider,per_task,daily,currency,accepted_at,revision)
             VALUES(?,?,?,?,?,?,1)",
            params![reader, provider, per_task, daily, CURRENCY, now],
        )?,
        Some(revision) => db.execute(
            "UPDATE reader_spend_consent SET per_task=?,daily=?,accepted_at=?,revision=revision+1
             WHERE principal_id=? AND provider=? AND revision=?",
            params![per_task, daily, now, reader, provider, revision],
        )?,
    };
    if updated != 1 {
        return Err(Error::Failure("intelligence_conflict"));
    }
    read(db, reader, provider)?.ok_or(Error::Failure("intelligence_conflict"))
}

pub fn withdraw(db: &Connection, reader: &str, provider: &str) -> Result<()> {
    known(provider)?;
    db.execute(
        "DELETE FROM reader_spend_consent WHERE principal_id=? AND provider=?",
        params![reader, provider],
    )?;
    Ok(())
}

pub fn windows(db: &Connection, reader: &str, since: i64) -> Result<Vec<Spend>> {
    let mut statement = db.prepare(
        "SELECT provider,per_task,daily,currency FROM reader_spend_consent
         WHERE principal_id=? AND per_task IS NOT NULL ORDER BY provider",
    )?;
    let rows: Vec<(String, i64, i64, String)> = statement
        .query_map([reader], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get::<_, Option<i64>>(2)?.unwrap_or(0),
                row.get(3)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .filter(|(provider, ..)| known(provider).is_ok())
        .map(|(provider, per_task, daily, currency)| {
            Ok(Spend {
                spent: crate::gate::spent(db, reader, &provider, since)?,
                provider,
                currency,
                per_task,
                daily,
            })
        })
        .collect()
}
