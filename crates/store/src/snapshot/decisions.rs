use std::collections::BTreeSet;

use rusqlite::Connection;

use super::reset::{ADDED_TODAY, CLEARED, KEPT_TODAY};
use crate::migrate::migrate;
use crate::store::DATABASE_FILE;

const CHANGED_BY_A_RESTORE: [&str; 60] = [
    "added_book",
    "added_library",
    "ai_book_hidden",
    "ai_book_policy",
    "ai_card_action",
    "ai_card_review",
    "ai_memory",
    "ai_memory_source",
    "ai_message",
    "ai_operation",
    "ai_place",
    "ai_preference",
    "api_key",
    "automation",
    "book_loan",
    "catalog_book",
    "catalog_series",
    "enrichment_curator_grant",
    "folder_entry",
    "folder_source",
    "helper",
    "helper_due",
    "helper_event",
    "helper_reader",
    "helper_server",
    "helper_waits",
    "installation",
    "installation_audit",
    "library_connection",
    "library_copy",
    "library_member",
    "library_series",
    "metadata_job",
    "metadata_schedule",
    "music_access",
    "notebook_pair",
    "offline_access",
    "oidc_group_permission",
    "plugin_reader_choice",
    "reader_ai_agreement",
    "reader_catch_up",
    "reader_oidc_identity",
    "reader_passkey",
    "reader_permission",
    "reader_shelf",
    "reader_sign_in_email",
    "reader_spend_consent",
    "reading_app_password",
    "server_job",
    "server_secret",
    "server_setting",
    "source_agreement",
    "source_state",
    "speech_consent",
    "study_prompt_job",
    "video_access",
    "video_sources",
    "voice_consent",
    "watch_off_tv",
    "work_alias",
];

const ENDS_WITH_A_CLEARED_ROW: [&str; 4] = [
    "audio_ticket",
    "display_now",
    "display_presentation",
    "display_remote_command",
];

