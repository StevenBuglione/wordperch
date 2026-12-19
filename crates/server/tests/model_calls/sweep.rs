use crate::*;

#[test]
fn the_minute_sweep_ends_abandoned_requests_and_drops_old_receipts() {
    let (_dir, store) = store();
    let now = 1_797_300_000_i64;
    let rows = [
        ("abandoned", "openai", None, "estimate", now - 901, None),
        ("free", "openai", None, "none", now - 900, None),
        ("routed", "elsewhere", Some("openrouter"), "estimate", now - 1000, None),
        ("recent", "openai", None, "estimate", now - 899, None),
        ("unnamed", "elsewhere", None, "estimate", now - 1000, None),
        (
            "old",
            "openai",
            None,
            "none",
            now - gate::MONTH - 1,
            Some(now - gate::MONTH),
        ),
        (
            "kept",
            "openai",
            None,
            "none",
            now - gate::MONTH,
            Some(now - gate::MONTH + 1),
        ),
    ];
    store
        .write(|tx| {
            for (id, destination, provider, charge, started, finished) in rows {
                tx.execute(
                    "INSERT INTO ai_operation(principal_id,id,book_id,task,model,destination,state,started_at,finished_at,provider,charge)
                        VALUES('ann',?,'b1','ask','m',?,?,?,?,?,?)",
                    rusqlite::params![
                        id,
                        destination,
                        if finished.is_some() { "succeeded" } else { "started" },
                        started,
                        finished,
                        provider,
                        charge
                    ],
                )?;
            }
            gate::expire_receipts(tx, now)
        })
        .unwrap();
    let left: Vec<(String, String, String, Option<i64>)> = store
        .read(|db| {
            let mut statement = db.prepare("SELECT id,state,charge,finished_at FROM ai_operation ORDER BY id")?;
            let rows = statement
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?;
            Ok::<_, Error>(rows)
        })
        .unwrap();
    let row = |id: &str, state: &str, charge: &str, finished: Option<i64>| {
        (id.to_owned(), state.to_owned(), charge.to_owned(), finished)
    };
    assert_eq!(
        left,
        vec![
            row("abandoned", "unknown", "unknown", Some(now)),
            row("free", "unknown", "none", Some(now)),
            row("kept", "succeeded", "none", Some(now - gate::MONTH + 1)),
            row("recent", "started", "estimate", None),
            row("routed", "unknown", "unknown", Some(now)),
            row("unnamed", "started", "estimate", None),
        ]
    );
}
