use std::collections::BTreeSet;

use rusqlite::Connection;

use super::{Columns, all};
use crate::migrate::migrate;
use crate::store::DATABASE_FILE;

struct Exception {
    why: &'static str,
    tables: &'static [&'static str],
}

const EXCEPTIONS: &[Exception] = &[
    Exception {
        why: "Sign-ins, accounts and access: replace::carry decides these.",
        tables: &[
            "account_invitation",
            "account_session",
            "admin_account",
            "admin_approval",
            "admin_session",
            "admin_session_device",
            "admin_trusted_device",
            "api_key",
            "api_key_use",
            "bootstrap_challenge",
            "library_member_account",
            "library_reader",
            "local_provider_grant",
            "oidc_group_permission",
            "oidc_logout_token",
            "oidc_pending",
            "oidc_sign_in",
            "oidc_sign_in_display",
            "reader_account",
            "reader_credential",
            "reader_invitation",
            "reader_oidc_identity",
            "reader_passkey",
            "reader_permission",
            "reader_session",
            "reader_sign_in_email",
            "reader_vault_key",
            "reader_vault_key_before",
            "reading_app_password",
            "session_device",
            "signed_out_session",
        ],
    },
    Exception {
        why: "What an account was asked to forget: replace::carry adds it before anything is brought back.",
        tables: &["ai_forgotten"],
    },
    Exception {
        why: "Search indexes, which follow the text they are made from.",
        tables: &[
            "ai_message_search",
            "ai_message_search_config",
            "ai_message_search_data",
            "ai_message_search_docsize",
            "ai_message_search_idx",
            "catalog_search",
            "catalog_search_config",
            "catalog_search_content",
            "catalog_search_data",
            "catalog_search_docsize",
            "catalog_search_idx",
            "note_search_fts_config",
            "note_search_fts_content",
            "note_search_fts_data",
            "note_search_fts_docsize",
            "note_search_fts_idx",
            "notebook_block_search",
            "notebook_block_search_config",
            "notebook_block_search_data",
            "notebook_block_search_docsize",
            "notebook_block_search_idx",
            "notebook_page_search",
            "notebook_page_search_config",
            "notebook_page_search_data",
            "notebook_page_search_docsize",
            "notebook_page_search_idx",
        ],
    },
    Exception {
        why: "Books and films: books added since are brought by writes::books, and the library reads its folders and servers again.",
        tables: &[
            "added_leftover",
            "audiobook",
            "audiobook_chapter",
            "audiobook_file",
            "audiobook_part",
            "audiobook_recording",
            "book_identifier",
            "book_record",
            "catalog_book",
            "catalog_progress",
            "catalog_series",
            "catalog_sync",
            "catalog_writer",
            "copy_series",
            "copy_writer",
            "cover_check",
            "edition_metadata",
            "folder_pending",
            "found_detail",
            "home_book_tags",
            "home_edition",
            "home_featured",
            "library_active_source",
            "library_copy",
            "library_copy_edition",
            "library_replacement_review",
            "library_series",
            "metadata_batch",
            "metadata_import_receipt",
            "metadata_job",
            "metadata_schedule",
            "metadata_schedule_item",
            "metadata_schedule_occurrence",
            "metadata_unbound_import",
            "music_playlist",
            "music_playlist_entry",
            "music_track",
            "person_record",
            "reader_language",
            "reading_block",
            "reading_chapter",
            "reading_chapter_look",
            "reading_edition",
            "reading_page",
            "reading_resource",
            "screen_copies",
            "source_state",
            "video_contents",
            "video_descriptions",
            "video_item_identifiers",
            "video_items",
            "video_pictures",
            "video_sections",
            "video_sources",
            "video_subtitles",
            "video_versions",
            "work_alias",
            "work_first_published",
        ],
    },
    Exception {
        why: "What the admin set up for the server, which goes back with it.",
        tables: &[
            "added_library",
            "backup_storage",
            "backup_storage_former",
            "development_mode",
            "folder_source",
            "installation",
            "library_connection",
            "library_member",
            "library_priority",
            "music_destination",
            "music_folder",
            "plugin_block_list",
            "plugin_change",
            "plugin_folder",
            "plugin_installation",
            "plugin_previous",
            "plugin_record",
            "plugin_registry",
            "plugin_registry_install",
            "plugin_registry_key",
            "plugin_setup",
            "plugin_storage",
            "plugin_version_choice",
            "server_release",
            "server_secret",
            "server_setting",
            "source_agreement",
            "source_order",
            "telemetry_collector",
        ],
    },
    Exception {
        why: "Answers to requests a device may repeat, when what was asked for is brought back itself.",
        tables: &[
            "ai_card_action",
            "audiobook_place_receipt",
            "checkpoint_recovery",
            "display_command_receipt",
            "legacy_bookmark_receipt",
            "legacy_note_receipt",
            "reading_checkpoint_receipt",
            "shared_reading_receipt",
        ],
    },
    Exception {
        why: "Records of what happened and work under way.",
        tables: &[
            "agent_activity",
            "automation_delivery",
            "automation_event",
            "credential_audit",
            "flyway_schema_history",
            "helper_event",
            "installation_audit",
            "offline_access",
            "offline_original",
            "reading_app_download",
            "server_alert",
            "server_job",
            "study_prompt_job",
        ],
    },
    Exception {
        why: "What is on a screen or being said right now.",
        tables: &[
            "audio_ticket",
            "display_device",
            "display_now",
            "display_pairing",
            "display_presentation",
            "display_reader_session",
            "display_remote_command",
            "push_device",
            "reading_evidence_writer",
            "shared_reading",
            "voice_action",
            "voice_bookmark_turn",
        ],
    },
    Exception {
        why: "Tables no version writes any more.",
        tables: &[
            "dictation_intake",
            "legacy_board",
            "legacy_client_outbox",
            "legacy_markdown_note",
            "legacy_recording",
        ],
    },
];

