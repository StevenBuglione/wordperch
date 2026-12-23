use rusqlite::{Connection, OptionalExtension as _, params};
use wordperch_harness_api::{Supplied, VendorQuestion};
use wordperch_store::Result;

pub use wordperch_intelligence_api::providers::accounts::{Answer, Asked};

pub fn version(supplied: &Supplied) -> Option<String> {
    let question = supplied.supply.question.as_ref()?;
    let pages = supplied
        .voice
        .as_ref()?
        .terminal
        .as_ref()
        .map(|terminal| &terminal.pages)?;
    let supply = &supplied.supply;
    let written = serde_json::json!([supply.name, supply.vendor, question, pages]).to_string();
    Some(wordperch_agents::sha256(written.as_bytes()))
}

pub fn asked(supplied: &Supplied, version: String, answer: Answer) -> Option<Asked> {
    let VendorQuestion { points, links, choice } = supplied.supply.question.as_ref()?;
    Some(Asked {
        version,
        vendor: supplied.supply.vendor.clone(),
        points: points.clone(),
        links: links
            .iter()
            .map(|link| (link.label.clone(), link.address.clone()))
            .collect(),
        label: choice.label.clone(),
        about: choice.about.clone(),
        reach: choice.reach.clone(),
        answer,
    })
}

pub fn held(db: &Connection, reader: &str, provider: &str, version: &str) -> Result<Option<(bool, Answer)>> {
    let row = db.query_row(
        "SELECT choice,state FROM reader_ai_answer WHERE principal_id=? AND provider=? AND question=?",
        params![reader, provider, version],
        |row| Ok((row.get::<_, bool>(0)?, row.get::<_, String>(1)?)),
    );
    Ok(row.optional()?.map(|(choice, state)| {
        let answer = match state.as_str() {
            "passed" => Answer::Passed(choice),
            "elsewhere" => Answer::Elsewhere,
            _ => Answer::Given(choice),
        };
        (choice, answer)
    }))
}

pub fn give(db: &Connection, reader: &str, provider: &str, version: &str, choice: bool, now: i64) -> Result<()> {
    db.execute(
        "INSERT INTO reader_ai_answer(principal_id,provider,question,choice,state,answered_at) VALUES(?,?,?,?,'given',?)
         ON CONFLICT(principal_id,provider) DO UPDATE SET question=excluded.question,choice=excluded.choice,
         state=excluded.state,answered_at=excluded.answered_at",
        params![reader, provider, version, choice, now],
    )?;
    Ok(())
}

pub fn settle(db: &Connection, reader: &str, provider: &str, version: &str, passed: bool) -> Result<()> {
    let sql = if passed {
        "UPDATE reader_ai_answer SET state='passed' WHERE principal_id=? AND provider=? AND question=?"
    } else {
        "UPDATE reader_ai_answer SET state='elsewhere' WHERE principal_id=? AND provider=? AND question=? AND \
         state='given'"
    };
    db.execute(sql, params![reader, provider, version])?;
    Ok(())
}

pub fn forget(db: &Connection, reader: &str, provider: &str) -> Result<()> {
    db.execute(
        "DELETE FROM reader_ai_answer WHERE principal_id=? AND provider=?",
        params![reader, provider],
    )?;
    Ok(())
}