const AS_IN_THE_BACKUP: [&str; 199] = [
    "added_leftover",
    "agent_activity",
    "ai_message_search",
    "ai_message_search_config",
    "ai_message_search_data",
    "ai_message_search_docsize",
    "ai_message_search_idx",
    "ai_project",
    "ai_project_book",
    "ai_task",
    "ai_thread",
    "ai_chat_book",
    "api_key_use",
    "ask_history",
    "assistant_turn",
    "audiobook",
    "audiobook_chapter",
    "audiobook_chapter_correction",
    "audiobook_file",
    "audiobook_music",
    "audiobook_music_on",
    "audiobook_part",
    "audiobook_place",
    "audiobook_place_receipt",
    "audiobook_recording",
    "audiobook_start",
    "automation_delivery",
    "automation_event",
    "book_answer",
    "book_edit",
    "book_identifier",
    "book_lookup",
    "book_record",
    "catalog_progress",
    "catalog_search",
    "catalog_search_config",
    "catalog_search_content",
    "catalog_search_data",
    "catalog_search_docsize",
    "catalog_search_idx",
    "catalog_sync",
    "catalog_writer",
    "checkpoint_recovery",
    "confirmed_reading_range",
    "copy_apart",
    "copy_fit",
    "copy_series",
    "copy_writer",
    "cover_check",
    "credential_audit",
    "dictation_intake",
    "edition_metadata",
    "enrichment_field_revision",
    "flyway_schema_history",
    "folder_pending",
    "found_detail",
    "helper_row",
    "helper_run",
    "helper_run_row",
    "helper_run_shelf",
    "helper_version",
    "highlight_day",
    "home_book_tags",
    "home_date",
    "home_edition",
    "home_featured",
    "home_setting",
    "legacy_board",
    "legacy_bookmark_receipt",
    "legacy_client_outbox",
    "legacy_markdown_note",
    "legacy_note_receipt",
    "legacy_recording",
    "library_active_source",
    "library_copy_edition",
    "library_member_account",
    "library_priority",
    "library_reader",
    "metadata_batch",
    "metadata_import_receipt",
    "metadata_schedule_item",
    "metadata_schedule_occurrence",
    "metadata_unbound_import",
    "music_folder",
    "music_playlist",
    "music_playlist_entry",
    "music_track",
    "note_draft",
    "note_operation",
    "note_search_fts",
    "note_search_fts_config",
    "note_search_fts_content",
    "note_search_fts_data",
    "note_search_fts_docsize",
    "note_search_fts_idx",
    "note_suggestion",
    "notebook_block",
    "notebook_block_search",
    "notebook_block_search_config",
    "notebook_block_search_data",
    "notebook_block_search_docsize",
    "notebook_block_search_idx",
    "notebook_change",
    "notebook_change_page",
    "notebook_link",
    "notebook_page",
    "notebook_page_search",
    "notebook_page_search_config",
    "notebook_page_search_data",
    "notebook_page_search_docsize",
    "notebook_page_search_idx",
    "notebook_question",
    "notebook_question_settled",
    "notebook_rule",
    "notebook_rule_clash",
    "notebook_source",
    "notebook_trial",
    "notebook_way",
    "offline_original",
    "oidc_pending",
    "own_cover",
    "own_detail",
    "person_detail",
    "person_portrait",
    "person_record",
    "plugin_change",
    "plugin_folder",
    "plugin_installation",
    "plugin_previous",
    "plugin_record",
    "plugin_registry",
    "plugin_registry_install",
    "plugin_registry_key",
    "plugin_storage",
    "plugin_version_choice",
    "reader_account",
    "reader_ai_unresolved",
    "reader_book_mark",
    "reader_book_rating",
    "reader_bookmark",
    "reader_chapter_completion",
    "reader_credential",
    "reader_feedback",
    "reader_finish_event",
    "reader_font",
    "reader_inbox_item",
    "reader_invitation",
    "reader_language",
    "reader_music",
    "reader_music_book",
    "reader_note",
    "reader_note_absorbed",
    "reader_note_place",
    "reader_note_revision",
    "reader_open_edition",
    "reader_original_cover",
    "reader_preference",
    "reader_reading_goal",
    "reader_reading_time",
    "reader_shelf_book",
    "reader_study",
    "reader_vault_key",
    "reader_vault_key_before",
    "reading_app_download",
    "reading_block",
    "reading_chapter",
    "reading_chapter_look",
    "reading_checkpoint",
    "reading_checkpoint_receipt",
    "reading_edition",
    "reading_page",
    "reading_resource",
    "reading_start",
    "saved_study_note",
    "screen_copies",
    "screen_identifiers",
    "screen_links",
    "screen_works",
    "source_order",
    "speech_receipt",
    "study_note_revision",
    "tidy_apart",
    "tidy_joined",
    "tidy_step",
    "vault_sync_conflict",
    "vault_sync_file",
    "video_contents",
    "video_descriptions",
    "video_item_identifiers",
    "video_items",
    "video_pictures",
    "video_sections",
    "video_subtitles",
    "video_versions",
    "voice_choice",
    "watch_history",
    "watch_places",
    "work_first_published",
    "work_link_decision",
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

fn set(lists: &[&[&str]]) -> BTreeSet<String> {
    lists.concat().into_iter().map(str::to_owned).collect()
}

#[test]
fn every_table_says_what_a_restore_does_with_it() {
    let (_dir, db) = migrated();
    let tables = names(
        &db,
        "SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\'",
    );
    let decided = set(&[
        &CLEARED,
        &KEPT_TODAY,
        &ADDED_TODAY,
        &CHANGED_BY_A_RESTORE,
        &ENDS_WITH_A_CLEARED_ROW,
        &AS_IN_THE_BACKUP,
    ]);
    let undecided: Vec<_> = tables.difference(&decided).collect();
    assert!(
        undecided.is_empty(),
        "decide what a restore does with {undecided:?}: clear it or keep today's in snapshot/reset.rs, or list it here as it is in the backup"
    );
    let gone: Vec<_> = decided.difference(&tables).collect();
    assert!(gone.is_empty(), "no longer tables: {gone:?}");
}

#[test]
fn a_table_has_only_one_decision() {
    let sessions = set(&[&CLEARED, &KEPT_TODAY]);
    let groups = [
        sessions,
        set(&[&ADDED_TODAY]),
        set(&[&CHANGED_BY_A_RESTORE]),
        set(&[&ENDS_WITH_A_CLEARED_ROW]),
        set(&[&AS_IN_THE_BACKUP]),
    ];
    let mut seen = BTreeSet::new();
    for table in groups.into_iter().flatten() {
        assert!(seen.insert(table.clone()), "{table} has two decisions");
    }
}

#[test]
fn what_ends_with_a_cleared_row_is_never_called_restored() {
    let (_dir, db) = migrated();
    let cleared = set(&[&CLEARED]);
    let ended: BTreeSet<String> = names(&db, "SELECT name FROM sqlite_schema WHERE type='table'")
        .into_iter()
        .filter(|table| {
            let parents = names(
                &db,
                &format!("SELECT \"table\" FROM pragma_foreign_key_list('{table}') WHERE on_delete='CASCADE'"),
            );
            !cleared.contains(table) && !parents.is_disjoint(&cleared)
        })
        .collect();
    assert_eq!(ended, set(&[&ENDS_WITH_A_CLEARED_ROW]));
}
