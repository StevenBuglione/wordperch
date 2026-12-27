use super::{Fact, Sql};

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
        sql: Sql::Same(
            "SELECT principal_id, connection_id, upstream_series, upstream_chapter, pages_read, last_read_at FROM catalog_progress ORDER BY 1, 2, 3, 4",
        ),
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
        name: "vault keys set aside",
        since: super::VAULT_KEYS_BEFORE,
        sql: Sql::Same("SELECT principal_id, hex(wrapped_key), created_at FROM reader_vault_key_before ORDER BY 1, 2"),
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
        sql: Sql::Same("SELECT id,enabled,granted_json,settings_json,updated_at FROM plugin_installation ORDER BY id"),
    },
    Fact {
        name: "plugin storage",
        since: 30,
        sql: Sql::Same("SELECT * FROM plugin_storage WHERE plugin_id<>'wordperch-music-files' ORDER BY 1, 2"),
    },
    Fact {
        name: "server settings",
        since: 31,
        sql: Sql::Same("SELECT * FROM server_setting WHERE name NOT GLOB 'plugins.[ad][de]*' ORDER BY name"),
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
        sql: Sql::Same(
            "SELECT id, principal_id, kind, title, body, source, book_id, spoiler_chapter, created_at FROM reader_inbox_item ORDER BY id",
        ),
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
        sql: Sql::Same(
            "SELECT plugin_id, registry_id, registry_url, version, sha256, key_id, publisher, permissions_json, approved_at FROM plugin_registry_install ORDER BY 1",
        ),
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
        sql: Sql::Same("SELECT id, title, starts, ends, words, created_at FROM home_date ORDER BY id"),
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
        sql: Sql::Changed {
            at: super::PROJECTS,
            before: "SELECT * FROM ai_thread ORDER BY id",
            after: "SELECT id, principal_id, title, mode, book_id, book_title, pinned, archived, choice, created_at, updated_at, last_line FROM ai_thread ORDER BY id",
        },
    },
    Fact {
        name: "ai messages",
        since: 83,
        sql: Sql::Changed {
            at: 104,
            before: "SELECT id, thread_id, principal_id, role, parts, text, task_id, provider, sent, elapsed_ms, scope, created_at, seq, context, 0 FROM ai_message ORDER BY id",
            after: "SELECT id, thread_id, principal_id, role, parts, text, task_id, provider, sent, elapsed_ms, scope, created_at, seq, context, kept_out FROM ai_message ORDER BY id",
        },
    },
    Fact {
        name: "independent accounts",
        since: 85,
        sql: Sql::Same(
            "SELECT principal_id, username, password_hash, hex(recovery_verifier), changed_at, legacy_sign_in FROM reader_account ORDER BY principal_id",
        ),
    },
    Fact {
        name: "reader passkeys",
        since: 86,
        sql: Sql::Same(
            "SELECT principal_id, hex(credential_id), origin, record, added_at FROM reader_passkey ORDER BY 1, 2",
        ),
    },
    Fact {
        name: "folder libraries",
        since: 87,
        sql: Sql::Same("SELECT * FROM folder_source ORDER BY connection_id"),
    },
    Fact {
        name: "folder imports",
        since: 87,
        sql: Sql::Same("SELECT * FROM folder_entry ORDER BY id"),
    },
    Fact {
        name: "folder queue",
        since: 87,
        sql: Sql::Same("SELECT * FROM folder_pending ORDER BY connection_id,path"),
    },
    Fact {
        name: "edition bindings",
        since: 88,
        sql: Sql::Same("SELECT * FROM library_copy_edition ORDER BY copy_id,edition_id"),
    },
    Fact {
        name: "source order",
        since: 88,
        sql: Sql::Same("SELECT * FROM library_priority ORDER BY connection_id"),
    },
    Fact {
        name: "source binding",
        since: 88,
        sql: Sql::Same(
            "SELECT c.id,c.saved_provider,a.reader_id,a.upstream_created FROM library_connection c LEFT JOIN library_member_account a ON a.connection_id=c.id ORDER BY 1,3",
        ),
    },
    Fact {
        name: "where a reader lets book text be read aloud",
        since: 91,
        sql: Sql::Same("SELECT * FROM speech_consent ORDER BY principal_id, speaker"),
    },
    Fact {
        name: "where a reader lets their voice be sent",
        since: 93,
        sql: Sql::Same("SELECT principal_id,agent,destination,given_at FROM voice_consent ORDER BY 1,2"),
    },
    Fact {
        name: "whether a reader knows their talks are saved",
        since: 108,
        sql: Sql::Same("SELECT principal_id,agent,saves FROM voice_consent ORDER BY 1,2"),
    },
    Fact {
        name: "which voice a reader talks with",
        since: 93,
        sql: Sql::Same("SELECT * FROM voice_choice ORDER BY principal_id"),
    },
];
