//! A synthetic two-reader library as readers would have built it up across schema versions (#8, #11): the port of
//! the Kotlin server's test helper `ReaderHistory.kt`, with the same statements and facts. [`HISTORY`] says what to
//! write on each schema; [`FACTS`] read the reader's data back the same way on every schema that has it.
//! [`NOT_READER_DATA`] names the tables no fact reads, and why.
//!
//! Shared by the migration tests that walk the schema (`continuity.rs`, `interrupted.rs`), which include it with
//! `#[path]`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use rusqlite::Connection;
use rusqlite::types::Value;

/// One reader fact: what it is called, the first schema that holds it, and how to read it.
pub(crate) struct Fact {
    pub(crate) name: &'static str,
    pub(crate) since: u64,
    sql: Sql,
}

enum Sql {
    /// The same query on every schema.
    Same(&'static str),
    /// One query before schema `at`, another from it on, where a migration moved the data.
    Changed {
        at: u64,
        before: &'static str,
        after: &'static str,
    },
}

impl Fact {
    /// The query that reads this fact on schema `version`.
    pub(crate) fn sql(&self, version: u64) -> &'static str {
        match self.sql {
            Sql::Same(sql) => sql,
            Sql::Changed { at, before, after } => {
                if version < at {
                    before
                } else {
                    after
                }
            }
        }
    }
}

/// Rows as text: integers and text as they are, blobs in lower-case hex, `NULL` as `None`. Provider IDs became text
/// in V55; the value is what has to stay the same.
pub(crate) type Rows = Vec<Vec<Option<String>>>;

pub(crate) fn rows(db: &Connection, sql: &str) -> Rows {
    let mut statement = db.prepare(sql).unwrap_or_else(|e| panic!("{sql}: {e}"));
    let columns = statement.column_count();
    let rows = statement
        .query_map([], |row| {
            (0..columns)
                .map(|i| {
                    Ok(match row.get::<_, Value>(i)? {
                        Value::Null => None,
                        Value::Integer(n) => Some(n.to_string()),
                        Value::Real(x) => Some(x.to_string()),
                        Value::Text(t) => Some(t),
                        Value::Blob(b) => Some(b.iter().fold(String::new(), |mut hex, byte| {
                            let _ = write!(hex, "{byte:02x}");
                            hex
                        })),
                    })
                })
                .collect()
        })
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
    rows.collect::<Result<_, _>>().unwrap_or_else(|e| panic!("{sql}: {e}"))
}

/// Every fact schema `version` holds, by name.
pub(crate) fn read(db: &Connection, version: u64) -> BTreeMap<&'static str, Rows> {
    FACTS
        .iter()
        .filter(|fact| fact.since <= version)
        .map(|fact| (fact.name, rows(db, fact.sql(version))))
        .collect()
}

/// Writes what readers had written by the time schema `version` was current.
pub(crate) fn write(db: &Connection, version: u64) {
    for (_, statements) in HISTORY.iter().filter(|(at, _)| *at == version) {
        for sql in *statements {
            db.execute_batch(sql)
                .unwrap_or_else(|e| panic!("V{version}: {sql}: {e}"));
        }
    }
}

/// The tables the facts read.
pub(crate) fn checked() -> std::collections::BTreeSet<String> {
    let mut tables = std::collections::BTreeSet::new();
    for fact in FACTS {
        let words: Vec<&str> = fact.sql(u64::MAX).split_whitespace().collect();
        for pair in words.windows(2) {
            if pair[0].eq_ignore_ascii_case("FROM") || pair[0].eq_ignore_ascii_case("JOIN") {
                let table: String = pair[1]
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !table.is_empty() {
                    tables.insert(table);
                }
            }
        }
    }
    tables
}