fn migrated() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    migrate(dir.path(), &dir.path().join("assets")).unwrap();
    let db = Connection::open(dir.path().join(DATABASE_FILE)).unwrap();
    (dir, db)
}

fn names(db: &Connection, sql: &str) -> BTreeSet<String> {
    db.prepare(sql)
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn covered() -> Vec<&'static str> {
    all()
        .flat_map(|kind| std::iter::once(kind.table).chain(kind.parts.iter().map(|part| part.table)))
        .collect()
}

#[test]
fn every_table_says_whether_it_comes_back_with_an_older_version() {
    let (_dir, db) = migrated();
    let tables = names(
        &db,
        "SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'",
    );
    let mut decided = BTreeSet::new();
    let excepted = EXCEPTIONS.iter().flat_map(|exception| exception.tables).copied();
    for table in covered().into_iter().chain(excepted) {
        assert!(decided.insert(table.to_owned()), "{table} has two decisions");
    }
    let undecided: Vec<_> = tables.difference(&decided).collect();
    assert!(
        undecided.is_empty(),
        "nothing a reader writes may be lost when a server goes back to an older version. Add {undecided:?} to \
         writes/kinds, or to an exception here whose reason fits"
    );
    let gone: Vec<_> = decided.difference(&tables).collect();
    assert!(gone.is_empty(), "no longer tables: {gone:?}");
    assert!(EXCEPTIONS.iter().all(|exception| !exception.why.is_empty()));
}

#[test]
fn every_name_in_the_lists_is_a_column_of_its_table() {
    let (_dir, db) = migrated();
    let columns = |table: &str| names(&db, &format!("SELECT name FROM pragma_table_info('{table}')"));
    for kind in all() {
        let held = columns(kind.table);
        let listed = match kind.columns {
            Columns::Except(listed) | Columns::Only(listed) => listed,
        };
        let required = kind.requires.iter().map(|(column, _)| column);
        for name in kind
            .key
            .iter()
            .chain(kind.newer)
            .chain(kind.follows)
            .chain(&kind.closes)
            .chain(listed)
            .chain(required)
        {
            assert!(held.contains(*name), "{} has no {name}", kind.table);
        }
        for part in kind.parts {
            assert_eq!(kind.key, ["id"], "{} is found by its id", kind.table);
            let held = columns(part.table);
            for name in part.key.iter().chain(part.except).chain([&part.of]) {
                assert!(held.contains(*name), "{} has no {name}", part.table);
            }
        }
    }
}

#[test]
fn a_kind_comes_after_what_it_needs() {
    let mut before = BTreeSet::new();
    for kind in all() {
        for (_, table) in kind.requires {
            let own = all().any(|other| other.table == *table) && *table != kind.table;
            assert!(!own || before.contains(table), "{} comes before {table}", kind.table);
        }
        before.insert(kind.table);
    }
}
