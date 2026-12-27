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
    (
        85,
        &["INSERT INTO reader_account VALUES('alice', 'alice', 'fixture-credential', zeroblob(32), 1700005000, 1)"],
    ),
    (
        86,
        &[
            "INSERT INTO reader_passkey VALUES(x'1234','alice','https://reader.example.test','fixture-passkey',1700005001)",
        ],
    ),
    (
        87,
        &[
            "INSERT INTO folder_source VALUES('shelf','Books',0,'dev:one',1700005002,NULL)",
            "INSERT INTO folder_entry VALUES('file-1','shelf','Night.epub','stamp','digest','{}','{}',1700005002,1700005002,NULL)",
            "INSERT INTO folder_pending VALUES('shelf','Rain.epub','stamp',NULL)",
        ],
    ),
    (
        88,
        &[
            "UPDATE library_member_account SET upstream_created='creation' WHERE reader_id='alice' AND connection_id='shelf'",
            "INSERT INTO library_priority VALUES('shelf',1)",
            "INSERT INTO library_copy_edition VALUES('harbor','harbor-e')",
        ],
    ),
    (
        89,
        &[
            "INSERT INTO plugin_registry VALUES('reg-2', 'Stand-in OCI', 'registry.test/plugins', 1700001800)",
            "INSERT INTO plugin_registry_key VALUES('reg-2', 'fedcba9876543210', zeroblob(65), 1700001800)",
            "INSERT INTO plugin_registry_install VALUES('plugin.oci', 'reg-2', 'registry.test/plugins', '1.0.0', '0000000000000000000000000000000000000000000000000000000000000000', 'fedcba9876543210', 'Fixture Press', '[]', 1700001801, 'sha256:0000000000000000000000000000000000000000000000000000000000000000')",
        ],
    ),
    (
        90,
        &[
            "INSERT INTO plugin_installation VALUES('plugin.reviewed',1,'[]','{}',1700001900,'1111111111111111111111111111111111111111111111111111111111111111')",
        ],
    ),
    (
        91,
        &["INSERT INTO speech_consent VALUES('alice','server','voices.test:8880',1700002000)"],
    ),
    (
        93,
        &[
            "INSERT INTO voice_consent(principal_id,agent,destination,given_at) VALUES('alice','server','talk.test:9000',1700002100)",
            "INSERT INTO voice_choice VALUES('alice','server','alto',1700002100)",
        ],
    ),
    (
        97,
        &[
            "INSERT INTO plugin_previous VALUES('plugin.example','0.9.0','0000000000000000000000000000000000000000000000000000000000000000','[]',NULL,NULL,1700002200)",
            "INSERT INTO plugin_version_choice VALUES('plugin','plugin.example','1.1.0','rejected',1700002201)",
            "INSERT INTO plugin_change VALUES(1,'plugin','plugin.example','Example','0.9.0','1.0.0','owner',1700002202)",
            "INSERT INTO plugin_setup VALUES('plugin.example','claude','alice','stopped','No connection',1700002203)",
        ],
    ),
    (
        98,
        &[r#"INSERT INTO plugin_block_list VALUES('wordperch',3,'{"format":1,"serial":3}',1700002300)"#],
    ),
    (
        100,
        &[
            "INSERT INTO reader_note_place VALUES('note-1','harbor-e','c1.xhtml',0,10,'The harbor',1)",
            "INSERT INTO reader_note_place(note_id, edition_id) VALUES('card-1','night-e')",
            "INSERT INTO reader_open_edition VALUES('alice','harbor','harbor-e',1700002200)",
            "UPDATE reading_checkpoint SET section_only=1 WHERE principal_id='bob'",
        ],
    ),
    (
        103,
        &[
            "INSERT INTO reader_ai_agreement VALUES('alice','p0123','2222222222222222222222222222222222222222222222222222222222222222',1,1700002200)",
        ],
    ),
    (
        104,
        &[
            "INSERT INTO ai_memory VALUES('item-1','alice','book','harbor','view','Suspects the gulls.','Suspects the gulls.',1,1700003200,1700003300)",
            "INSERT INTO ai_memory_source VALUES('item-1','message-1')",
            "INSERT INTO ai_place VALUES('item','item-1','harbor-e',0,40,1),('message','message-1','harbor-e',0,40,1),('title','thread-1','harbor-e',NULL,0,0)",
            "INSERT INTO ai_forgotten VALUES('alice','message','message-long-gone',1700003400)",
        ],
    ),
    (
        107,
        &[
            "INSERT INTO reader_ai_answer VALUES('alice','p0123','3333333333333333333333333333333333333333333333333333333333333333',0,'given',1700002300)",
        ],
    ),
    (
        108,
        &["INSERT INTO voice_consent VALUES('bob','server','talk.test:9000',1700003500,1)"],
    ),
    (
        110,
        &[
            "INSERT INTO music_folder VALUES('folder-1','Quiet',1700004000,1700004100,0,NULL)",
            "INSERT INTO music_track(id, folder_id, path, stamp, state, title, words) VALUES('t-1','folder-1','tide.flac','1:2:3','ready','Tide','tide')",
            "INSERT INTO music_access VALUES('alice','server',1700004200)",
            "INSERT INTO music_destination VALUES('alice','speakers','study','Study',1700004300,1700004300,NULL)",
            "INSERT INTO reader_music VALUES('alice','harbor','','','album','server','a-1','Harbour',1700004400),('alice','harbor','harbor-e','c1.xhtml','none','','','',1700004500)",
            "INSERT INTO reader_music_book VALUES('alice','harbor',1,1700004600)",
        ],
    ),
    (115, &["UPDATE reader_note SET author='Desk helper' WHERE id='note-2'"]),
    (
        124,
        &[
            "INSERT INTO plugin_folder VALUES('folder-2','plugin.example','Papers',1700004700,1700004700,1700004800,3,0,1,NULL)",
            "INSERT INTO plugin_record VALUES('plugin.example','papers','p-1','a','tide','{}')",
        ],
    ),
    (
        125,
        &[
            "INSERT INTO notebook_page VALUES(7,'page-tide','alice','harbor','idea','agent','What the tide keeps','reader',NULL,2,'change-2','plain','agent','change-1',1,2,1700005000000,1700005100000,NULL,'change-1'),(9,'page-kay','alice',NULL,'person','reader','Kay','reader',NULL,1,'change-1','plain','reader','change-1',NULL,1,1700005000000,1700005000000,NULL,'change-1')",
            r#"INSERT INTO notebook_block VALUES(3,'page-tide','b1','i','paragraph','The tide keeps what Kay forgets.',0,NULL,'[{"end":32,"marks":{"href":"wordperch:page/page-kay"}}]','[{"kind":"note","id":"note-1","chapter":1}]','agent','[{"book":"harbor","edition":"harbor-e","section":0,"offset":40}]',1,'change-1','change-1'),(5,'page-kay','b1','i','mosaic','A kind this build has never heard of.',1,'{"tiles":3}',NULL,NULL,'reader',NULL,1,'change-1','change-1')"#,
            "INSERT INTO notebook_link VALUES('page-tide','b1','page-kay')",
            "INSERT INTO notebook_source VALUES('page-tide','b1',0,'note','note-1',1)",
            "INSERT INTO notebook_change VALUES('change-1','alice','operation-1','4444','talk','Wrote two pages','Two ideas met','{}',1700005000000,NULL,NULL),('change-2','alice','operation-2','5555','reader',NULL,NULL,'{}',1700005100000,NULL,NULL)",
            r#"INSERT INTO notebook_change_page VALUES('change-1','page-tide',0,1,'{"made":true}'),('change-1','page-kay',1,1,'{"made":true}'),('change-2','page-tide',0,2,'{"title":{}}')"#,
        ],
    ),
    (
        super::ADDED_BOOKS,
        &[
            "INSERT INTO library_connection(id,generation,base_url) VALUES('own-alice',NULL,'added:own-alice')",
            "INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at) VALUES('own-alice','ownalice','My books','added-private',90,x'',1700006000)",
            "INSERT INTO folder_source(connection_id,directory,writable,device) VALUES('own-alice','.added-own-alice',0,'')",
            "INSERT INTO added_library VALUES('own-alice','alice',0)",
            "INSERT INTO folder_entry(id,connection_id,path,stamp,digest,metadata,added_at,changed_at) VALUES('entry-diary','own-alice','d1/diary.epub','','d1','{}',1700006000,1700006000)",
            "INSERT INTO added_book VALUES('file-1','alice','phone-0001','diary.epub',2048,NULL,'private','added',NULL,1,'entry-diary',NULL,1700006000,1700006100),('file-2','alice','phone-0002','cut.epub',10,NULL,'private','failed','damaged',1,NULL,NULL,4102444800,4102444800)",
            "INSERT INTO added_leftover VALUES('d2',1700090000)",
            r#"INSERT INTO book_record VALUES('record-1','own-alice','entry-diary','file',NULL,'d1',1,1700006100,'{"title":"A Diary"}')"#,
            "INSERT INTO book_identifier VALUES('record-1','edition','isbn','9780306406157')",
            r#"INSERT INTO book_edit VALUES('own-alice','entry-diary','title','"My Diary"','alice',1700006200)"#,
        ],
    ),
    (
        130,
        &["INSERT INTO reader_original_cover VALUES('alice','harbor',1700005200)"],
    ),
    (
        131,
        &[
            "INSERT INTO notebook_way VALUES('alice','questions',1700005200000)",
            "INSERT INTO notebook_rule VALUES('rule-1','alice',NULL,'Write long notes','reader',1,1700005200000,1700005200000),('rule-2','alice','harbor','Keep notes short','agent',2,1700005300000,1700005300000)",
            "INSERT INTO notebook_rule_clash VALUES('rule-1','rule-2')",
            r#"INSERT INTO notebook_trial VALUES('alice','trial-1','page-tide',2,'harbor','rule-2',NULL,'[{"block":"b1","text":"The tide keeps it."}]','{"book":"harbor","edition":"harbor-e","section":0,"offset":40}','turn-1',1700005400000)"#,
        ],
    ),
    (
        super::FITTED_BOOKS,
        &[
            "INSERT INTO library_connection(id,generation,base_url) VALUES('native-folders',NULL,'native:')",
            "INSERT INTO library_series(id) VALUES('diary')",
            "INSERT INTO library_copy(id,work_id,connection_id,upstream_series,upstream_chapter,link,linked_at) VALUES('diary','diary','native-folders','diary-series','entry-diary','origin',1700006300)",
            "INSERT INTO copy_series VALUES('diary','kavita','series-1',1)",
            "INSERT INTO copy_writer VALUES('diary','mara-ellison','kavita','person-1')",
            r#"INSERT INTO copy_fit VALUES('diary','{"series":{"number":3}}',1700006300,NULL,'question-1','{"about":"series"}',1700006400)"#,
            "INSERT INTO copy_apart VALUES('diary','author','Mara Ellison',1700006500)",
        ],
    ),
    (
        super::CAUGHT_UP,
        &[
            r#"INSERT INTO reader_catch_up VALUES('alice','harbor-e','harbor','c1.xhtml',18,1,'small',1700005200,'{"now":{"text":"The gulls are back.","from":[{"chapter":1,"href":"c1.xhtml","start":11,"end":18}]},"open":[],"present":[],"ideas":false,"path":[]}')"#,
        ],
    ),
    (
        super::TIDIED_UP,
        &[
            r#"INSERT INTO tidy_step VALUES('step-1','author','joined','Mara Ellison','["Ellison, Mara","Mara Ellison"]',1700007000),('step-2','series','apart','Harbour','["Harbour","Harbours"]',1700007100)"#,
            "INSERT INTO tidy_joined VALUES('author','kavita','person-9','kavita','person-1','kavita','person-1','step-1')",
            "INSERT INTO tidy_apart VALUES('series','kavita','series-1','kavita','series-9','step-2')",
        ],
    ),
    (
        super::CHAPTER_QUESTION,
        &[
            r#"INSERT INTO notebook_question VALUES('asked-1','alice','harbor',1,'Does Kay mean to come back?','[{"text":"Yes","thought":"you believed Kay"},{"text":"No","thought":"you doubted Kay"}]','{"href":"one.xhtml","start":3,"end":20}','{"book":"harbor","edition":"harbor-e","section":0,"offset":40}',1700007200000,1700007300000,'request-1',0,1,1700007310000)"#,
            r#"INSERT INTO notebook_question_settled VALUES('asked-1','Kay came back.','{"href":"two.xhtml","start":3,"end":20}','{"book":"harbor","edition":"harbor-e","section":1,"offset":40}',1700007400000,NULL,NULL)"#,
        ],
    ),
    (
        super::FILMS,
        &[
            "INSERT INTO screen_works VALUES('film-1','FILM',NULL,NULL,'The Harbour','the harbour',2020,12,1700008000)",
            "INSERT INTO screen_identifiers VALUES('film-1','imdb','tt0000001'),('film-1','name','the harbour|2020')",
            "INSERT INTO screen_links VALUES('link-1','harbor',NULL,NULL,'film-1','ADAPTATION','admin','CONFIRMED','alice',1700008000),('link-2',NULL,'kavita','series-1','film-1','ABOUT','admin','CONFIRMED',NULL,1700008100)",
            "INSERT INTO video_sources VALUES('video.example',1700008000,1700008200)",
            "INSERT INTO video_items VALUES('video.example','f-1','a','FILM',NULL,NULL,'The Harbour',2020,'',12,NULL),('video.example','t-1','a','CLIP','f-1',NULL,'Trailer',NULL,'',NULL,'TRAILER')",
            "INSERT INTO video_item_identifiers VALUES('video.example','f-1','imdb','tt0000001')",
            "INSERT INTO video_versions VALUES('video.example','t-1','file','folder-2','The Harbour (2020)/trailer.mp4','1:2:3')",
            "INSERT INTO screen_copies VALUES('video.example','f-1','film-1')",
            "INSERT INTO video_access VALUES('alice','video.example','',1700008300)",
        ],
    ),
    (
        super::AUDIOBOOKS,
        &[
            r#"INSERT INTO audiobook(id,connection_id,title,authors,added_at) VALUES('tide-aloud','own-alice','The Tide, Read Aloud','["A. Writer"]',1700007000)"#,
            "INSERT INTO audiobook_recording(id,audiobook_id,narrator,state,length_ms,version) VALUES('tide-recording','tide-aloud','N. Reader','ready',60000,'v1')",
            "INSERT INTO audiobook_part VALUES('tide-recording',0,'Tide/1.mp3','s','m','mp3',1000,60000)",
            "INSERT INTO audiobook_place VALUES('alice','tide-recording',0,42000,3,1700007100,'Kitchen phone')",
            "INSERT INTO audiobook_chapter VALUES('tide-recording',0,'The Pier',0,0,60000)",
            "INSERT INTO audiobook_music VALUES('alice','tide-recording',-1,'album','server','a-1','Harbour',1700007200),('alice','tide-recording',0,'none','','','',1700007300)",
            "INSERT INTO audiobook_music_on VALUES('alice','tide-recording',1,1700007400)",
        ],
    ),
    (
        super::CORRECTED_CHAPTERS,
        &["INSERT INTO audiobook_chapter_correction VALUES('tide-recording',1,'m',0,'The Old Pier',NULL,1700008400)"],
    ),
    (
        super::WATCHING,
        &[
            "INSERT INTO watch_places VALUES('alice','film-1',1200000,7200000,NULL,1,1700009000000,'Tablet')",
            "INSERT INTO watch_history VALUES('play-1','alice','film-1',1700008000000,1700009000000)",
            "INSERT INTO watch_off_tv VALUES('alice','film-1')",
            "INSERT INTO video_sections VALUES('video.example','a','Films')",
            "INSERT INTO video_descriptions VALUES('video.example','f-1','A keeper waits for the tide.','[\"Drama\"]')",
            "INSERT INTO video_pictures VALUES('video.example','f-1','POSTER','folder-2','The Harbour (2020)/poster.jpg','1:2:3')",
            "INSERT INTO video_contents VALUES('video.example','t-1','file',90000,'avc1.640028',1920,1080,'[]','[]')",
        ],
    ),
    (
        super::HELPERS,
        &[
            r#"INSERT INTO helper VALUES('helper-1','alice','sunday-pick','Sunday pick','moon','{"format":1}','{"evening":{"number":180}}',1,'on',1,1,'request-2',1700008000,1700008000)"#,
            r#"INSERT INTO helper_version VALUES('helper-1','alice',1,'{"format":1}','{"evening":{"number":180}}',1700008000)"#,
            "INSERT INTO helper_due VALUES('helper-1','alice','pick',0,1700400000,19679,1700400000)",
            r#"INSERT INTO helper_row VALUES('helper-1','alice','picks',0,'harbor','{"values":{"book":{"book":"harbor"}},"reached":[]}')"#,
            "INSERT INTO helper_run VALUES('run-1','helper-1','alice',1,'pick','time','time:pick:0:1700008100',19672,1700008100,12,'done','Today: Harbor.',1,'harbor',NULL)",
            r#"INSERT INTO helper_run_row VALUES('run-1','alice',0,'picks','harbor',NULL,'{"values":{"book":{"book":"harbor"}},"reached":[]}')"#,
            "INSERT INTO helper_reader VALUES('alice','America/New_York','en',240,1700008200,0)",
            "INSERT INTO helper_server VALUES(1,0)",
        ],
    ),
    (
        super::HELPER_EVENTS,
        &[
            "INSERT INTO helper_waits VALUES('helper-1','alice','next','book.finished')",
            "INSERT INTO helper_event VALUES(1,'helper-1','alice','next','book.finished','harbor@1700008000','harbor',1700008000,1700008000)",
        ],
    ),
];
