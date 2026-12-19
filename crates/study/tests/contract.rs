#![expect(clippy::unwrap_used, reason = "a database that cannot be made fails the test")]

use rusqlite::Connection;
use wordperch_core::reading::reach::ConfirmedReach;
use wordperch_store::{Sqlite, migrations};
use wordperch_study::Study;
use wordperch_study_api::reading::Reading;
use wordperch_study_api::study_contract;

const SEED: &str = r#"
INSERT INTO library_connection(id, base_url) VALUES('source', 'https://library.invalid');
INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
    ('reader', 'source', 'u1', 'Ada', x'00', 1),
    ('other', 'source', 'u2', 'Bo', x'00', 1),
    ('inactive', 'source', 'u3', 'Cy', x'00', 0);
INSERT INTO library_series(id) VALUES('series');
INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('edition', 'series', 'sha', 'v1');
INSERT INTO reading_resource(edition_id, href, text, sha256) VALUES('edition', 'c1.xhtml', 'The lantern burned.', 'sha');
INSERT INTO study_prompt_job(id, principal_id, owner_session, edition_id, href, profile, operation, state, result,
    reason, expires_at, lease_until, created_at) VALUES
    ('answered', 'reader', x'00', 'edition', 'c1.xhtml', 'local', 'op-answered', 'succeeded',
        '{"question":"Why does the lantern stay lit?","quote":"The lantern burned.","href":"c1.xhtml","start":0,"end":0}',
        NULL, 10000, NULL, 100),
    ('beyond-reach', 'reader', x'00', 'edition', 'c1.xhtml', 'local', 'op-beyond', 'succeeded',
        '{"question":"What waits past the harbour?","quote":"burned","href":"c1.xhtml","start":12,"end":18}',
        NULL, 10000, NULL, 200),
    ('queued', 'reader', x'00', 'edition', 'c1.xhtml', 'local', 'op-queued', 'queued', NULL, NULL, 10000, NULL, 300),
    ('running', 'reader', x'00', 'edition', 'c1.xhtml', 'local', 'op-running', 'running', NULL, NULL, 10000, 500, 400);
INSERT INTO local_provider_grant(principal_id, profile, granted_at, can_schedule) VALUES('reader', 'local', 100, 0);
INSERT INTO metadata_schedule(id, principal_id, etag, rule, local_time, zone_id, recipe, language, visibility,
    provider_profile, paused, next_run_utc, created_at, updated_at) VALUES
    ('schedule', 'reader', 'etag', 'daily', '09:30', 'UTC', 'chapter_summary', 'en', 'private', 'local', 0, 1200,
        100, 100);
INSERT INTO metadata_schedule_item(schedule_id, series_id) VALUES('schedule', 'series');
INSERT INTO metadata_batch(id, principal_id, operation_id, request_hash, recipe, language, visibility,
    provider_profile, schedule_id, created_at) VALUES
    ('batch', 'reader', 'op-batch', 'hash', 'chapter_summary', 'en', 'private', 'local', 'schedule', 100);
INSERT INTO metadata_job(id, batch_id, principal_id, series_id, recipe, language, visibility, provider_profile,
    state, reason, created_at, updated_at) VALUES
    ('metadata-queued', 'batch', 'reader', 'series', 'chapter_summary', 'en', 'private', 'local', 'queued', NULL,
        100, 100),
    ('metadata-failed', 'batch', 'reader', 'series', 'chapter_summary', 'en', 'private', 'local', 'failed',
        'provider_failed', 101, 101);
"#;

fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch(SEED).unwrap();
    db
}

struct NothingRead;

impl Reading<Sqlite> for NothingRead {
    fn confirmed_reach(_: &Connection, _: &str, _: &str) -> wordperch_store::Result<ConfirmedReach> {
        ConfirmedReach::of(Vec::new(), &[], |_| {
            Err(wordperch_store::Error::Failure("invalid_anchor"))
        })
    }

    fn evidence_text(db: &Connection, edition: &str, href: &str) -> wordperch_store::Result<String> {
        Ok(db.query_row(
            "SELECT text FROM reading_resource WHERE edition_id=? AND href=?",
            [edition, href],
            |row| row.get(0),
        )?)
    }
}

study_contract!(Sqlite, Study, NothingRead, fresh());