/// What readers and the owner had written by the time each schema was current, household first, then reading.
/// Later updates are writes made after an upgrade.
pub(crate) const HISTORY: &[(u64, &[&str])] = &[
    (
        1,
        &[
            "INSERT INTO installation VALUES(1, 'installation-1', 'Owner')",
            "INSERT INTO installation_audit VALUES(1, 'claim-issued', 1690000000)",
        ],
    ),
    (
        2,
        &[
            "INSERT INTO library_connection(singleton, id, base_url) VALUES(1, 'kavita', 'https://library.test')",
            "INSERT INTO library_reader VALUES('alice', 'kavita', 7, 'Alice', X'A1A1', 1), ('bob', 'kavita', 8, 'Bob', X'B0B0', 1)",
            "INSERT INTO reader_session VALUES(X'01', 'alice', 4102444800)",
            "INSERT INTO library_series VALUES('harbor', 'kavita', 1), ('night', 'kavita', 2)",
        ],
    ),
    (
        3,
        &[
            "INSERT INTO reading_edition VALUES('harbor-e', 'harbor', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'epub-text-v1'), ('night-e', 'night', 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', 'epub-text-v1')",
        ],
    ),
    (
        4,
        &[
            "INSERT INTO reading_resource VALUES('harbor-e', 'c1.xhtml', 'The harbor at dawn.', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'), ('night-e', 'c2.xhtml', 'Night crossing.', 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb')",
            "INSERT INTO reading_checkpoint VALUES('alice', 'harbor-e', 'c1.xhtml', 120, 4), ('bob', 'night-e', 'c2.xhtml', 33, 2)",
        ],
    ),
    (
        6,
        &["INSERT INTO reader_invitation VALUES(zeroblob(32), 'kavita', 'carol', 4102444800)"],
    ),
    (
        9,
        &[
            "INSERT INTO confirmed_reading_range VALUES('alice', 'harbor-e', 'c1.xhtml', 0, 120), ('bob', 'night-e', 'c2.xhtml', 0, 33)",
        ],
    ),
    (
        15,
        &[
            r"INSERT INTO saved_study_note(id, principal_id, edition_id, href, source_job, content, created_at)
            VALUES('study-1', 'alice', 'harbor-e', 'c1.xhtml', 'job-1', 'Why does the harbor wake first?', 1700000000)",
        ],
    ),
    (
        16,
        &[r#"INSERT INTO edition_metadata VALUES('harbor-e', '{"title":"Harbor Other"}')"#],
    ),
    (19, &["INSERT INTO legacy_bookmark_receipt VALUES('legacy-1', X'01')"]),
    (
        20,
        &[
            "INSERT INTO study_note_revision VALUES('study-1', 2, 'Because the boats leave early.', 'op-1', 'reflect', 1700000100, NULL)",
        ],
    ),
    (
        24,
        &[r#"INSERT INTO legacy_note_receipt VALUES('legacy-2', X'02', 'study-1', '[{"revision":1}]')"#],
    ),
    (
        26,
        &[
            "INSERT INTO enrichment_curator_grant VALUES('alice', 1690000100)",
            r"INSERT INTO enrichment_field_revision(id, edition_id, audience, owner_principal_id, field_key, revision, origin, value_text, review_state, created_at)
                VALUES('field-1', 'harbor-e', 'private', 'alice', 'summary', 1, 'human', 'A harbor wakes.', 'published', 1690000200)",
            r"INSERT INTO metadata_schedule(id, principal_id, etag, rule, local_time, zone_id, recipe, language, visibility, provider_profile, created_at, updated_at)
                VALUES('schedule-1', 'alice', 'etag-1', 'weekly', '06:00', 'UTC', 'chapter_summary', 'en', 'private', 'local', 1690000300, 1690000300)",
            "INSERT INTO metadata_schedule_item VALUES('schedule-1', 'harbor', 'harbor-e', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa')",
            r"INSERT INTO metadata_batch(id, principal_id, operation_id, request_hash, recipe, language, visibility, provider_profile, schedule_id, created_at)
                VALUES('batch-1', 'alice', 'batch-op-1', 'hash-1', 'chapter_summary', 'en', 'private', 'local', 'schedule-1', 1690000400)",
            r"INSERT INTO metadata_job(id, batch_id, principal_id, series_id, edition_id, recipe, language, visibility, provider_profile, state, created_at, updated_at)
                VALUES('job-1', 'batch-1', 'alice', 'harbor', 'harbor-e', 'chapter_summary', 'en', 'private', 'local', 'succeeded', 1690000400, 1690000500)",
            "INSERT INTO metadata_schedule_occurrence VALUES('schedule-1', 1690000400, 'batch-1', 0, 1690000400)",
            r#"INSERT INTO metadata_unbound_import VALUES('unbound-1', 'alice', 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', 'epub-text-v1', '{"fields":{}}', 1690000700)"#,
        ],
    ),
    (
        27,
        &[
            "INSERT INTO legacy_markdown_note VALUES('markdown-1', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'alice', 'legacy-note-1', 'Notes/harbor.md', 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', '# Harbor', 'imported', 1690000800)",
            "INSERT INTO legacy_board VALUES('board-1', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'alice', 'legacy-board-1', '{}', NULL, NULL, 1690000801)",
            "INSERT INTO legacy_recording VALUES('recording-1', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'alice', 'legacy-recording-1', '{}', 'imported', NULL, 0, 1690000802)",
        ],
    ),
    (
        28,
        &[
            "INSERT INTO vault_sync_file VALUES('alice', 'study-1', 'Study/harbor.md', 1, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 1690000900)",
            r"INSERT INTO vault_sync_conflict(id, principal_id, note_id, conflict_path, reason, base_revision, server_revision, local_content, local_sha256, created_at)
                VALUES('conflict-1', 'alice', 'study-1', 'Study/harbor (conflict).md', 'edited on both', 1, 2, 'Local text.', 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', 1690000901)",
        ],
    ),
    (
        29,
        &[
            r"INSERT INTO legacy_client_outbox(id, principal_id, origin_label, edition_sha256, payload_sha256, payload_json, created_at)
            VALUES('outbox-1', 'bob', 'Old phone', 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', '{}', 1690001000)",
        ],
    ),
    (
        30,
        &[
            r#"INSERT INTO plugin_installation VALUES('plugin.example', 1, '[]', '{"shelf":"top"}', 1690001100)"#,
            "INSERT INTO plugin_storage VALUES('plugin.example', 'last-run', '2026-01-01', 1690001100)",
        ],
    ),
    (31, &["INSERT INTO server_setting VALUES('library_policy', 'closed')"]),
    (
        33,
        &[
            r"INSERT INTO catalog_series(connection_id, upstream_id, library_id, name, sort_name, added_at, changed_at, book_count, seen)
                VALUES('kavita', 1, 3, 'Harbor Other', 'harbor other', '2026-01-01', '2026-01-01', 1, 1),
                      ('kavita', 2, 4, 'Night Crossing', 'night crossing', '2026-01-02', '2026-01-02', 1, 1)",
            r"INSERT INTO catalog_book(connection_id, upstream_series, upstream_chapter, book_id, position, title, sort_title, added_at)
                VALUES('kavita', 1, 0, 'harbor', 0, 'Harbor Other', 'harbor other', '2026-01-01'),
                      ('kavita', 2, 0, 'night', 0, 'Night Crossing', 'night crossing', '2026-01-02')",
            "INSERT INTO catalog_progress VALUES('alice', 'kavita', 1, 0, 14, '2026-02-01'), ('bob', 'kavita', 2, 0, 5, NULL)",
        ],
    ),
    (
        34,
        &[
            r"INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at)
            VALUES('highlight-1', 'alice', 'harbor', 'harbor-e', 'c1.xhtml', 4, 10, 'harbor', '', 1, 1700000200, 1700000200),
                  ('note-1', 'alice', 'harbor', 'harbor-e', 'c1.xhtml', 11, 18, 'at dawn', 'First light.', 1, 1700000201, 1700000201),
                  ('note-2', 'bob', 'night', 'night-e', 'c2.xhtml', 0, 5, 'Night', 'Cold.', 2, 1700000202, 1700000202)",
        ],
    ),
    (
        35,
        &["UPDATE reading_checkpoint SET utf16_offset=140, revision=5, saved_at=1700000300 WHERE principal_id='alice'"],
    ),
    (
        36,
        &[
            "INSERT INTO reader_preference VALUES('alice', 'theme', 'dark', 1690001200)",
            "INSERT INTO ask_history VALUES('ask-1', 'alice', 'harbor', 'Why dawn?', 3, 1690001201)",
            "INSERT INTO reader_feedback(id, principal_id, reader_name, kind, body, created_at) VALUES('feedback-1', 'bob', 'Bob', 'idea', 'More maps.', 1690001202)",
        ],
    ),
    (
        38,
        &[
            "INSERT INTO reader_book_mark VALUES('alice', 'night', 'next', 1700000400), ('bob', 'harbor', 'finished', 1700000401)",
        ],
    ),
    (
        39,
        &["INSERT INTO reader_book_rating VALUES('bob', 'harbor', 'loved', 1700000402)"],
    ),
    (
        40,
        &[
            r"INSERT INTO reader_bookmark(id, principal_id, book_id, edition_id, href, utf16_offset, excerpt, chapter, created_at)
            VALUES('bookmark-1', 'alice', 'harbor', 'harbor-e', 'c1.xhtml', 140, 'The harbor', 1, 1700000500)",
        ],
    ),
    (
        41,
        &[
            r"INSERT INTO push_device(principal_id, device_id, session_verifier, device_name, transport, endpoint, pushed_through, created_at, updated_at)
            VALUES('alice', 'device-1', X'02', 'Alice phone', 'webpush', 'https://push.test/1', 0, 1690001250, 1690001250)",
        ],
    ),
    (
        43,
        &[
            "UPDATE reader_feedback SET reply='Noted.', reply_up_to=1, updated_at=1690001300 WHERE id='feedback-1'",
            "INSERT INTO reader_inbox_item VALUES('inbox-1', 'bob', 'reply', 'Reply', 'Noted.', 'feedback-1', NULL, NULL, 1690001300)",
        ],
    ),
    (
        44,
        &[
            "UPDATE reading_checkpoint SET utf16_offset=40, revision=3, saved_at=1700000600, saved_by='tv' WHERE principal_id='bob'",
        ],
    ),
    (
        45,
        &[
            "INSERT INTO note_draft VALUES('draft-1', 'alice', 'harbor', 'harbor-e', 'c1.xhtml', 20, 30, 'boats', 'Offline thought', 1, 'phone', 1700000700)",
        ],
    ),
    (
        47,
        &[
            "INSERT INTO note_suggestion VALUES('suggestion-1', 'alice', 'merge', 'note-1', 'highlight-1', NULL, 'open', 1700000810, NULL)",
            "INSERT INTO reader_note_absorbed VALUES('absorbed-1', 'alice', 'note-1')",
            r"INSERT INTO reader_note_revision(note_id, revision, principal_id, edition_id, href, start_offset, end_offset, quote, body, chapter, reason, absorbed, created_at)
                VALUES('note-1', 1, 'alice', 'harbor-e', 'c1.xhtml', 11, 18, 'at dawn', 'First light.', 1, 'edit', NULL, 1700000800)",
            "UPDATE reader_note SET body='First light, then gulls.', revision=2, updated_at=1700000800 WHERE id='note-1'",
        ],
    ),
    (
        48,
        &[r#"INSERT INTO reader_study VALUES('alice', 'harbor', 'harbor-e', 2, '{"phase":"review","answered":3}')"#],
    ),
    (
        49,
        &[
            r#"INSERT INTO ai_preference VALUES('alice', 1, '{"enabled":false}')"#,
            "INSERT INTO ai_book_policy VALUES('alice', 'night', 1, 1)",
        ],
    ),
    (
        50,
        &[
            r"INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at)
                VALUES('card-1', 'alice', 'harbor', 'harbor-e', 'c1.xhtml', 30, 40, 'gulls', 'Who calls first?' || char(10,10) || 'The gulls.' || char(10,10) || '#flashcard', 1, 1700000900, 1700000900)",
            "UPDATE ai_card_review SET revision=2, streak=2, due_at=1700086400 WHERE note_id='card-1'",
            "INSERT INTO ai_card_action SELECT 'alice', 'grade-1', id, 2, 1, 1700000950 FROM ai_card_review WHERE note_id='card-1'",
        ],
    ),
    (
        52,
        &[
            "INSERT INTO reader_permission VALUES('bob', NULL, 1, 0, 1, 0, 1700001100)",
            "INSERT INTO reader_oidc_identity VALUES('https://id.test', 'subject-alice', 'alice', 'reader', 1700001101, NULL)",
        ],
    ),
    (
        54,
        &[
            "INSERT INTO reader_vault_key VALUES('alice', X'5EA1ED', 1700001000)",
            r"INSERT INTO reader_credential(handle, principal_id, kind, provider, method, label, ciphertext, created_at, updated_at)
                VALUES('credential-1', 'alice', 'intelligence', 'openrouter', 'api_key', 'Study key', X'C1F3', 1700001000, 1700001000)",
            r"INSERT INTO credential_audit(principal_id, handle, kind, provider, action, actor, occurred_at)
                VALUES('alice', 'credential-1', 'intelligence', 'openrouter', 'linked', 'reader', 1700001000)",
        ],
    ),
    (
        55,
        &[
            "INSERT INTO work_alias VALUES('harbor-old', 'harbor')",
            "INSERT INTO work_link_decision VALUES('harbor', 'night', 'different', 'alice', 1700001200)",
        ],
    ),
    (
        57,
        &["INSERT INTO reader_chapter_completion VALUES('alice', 'harbor-e', 'c1.xhtml', 1700001300, 'focus')"],
    ),
    (
        58,
        &[
            "INSERT INTO reading_app_password VALUES('app-1', 'bob', 'E-reader', 'bob-ereader', X'0B0B', 1700001400, NULL, NULL)",
            "INSERT INTO reading_app_download(principal_id, password_id, book_id, title, downloaded_at) VALUES('bob', 'app-1', 'night', 'Night Crossing', 1700001401)",
        ],
    ),
    (
        61,
        &[
            "INSERT INTO agent_token VALUES('agent-1', 'alice', 'Desk assistant', 'Q2xk', X'0C0C', 1, 1700001500, NULL, NULL)",
            "INSERT INTO agent_activity(principal_id, token_id, tool, book_id, summary, chars, at) VALUES('alice', 'agent-1', 'create_note', 'harbor', 'Added a note in Harbor', 0, 1700001501)",
        ],
    ),
    (
        62,
        &[
            "INSERT INTO library_connection(id, generation, base_url) VALUES('shelf', NULL, 'folder:/srv/books')",
            "INSERT INTO library_member VALUES('shelf', 'shelf', 'Shelf', 'folder', 1, 1, X'5E5E', 1700001600)",
        ],
    ),
    (
        63,
        &[
            "INSERT INTO plugin_registry VALUES('reg-1', 'Stand-in', 'https://registry.test/index.json', 1700001700)",
            "INSERT INTO plugin_registry_key VALUES('reg-1', '0123456789abcdef', zeroblob(32), 1700001700)",
            "INSERT INTO plugin_registry_install VALUES('plugin.example', 'reg-1', 'https://registry.test/index.json', '1.0.0', '0000000000000000000000000000000000000000000000000000000000000000', '0123456789abcdef', 'Fixture Press', '[]', 1700001701)",
            "INSERT INTO plugin_reader_choice VALUES('alice', 'plugin.example', 1700001702)",
        ],
    ),
    (
        64,
        &["INSERT INTO offline_access VALUES('alice', 'harbor', 'Harbor Lights', 1700001500)"],
    ),
    (
        65,
        &[
            r"INSERT INTO reader_spend_consent(principal_id, provider, per_task, daily, currency, accepted_at, revision)
            VALUES('alice', 'openrouter', 20000, 200000, 'USD', 1700001500, 2), ('bob', 'openai', NULL, NULL, 'USD', 1700001501, 1)",
        ],
    ),
    (
        67,
        &[
            r#"INSERT INTO home_date VALUES('date-0000abcd', 'Book club', '2026-03-02', '2026-03-09', '["mystery"]', 1700001600)"#,
            r#"INSERT INTO home_setting VALUES(1, '{"ai":true,"frozen":"2026-03-03","off":["summer"],"pinned":"date-0000abcd"}')"#,
        ],
    ),
    (
        68,
        &[
            r#"INSERT INTO automation(id, principal_id, target, label, events, config, paused, created_at, updated_at, last_state, last_at, last_detail, secret)
            VALUES('auto-1', 'alice', 'webhook', 'Book club', '["book.finished"]', '{"url":"https://hooks.test/club"}', 0, 1700001800, 1700001800,
                'delivered', 1700001801, 'The webhook answered 200.', X'5EC4')"#,
        ],
    ),
    (
        69,
        &[
            "INSERT INTO reader_reading_time VALUES('alice', 'harbor', 472223, 1500000, 6000), ('bob', 'night', 472224, 600000, 2400)",
            "INSERT INTO reader_reading_goal VALUES('alice', 24, 30, 2, 1700001800), ('bob', NULL, 15, 1, 1700001801)",
        ],
    ),
    (
        70,
        &[r"INSERT INTO book_loan VALUES
            ('loan-0000000000000000000000000000001', 'harbor', 'alice', 'bob', 1700001700, 1703630500, 1, NULL, NULL),
            ('loan-0000000000000000000000000000002', 'night', 'alice', 'bob', 1700000000, 1701814400, 0, 1700500000, 'returned')"],
    ),
    (
        71,
        &[
            r"INSERT INTO reader_font VALUES('font-aaaaaaaa', 'alice', 'Harbor Serif', 'Italic', 400, 1, 0, 'woff2', 'harbor-italic.woff2', 'Latin', 12, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', X'000100000001000000000000', 1700001900),
            ('font-bbbbbbbb', 'bob', 'Night Sans', 'Regular', 700, 0, 1, 'ttf', 'night.ttf', 'Latin,Han', 12, 'bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb', X'4F54544F0001000000000000', 1700001901)",
        ],
    ),
    (
        74,
        &[
            r#"INSERT INTO reader_shelf VALUES
                ('shelf-aaaaaaaaaaaaaaaa', 'alice', 'collection', 'Harbor evenings', 'For winding down', NULL, 'manual', 1, 1, 0, 1700002000, 1700002100),
                ('shelf-bbbbbbbbbbbbbbbb', 'alice', 'smart', 'Short mysteries', NULL, '{"genres":["Mystery"],"maxHours":4.0}', 'title', 0, 0, 1, 1700002001, 1700002001)"#,
            "INSERT INTO reader_shelf_book VALUES('alice', 'shelf-aaaaaaaaaaaaaaaa', 'night', 0, 1700002100), ('alice', 'shelf-aaaaaaaaaaaaaaaa', 'harbor', 1, 1700002100)",
        ],
    ),
    (
        78,
        &[
            r#"INSERT INTO api_key(id, principal_id, kind, label, hint, verifier, scopes, libraries, created_at, expires_at) VALUES('key-1', 'alice', 'script', 'Journal sync', 'Wx9z', X'0D0D', 'notes:read notes:write', '["1"]', 1700002000, 1800000000)"#,
            "INSERT INTO api_key(id, principal_id, kind, label, hint, verifier, scopes, created_at) VALUES('key-2', NULL, 'script', 'Monitoring', 'Pq7r', X'0E0E', 'admin', 1700002001)",
            "INSERT INTO api_key_use(key_id, principal_id, method, path, status, at) VALUES('key-1', 'alice', 'POST', '/api/v2/books/harbor/notes', 201, 1700002002), ('key-2', NULL, 'GET', '/api/v2/admin/overview', 200, 1700002003)",
        ],
    ),
    (
        79,
        &[
            "UPDATE library_member SET reader_accounts=1 WHERE connection_id='shelf'",
            "INSERT INTO library_member_account VALUES('alice', 'shelf', '42', 'alice-at-the-shelf', 1700002000)",
        ],
    ),
    (
        80,
        &[
            "INSERT INTO server_secret VALUES('oidc.client_secret', X'0A0B0C', 1700002000)",
            "INSERT INTO reader_sign_in_email VALUES('alice', 'alice@example.test', 1700002000)",
            r#"INSERT INTO oidc_group_permission VALUES('family', NULL, 1, 0, 1, 1, 1700002000), ('friends', '["1"]', 0, 0, 0, 1, 1700002000)"#,
            "UPDATE reader_permission SET set_by='groups' WHERE principal_id='bob'",
            r#"UPDATE reader_oidc_identity SET groups='["family"]' WHERE subject='subject-alice'"#,
        ],
    ),
    (
        83,
        &[
            r#"INSERT INTO ai_thread(id, principal_id, title, mode, book_id, book_title, pinned, archived, choice, created_at, updated_at, last_line)
            VALUES('thread-1', 'alice', 'Who wakes first?', 'ask', 'harbor', 'The Harbor', 1, 0, '{"account":"account:claude"}', 1700003000, 1700003100, 'The gulls')"#,
            r#"INSERT INTO ai_message(id, thread_id, principal_id, role, parts, text, task_id, provider, sent, elapsed_ms, scope, created_at, seq, context) VALUES
            ('message-1', 'thread-1', 'alice', 'reader', '[{"type":"text","text":"Who wakes first?"}]', 'Who wakes first?', NULL, NULL, NULL, NULL, NULL, 1700003000, 1, '[{"kind":"book","label":"The Harbor · up to Chapter 1"}]'),
            ('message-2', 'thread-1', 'alice', 'assistant', '[{"type":"text","text":"The gulls"}]', 'The gulls', 'op-2', NULL, NULL, 1400, '{"upToChapter":1}', 1700003100, 2, NULL)"#,
        ],
    ),
];
/// Each fact reads the same thing on every schema that has it.
pub(crate) const FACTS: &[Fact] = &[
    Fact {
        name: "readers",
        since: 2,
        sql: Sql::Same(
            "SELECT id, connection_id, upstream_id, name, hex(key_ciphertext), active FROM library_reader ORDER BY id",
        ),
    },
    Fact {
        name: "books",
        since: 2,
        sql: Sql::Changed {
            at: 55,
            before: "SELECT id, connection_id, upstream_id FROM library_series ORDER BY id",
            after: "SELECT s.id, c.connection_id, c.upstream_series FROM library_series s JOIN library_copy c ON c.work_id = s.id ORDER BY s.id",
        },
    },
    Fact {
        name: "editions",
        since: 3,
        sql: Sql::Same("SELECT id, series_id, source_sha256, text_version FROM reading_edition ORDER BY id"),
    },
    Fact {
        name: "places",
        since: 4,
        sql: Sql::Same(
            "SELECT principal_id, edition_id, href, utf16_offset, revision FROM reading_checkpoint ORDER BY 1, 2",
        ),
    },
    Fact {
        name: "place times",
        since: 35,
        sql: Sql::Same("SELECT principal_id, saved_at FROM reading_checkpoint ORDER BY 1"),
    },
    Fact {
        name: "place devices",
        since: 44,
        sql: Sql::Same("SELECT principal_id, saved_by FROM reading_checkpoint ORDER BY 1"),
    },
    Fact {
        name: "confirmed coverage",
        since: 9,
        sql: Sql::Same("SELECT * FROM confirmed_reading_range ORDER BY 1, 2, 3, 4"),
    },
    Fact {
        name: "study notes",
        since: 15,
        sql: Sql::Same(
            "SELECT id, principal_id, edition_id, href, source_job, content, created_at FROM saved_study_note ORDER BY id",
        ),
    },
    Fact {
        name: "study note revisions",
        since: 20,
        sql: Sql::Same("SELECT * FROM study_note_revision ORDER BY 1, 2"),
    },
    Fact {
        name: "library progress",
        since: 33,
        sql: Sql::Same("SELECT * FROM catalog_progress ORDER BY 1, 2, 3, 4"),
    },
    Fact {
        name: "notes and highlights",
        since: 34,
        sql: Sql::Same(
            r"SELECT id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at
            FROM reader_note ORDER BY id",
        ),
    },
    Fact {
        name: "note revisions",
        since: 47,
        sql: Sql::Same(
            "SELECT n.id, n.revision, r.revision, r.body FROM reader_note n LEFT JOIN reader_note_revision r ON r.note_id = n.id ORDER BY 1, 3",
        ),
    },
    Fact {
        name: "book marks",
        since: 38,
        sql: Sql::Same("SELECT * FROM reader_book_mark ORDER BY 1, 2, 3"),
    },
    Fact {
        name: "ratings",
        since: 39,
        sql: Sql::Same("SELECT * FROM reader_book_rating ORDER BY 1, 2"),
    },
    Fact {
        name: "bookmarks",
        since: 40,
        sql: Sql::Same("SELECT * FROM reader_bookmark ORDER BY id"),
    },
    Fact {
        name: "finished books",
        since: 43,
        sql: Sql::Same("SELECT * FROM reader_finish_event ORDER BY 1, 2, 3"),
    },
    Fact {
        name: "offline drafts",
        since: 45,
        sql: Sql::Same("SELECT * FROM note_draft ORDER BY id"),
    },
    Fact {
        name: "study state",
        since: 48,
        sql: Sql::Same("SELECT * FROM reader_study ORDER BY 1, 2"),
    },
    Fact {
        name: "card reviews",
        since: 50,
        sql: Sql::Same(
            "SELECT principal_id, note_id, note_revision, revision, streak, due_at FROM ai_card_review ORDER BY note_id",
        ),
    },
    Fact {
        name: "vault keys",
        since: 54,
        sql: Sql::Same("SELECT principal_id, hex(wrapped_key), created_at FROM reader_vault_key ORDER BY 1"),
    },
    Fact {
        name: "vault entries",
        since: 54,
        sql: Sql::Same(
            r"SELECT handle, principal_id, kind, provider, method, label, hex(ciphertext), state, expires_at, created_at, updated_at, last_used_at
            FROM reader_credential ORDER BY handle",
        ),
    },
    Fact {
        name: "vault audit",
        since: 54,
        sql: Sql::Same(
            "SELECT principal_id, handle, kind, provider, action, actor, occurred_at FROM credential_audit ORDER BY id",
        ),
    },
    Fact {
        name: "installation",
        since: 1,
        sql: Sql::Same("SELECT id, owner FROM installation"),
    },
    Fact {
        name: "installation audit",
        since: 1,
        sql: Sql::Same("SELECT * FROM installation_audit ORDER BY id"),
    },
    Fact {
        name: "library connection",
        since: 2,
        sql: Sql::Same("SELECT id, base_url FROM library_connection ORDER BY id"),
    },
    Fact {
        name: "active library",
        since: 8,
        sql: Sql::Same("SELECT * FROM library_active_source"),
    },
    Fact {
        name: "other libraries",
        since: 62,
        sql: Sql::Same(
            "SELECT connection_id, key, name, provider, position, enabled, hex(owner_link), added_at FROM library_member ORDER BY position",
        ),
    },
    Fact {
        name: "invitations",
        since: 6,
        sql: Sql::Same(
            "SELECT hex(token_verifier), connection_id, upstream_name, expires_at FROM reader_invitation ORDER BY 3",
        ),
    },
    Fact {
        name: "book metadata",
        since: 16,
        sql: Sql::Same("SELECT * FROM edition_metadata ORDER BY 1"),
    },
    Fact {
        name: "imported bookmark receipts",
        since: 19,
        sql: Sql::Same("SELECT operation, hex(review) FROM legacy_bookmark_receipt ORDER BY 1"),
    },
    Fact {
        name: "imported note history",
        since: 24,
        sql: Sql::Same("SELECT operation, hex(review), note_id, history_json FROM legacy_note_receipt ORDER BY 1"),
    },
    Fact {
        name: "metadata curators",
        since: 26,
        sql: Sql::Same("SELECT * FROM enrichment_curator_grant ORDER BY 1"),
    },
    Fact {
        name: "metadata edits",
        since: 26,
        sql: Sql::Same(
            r"SELECT id, edition_id, audience, owner_principal_id, field_key, revision, origin, value_text, review_state, created_at
            FROM enrichment_field_revision ORDER BY id",
        ),
    },
    Fact {
        name: "metadata schedules",
        since: 26,
        sql: Sql::Same(
            r"SELECT id, principal_id, rule, local_time, zone_id, recipe, language, visibility, provider_profile, created_at, updated_at
            FROM metadata_schedule ORDER BY id",
        ),
    },
    Fact {
        name: "metadata schedule books",
        since: 26,
        sql: Sql::Same("SELECT * FROM metadata_schedule_item ORDER BY 1, 2"),
    },
    Fact {
        name: "metadata runs",
        since: 26,
        sql: Sql::Same(
            "SELECT b.id, b.principal_id, b.schedule_id, j.id, j.series_id, j.state FROM metadata_batch b JOIN metadata_job j ON j.batch_id = b.id ORDER BY j.id",
        ),
    },
    Fact {
        name: "metadata occurrences",
        since: 26,
        sql: Sql::Same("SELECT * FROM metadata_schedule_occurrence ORDER BY 1, 2"),
    },
    Fact {
        name: "metadata imports",
        since: 26,
        sql: Sql::Same("SELECT * FROM metadata_unbound_import ORDER BY id"),
    },
    Fact {
        name: "imported Markdown notes",
        since: 27,
        sql: Sql::Same("SELECT * FROM legacy_markdown_note ORDER BY id"),
    },
    Fact {
        name: "imported boards",
        since: 27,
        sql: Sql::Same("SELECT * FROM legacy_board ORDER BY id"),
    },
    Fact {
        name: "imported recordings",
        since: 27,
        sql: Sql::Same("SELECT * FROM legacy_recording ORDER BY id"),
    },
    Fact {
        name: "vault sync",
        since: 28,
        sql: Sql::Same("SELECT * FROM vault_sync_file ORDER BY 1, 2"),
    },
    Fact {
        name: "vault conflicts",
        since: 28,
        sql: Sql::Same("SELECT * FROM vault_sync_conflict ORDER BY id"),
    },
    Fact {
        name: "imported outbox",
        since: 29,
        sql: Sql::Same("SELECT * FROM legacy_client_outbox ORDER BY id"),
    },
    Fact {
        name: "plugins",
        since: 30,
        sql: Sql::Same("SELECT * FROM plugin_installation ORDER BY id"),
    },
    Fact {
        name: "plugin storage",
        since: 30,
        sql: Sql::Same("SELECT * FROM plugin_storage ORDER BY 1, 2"),
    },
    Fact {
        name: "server settings",
        since: 31,
        sql: Sql::Same("SELECT * FROM server_setting ORDER BY name"),
    },
    Fact {
        name: "preferences",
        since: 36,
        sql: Sql::Same("SELECT * FROM reader_preference ORDER BY 1, 2"),
    },
    Fact {
        name: "questions asked",
        since: 36,
        sql: Sql::Same("SELECT * FROM ask_history ORDER BY id"),
    },
    Fact {
        name: "feedback",
        since: 36,
        sql: Sql::Same(
            "SELECT id, principal_id, reader_name, kind, book_id, body, state, created_at FROM reader_feedback ORDER BY id",
        ),
    },
    Fact {
        name: "feedback replies",
        since: 43,
        sql: Sql::Same("SELECT id, reply, reply_up_to, updated_at FROM reader_feedback ORDER BY id"),
    },
    Fact {
        name: "inbox",
        since: 43,
        sql: Sql::Same("SELECT * FROM reader_inbox_item ORDER BY id"),
    },
    Fact {
        name: "push devices",
        since: 41,
        sql: Sql::Same(
            "SELECT principal_id, device_id, device_name, transport, endpoint, pushed_through, created_at FROM push_device ORDER BY 1, 2",
        ),
    },
    Fact {
        name: "note suggestions",
        since: 47,
        sql: Sql::Same("SELECT * FROM note_suggestion ORDER BY id"),
    },
    Fact {
        name: "absorbed notes",
        since: 47,
        sql: Sql::Same("SELECT * FROM reader_note_absorbed ORDER BY id"),
    },
    Fact {
        name: "Intelligence preferences",
        since: 49,
        sql: Sql::Same("SELECT * FROM ai_preference ORDER BY 1"),
    },
    Fact {
        name: "Intelligence book policy",
        since: 49,
        sql: Sql::Same("SELECT * FROM ai_book_policy ORDER BY 1, 2"),
    },
    Fact {
        name: "reader permissions",
        since: 52,
        sql: Sql::Same(
            "SELECT principal_id, libraries, download, upload, metadata, intelligence, updated_at FROM reader_permission ORDER BY 1",
        ),
    },
    Fact {
        name: "sign-in identities",
        since: 52,
        sql: Sql::Same(
            "SELECT issuer, subject, principal_id, role, linked_at, signed_in_at FROM reader_oidc_identity ORDER BY 1, 2",
        ),
    },
    Fact {
        name: "work aliases",
        since: 55,
        sql: Sql::Same("SELECT * FROM work_alias ORDER BY 1"),
    },
    Fact {
        name: "work link decisions",
        since: 55,
        sql: Sql::Same("SELECT * FROM work_link_decision ORDER BY 1, 2"),
    },
    Fact {
        name: "chapter completions",
        since: 57,
        sql: Sql::Same("SELECT * FROM reader_chapter_completion ORDER BY 1, 2, 3"),
    },
    Fact {
        name: "reading app passwords",
        since: 58,
        sql: Sql::Same(
            "SELECT id, principal_id, label, login, hex(verifier), created_at, last_used_at, revoked_at FROM reading_app_password ORDER BY id",
        ),
    },
    Fact {
        name: "reading app downloads",
        since: 58,
        sql: Sql::Same("SELECT * FROM reading_app_download ORDER BY id"),
    },
    // Agent tokens became one kind of API key at 78 (#149), with everything they had.
    Fact {
        name: "AI agent tokens",
        since: 61,
        sql: Sql::Changed {
            at: 78,
            before: "SELECT id, principal_id, label, hint, hex(verifier), allow_changes, created_at, last_used_at, revoked_at FROM agent_token ORDER BY id",
            after: "SELECT id, principal_id, label, hint, hex(verifier), allow_changes, created_at, last_used_at, revoked_at FROM api_key WHERE kind='agent' ORDER BY id",
        },
    },
    Fact {
        name: "AI agent activity",
        since: 61,
        sql: Sql::Same("SELECT * FROM agent_activity ORDER BY id"),
    },
    Fact {
        name: "plugin registries",
        since: 63,
        sql: Sql::Same("SELECT * FROM plugin_registry ORDER BY id"),
    },
    Fact {
        name: "plugin registry keys",
        since: 63,
        sql: Sql::Same("SELECT registry_id, key_id, hex(public_key), added_at FROM plugin_registry_key ORDER BY 1, 2"),
    },
    Fact {
        name: "plugins from registries",
        since: 63,
        sql: Sql::Same("SELECT * FROM plugin_registry_install ORDER BY 1"),
    },
    Fact {
        name: "readers' plugin choices",
        since: 63,
        sql: Sql::Same("SELECT * FROM plugin_reader_choice ORDER BY 1, 2"),
    },
    Fact {
        name: "offline access",
        since: 64,
        sql: Sql::Same("SELECT * FROM offline_access ORDER BY 1, 2"),
    },
    Fact {
        name: "provider consents",
        since: 65,
        sql: Sql::Same("SELECT * FROM reader_spend_consent ORDER BY 1, 2"),
    },
    Fact {
        name: "Home dates",
        since: 67,
        sql: Sql::Same("SELECT * FROM home_date ORDER BY id"),
    },
    Fact {
        name: "Home settings",
        since: 67,
        sql: Sql::Same("SELECT * FROM home_setting"),
    },
    Fact {
        name: "readers' automations",
        since: 68,
        sql: Sql::Same(
            "SELECT id, principal_id, target, label, events, config, paused, created_at, updated_at, last_state, last_at, last_detail, hex(secret) FROM automation ORDER BY id",
        ),
    },
    Fact {
        name: "reading time",
        since: 69,
        sql: Sql::Same("SELECT * FROM reader_reading_time ORDER BY 1, 2, 3"),
    },
    Fact {
        name: "reading goals",
        since: 69,
        sql: Sql::Same("SELECT * FROM reader_reading_goal ORDER BY 1"),
    },
    Fact {
        name: "loans",
        since: 70,
        sql: Sql::Same("SELECT * FROM book_loan ORDER BY id"),
    },
    Fact {
        name: "scripts' API keys",
        since: 78,
        sql: Sql::Same(
            "SELECT id, principal_id, kind, label, hint, hex(verifier), scopes, libraries, created_at, expires_at, last_used_at, revoked_at FROM api_key WHERE kind='script' ORDER BY id",
        ),
    },
    Fact {
        name: "API key uses",
        since: 78,
        sql: Sql::Same("SELECT * FROM api_key_use ORDER BY id"),
    },
    Fact {
        name: "readers' own accounts on other libraries",
        since: 79,
        sql: Sql::Same(
            "SELECT m.connection_id, m.reader_accounts, a.reader_id, a.upstream_id, a.account_name, a.linked_at FROM library_member m LEFT JOIN library_member_account a ON a.connection_id=m.connection_id ORDER BY 1, 3",
        ),
    },
    Fact {
        name: "the owner's provider secret, sealed",
        since: 80,
        sql: Sql::Same("SELECT name, hex(ciphertext), updated_at FROM server_secret ORDER BY 1"),
    },
    Fact {
        name: "sign-in emails",
        since: 80,
        sql: Sql::Same("SELECT * FROM reader_sign_in_email ORDER BY 1"),
    },
    Fact {
        name: "group permissions",
        since: 80,
        sql: Sql::Same("SELECT * FROM oidc_group_permission ORDER BY 1"),
    },
    Fact {
        name: "who set each reader's permissions",
        since: 80,
        sql: Sql::Same("SELECT principal_id, set_by FROM reader_permission ORDER BY 1"),
    },
    Fact {
        name: "each provider account's groups",
        since: 80,
        sql: Sql::Same("SELECT issuer, subject, groups FROM reader_oidc_identity ORDER BY 1, 2"),
    },
    Fact {
        name: "reader fonts",
        since: 71,
        sql: Sql::Same(
            "SELECT id, principal_id, family, style, weight, italic, variable, format, file_name, scripts, size, sha256, hex(data), created_at FROM reader_font ORDER BY id",
        ),
    },
    Fact {
        name: "shelves",
        since: 74,
        sql: Sql::Same("SELECT * FROM reader_shelf ORDER BY id"),
    },
    Fact {
        name: "shelf books",
        since: 74,
        sql: Sql::Same("SELECT * FROM reader_shelf_book ORDER BY shelf_id, position"),
    },
    Fact {
        name: "ai threads",
        since: 83,
        sql: Sql::Same("SELECT * FROM ai_thread ORDER BY id"),
    },
    Fact {
        name: "ai messages",
        since: 83,
        sql: Sql::Same("SELECT * FROM ai_message ORDER BY id"),
    },
];
/// Tables the walk leaves unchecked, and why: none of them holds something a reader or the owner made and keeps.
pub(crate) const NOT_READER_DATA: &[(&str, &[&str])] = &[
    (
        "a session or a sign-in in progress; a restore ends them and people sign in again",
        &[
            "admin_session",
            "bootstrap_challenge",
            "reader_session",
            "oidc_pending",
            "oidc_sign_in",
            "oidc_sign_in_display",
            "oidc_logout_token",
        ],
    ),
    ("the schema history the walk itself reads", &["flyway_schema_history"]),
    (
        "text taken from the original EPUB, made again from the book",
        &["reading_resource", "reading_block"],
    ),
    (
        "the notes search index, built from the notes",
        &[
            "note_search_fts",
            "note_search_fts_config",
            "note_search_fts_content",
            "note_search_fts_data",
            "note_search_fts_docsize",
            "note_search_fts_idx",
        ],
    ),
    (
        "a receipt that answers a retried request, not the data it wrote",
        &[
            "reading_checkpoint_receipt",
            "note_operation",
            "metadata_import_receipt",
            "display_command_receipt",
            "shared_reading_receipt",
        ],
    ),
    (
        "an offer that expires within minutes",
        &["checkpoint_recovery", "library_replacement_review"],
    ),
    (
        "the server's queue of work, which a restore empties; what it made is kept where each job wrote it",
        &["server_job"],
    ),
    (
        "a live reading or voice session; a restore ends it",
        &[
            "reading_evidence_writer",
            "shared_reading",
            "voice_bookmark_turn",
            "local_provider_grant",
        ],
    ),
    (
        "a paired TV and what it shows now; a restore unpairs TVs",
        &[
            "display_device",
            "display_pairing",
            "display_reader_session",
            "display_now",
            "display_remote_command",
            "display_presentation",
            "audio_ticket",
        ],
    ),
    (
        "work in flight and its record; a restore stops unfinished work, and what a reader keeps becomes a note",
        &[
            "study_prompt_job",
            "dictation_intake",
            "ai_operation",
            "ai_task",
            "assistant_turn",
        ],
    ),
    (
        "a grade a device queued; a restore drops it so it cannot replay",
        &["ai_card_action"],
    ),
    (
        "an automation's queue and its recent results; a restore drops them so old sends cannot replay",
        &["automation_event", "automation_delivery"],
    ),
    (
        "a copy of the library's catalog, fetched again from the library",
        &[
            "catalog_series",
            "catalog_book",
            "catalog_writer",
            "catalog_sync",
            "catalog_search",
            "catalog_search_config",
            "catalog_search_content",
            "catalog_search_data",
            "catalog_search_docsize",
            "catalog_search_idx",
        ],
    ),
    (
        "which prepared originals are on disk and when each was last read, reconciled with the files",
        &["offline_original"],
    ),
    (
        "a day's Home edition, what it featured and the model's tags, made again from the catalog and the calendar",
        &["home_edition", "home_featured", "home_book_tags"],
    ),
];
