mod service;

use rusqlite::{Connection, OptionalExtension as _, params_from_iter};
use wordperch_core::utf16;
use wordperch_store::CachedReads as _;
use wordperch_store::Result;

fn table_has(db: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    Ok(db
        .query_row_cached(
            "SELECT 1 FROM pragma_table_info(?) WHERE name=?",
            [table, column],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

fn delete_where(db: &Connection, table: &str, column: &str, tail: &str, args: &[&str]) -> rusqlite::Result<usize> {
    if !table_has(db, table, column)? {
        return Ok(0);
    }
    db.execute(
        &format!("DELETE FROM {table} WHERE {column}=? {tail}"),
        params_from_iter(args),
    )
}

fn remove_legacy_receipts(db: &Connection, principal: &str, book: Option<&str>) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM legacy_note_receipt WHERE note_id IN (
            SELECT n.id FROM saved_study_note n JOIN reading_edition e ON e.id=n.edition_id
            WHERE n.principal_id=? AND (? IS NULL OR e.series_id=?))",
        rusqlite::params![principal, book, book],
    )?;
    Ok(())
}

fn forget_metadata(db: &Connection, principal: &str, book: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE metadata_schedule SET etag=lower(hex(randomblob(16))), updated_at=unixepoch()
         WHERE principal_id=? AND id IN (SELECT schedule_id FROM metadata_schedule_item WHERE series_id=?)",
        [principal, book],
    )?;
    delete_where(
        db,
        "metadata_schedule_item",
        "series_id",
        "AND schedule_id IN (SELECT id FROM metadata_schedule WHERE principal_id=?)",
        &[book, principal],
    )?;
    delete_where(
        db,
        "metadata_schedule",
        "principal_id",
        "AND NOT EXISTS (SELECT 1 FROM metadata_schedule_item WHERE schedule_id=metadata_schedule.id)",
        &[principal],
    )?;
    delete_where(
        db,
        "metadata_job",
        "principal_id",
        "AND series_id=?",
        &[principal, book],
    )?;
    delete_where(
        db,
        "metadata_batch",
        "principal_id",
        "AND NOT EXISTS (SELECT 1 FROM metadata_job WHERE batch_id=metadata_batch.id)",
        &[principal],
    )?;
    delete_where(
        db,
        "enrichment_field_revision",
        "owner_principal_id",
        "AND audience='private' AND edition_id IN (SELECT id FROM reading_edition WHERE series_id=?)",
        &[principal, book],
    )?;
    Ok(())
}

const BY_EDITION: [&str; 8] = [
    "reading_evidence_writer",
    "study_prompt_job",
    "note_search_fts",
    "assistant_turn",
    "display_presentation",
    "dictation_intake",
    "saved_study_note",
    "reader_note_revision",
];

const BY_EDITION_AFTER: [&str; 5] = [
    "reading_start",
    "reading_checkpoint_receipt",
    "reading_checkpoint",
    "confirmed_reading_range",
    "reader_chapter_completion",
];

const BY_BOOK: [&str; 18] = [
    "voice_bookmark_turn",
    "voice_action",
    "reader_bookmark",
    "ai_operation",
    "speech_receipt",
    "ai_book_policy",
    "ai_book_hidden",
    "reader_catch_up",
    "ask_history",
    "ai_message",
    "ai_thread",
    "ai_chat_book",
    "ai_project_book",
    "notebook_question",
    "notebook_pair",
    "notebook_trial",
    "notebook_rule",
    "notebook_page",
];

const BY_BOOK_AFTER: [&str; 19] = [
    "helper_event",
    "helper_run_shelf",
    "helper_run_row",
    "helper_run",
    "helper_row",
    "reader_open_edition",
    "reader_book_mark",
    "reading_app_download",
    "agent_activity",
    "offline_access",
    "reader_book_rating",
    "reader_original_cover",
    "reader_finish_event",
    "reader_reading_time",
    "reader_inbox_item",
    "reader_study",
    "note_draft",
    "reader_music",
    "reader_music_book",
];

pub fn forget_book<L: wordperch_reading_api::library::Library<wordperch_store::Sqlite>>(
    db: &Connection,
    principal: &str,
    book: &str,
) -> Result<()> {
    const EDITIONS: &str = "AND edition_id IN (SELECT id FROM reading_edition WHERE series_id=?)";
    const NOTES: &str = "(SELECT id FROM reader_note WHERE book_id=?)";
    forget_metadata(db, principal, book)?;
    remove_legacy_receipts(db, principal, Some(book))?;
    for table in BY_EDITION {
        delete_where(db, table, "principal_id", EDITIONS, &[principal, book])?;
    }
    L::forget_book_results(db, principal, book)?;
    for table in BY_EDITION_AFTER {
        delete_where(db, table, "principal_id", EDITIONS, &[principal, book])?;
    }
    for (table, column) in [
        ("note_suggestion", "note_id"),
        ("reader_note_revision", "note_id"),
        ("reader_note_absorbed", "into_id"),
    ] {
        delete_where(
            db,
            table,
            "principal_id",
            &format!("AND {column} IN {NOTES}"),
            &[principal, book],
        )?;
    }
    delete_where(db, "reader_note", "principal_id", "AND book_id=?", &[principal, book])?;
    for table in BY_BOOK {
        let tail = if table == "ai_message" {
            "AND thread_id IN (SELECT id FROM ai_thread WHERE book_id=?)"
        } else {
            "AND book_id=?"
        };
        delete_where(db, table, "principal_id", tail, &[principal, book])?;
    }
    for table in BY_BOOK_AFTER {
        let column = if table == "offline_access" {
            "work_id"
        } else {
            "book_id"
        };
        delete_where(
            db,
            table,
            "principal_id",
            &format!("AND {column}=?"),
            &[principal, book],
        )?;
    }
    Ok(())
}

const PERSONAL: [&str; 123] = [
    "helper_event",
    "helper_waits",
    "helper_run_shelf",
    "helper_run_row",
    "helper_run",
    "helper_row",
    "helper_due",
    "helper_version",
    "helper",
    "helper_reader",
    "development_mode",
    "admin_account",
    "ai_forgotten",
    "metadata_schedule",
    "metadata_batch",
    "metadata_unbound_import",
    "metadata_import_receipt",
    "enrichment_curator_grant",
    "reading_checkpoint_receipt",
    "reading_checkpoint",
    "reading_start",
    "audiobook_place_receipt",
    "audiobook_place",
    "audiobook_start",
    "audiobook_music",
    "audiobook_music_on",
    "confirmed_reading_range",
    "reader_chapter_completion",
    "reader_note",
    "reader_open_edition",
    "reader_bookmark",
    "highlight_day",
    "note_search_fts",
    "saved_study_note",
    "study_prompt_job",
    "assistant_turn",
    "audio_ticket",
    "dictation_intake",
    "catalog_progress",
    "catalog_sync",
    "display_presentation",
    "display_pairing",
    "display_device",
    "legacy_board",
    "legacy_client_outbox",
    "legacy_markdown_note",
    "legacy_recording",
    "vault_sync_conflict",
    "vault_sync_file",
    "reading_evidence_writer",
    "local_provider_grant",
    "voice_bookmark_turn",
    "voice_action",
    "ai_operation",
    "ai_book_policy",
    "ai_book_hidden",
    "ai_preference",
    "offline_access",
    "reader_spend_consent",
    "speech_consent",
    "speech_receipt",
    "reader_ai_agreement",
    "reader_ai_answer",
    "reader_ai_unresolved",
    "voice_consent",
    "voice_choice",
    "reader_catch_up",
    "ask_history",
    "reader_preference",
    "reader_book_mark",
    "reader_book_rating",
    "reader_original_cover",
    "push_device",
    "reader_inbox_item",
    "reader_finish_event",
    "reader_reading_time",
    "reader_reading_goal",
    "note_draft",
    "reader_study",
    "reader_note_revision",
    "reader_note_absorbed",
    "note_suggestion",
    "note_operation",
    "reader_oidc_identity",
    "oidc_pending",
    "oidc_sign_in",
    "reader_credential",
    "reader_vault_key",
    "reader_vault_key_before",
    "reading_app_download",
    "reading_app_password",
    "agent_activity",
    "api_key_use",
    "api_key",
    "plugin_reader_choice",
    "automation_event",
    "automation",
    "reader_font",
    "reader_shelf_book",
    "reader_shelf",
    "server_job",
    "ai_memory",
    "ai_message",
    "ai_chat_book",
    "ai_thread",
    "ai_project_book",
    "ai_project",
    "ai_task",
    "reader_music",
    "reader_music_book",
    "music_access",
    "video_access",
    "watch_places",
    "watch_history",
    "watch_off_tv",
    "music_destination",
    "notebook_question",
    "notebook_pair",
    "notebook_trial",
    "notebook_rule",
    "notebook_way",
    "notebook_page",
    "notebook_change",
];

fn record_withdrawn_keys(db: &Connection, principal: &str) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO installation_audit(action,occurred_at)
         SELECT ?2||id,unixepoch() FROM api_key WHERE principal_id=?1
         UNION ALL SELECT ?2||id,unixepoch() FROM reading_app_password WHERE principal_id=?1",
        [principal, wordperch_store::replace::KEY_WITHDRAWN],
    )?;
    Ok(())
}

pub fn forget_text(db: &Connection, book: &str) -> Result<()> {
    let editions = db
        .prepare_cached("SELECT id FROM reading_edition WHERE series_id=?")?
        .query_map([book], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for edition in &editions {
        db.execute_batch("SAVEPOINT forget_text")?;
        match drop_text(db, edition) {
            Ok(()) => db.execute_batch("RELEASE forget_text")?,
            Err(error) => {
                db.execute_batch("ROLLBACK TO forget_text; RELEASE forget_text")?;
                if error.sqlite_error_code() != Some(rusqlite::ErrorCode::ConstraintViolation) {
                    return Err(error.into());
                }
            }
        }
    }
    Ok(())
}

pub fn let_text_go(db: &Connection, digest: &str) -> Result<()> {
    let sections = db
        .prepare_cached(
            "SELECT r.rowid,r.edition_id,r.text FROM reading_resource r JOIN reading_edition e ON e.id=r.edition_id
             WHERE e.source_sha256=? AND r.sha256<>'' AND e.id NOT IN (SELECT id FROM edition_in_use WHERE source_sha256=e.source_sha256)",
        )?
        .query_map([digest], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                utf16::utf16_len(&r.get::<_, String>(2)?),
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (section, edition, length) in sections {
        db.execute("DELETE FROM reading_block WHERE edition_id=?", [&edition])?;
        db.execute("DELETE FROM edition_metadata WHERE edition_id=?", [&edition])?;
        db.execute(
            "UPDATE reading_resource SET text=?,sha256='' WHERE rowid=?",
            rusqlite::params![" ".repeat(length), section],
        )?;
    }
    Ok(())
}

fn drop_text(db: &Connection, edition: &str) -> rusqlite::Result<()> {
    db.execute("DELETE FROM reading_block WHERE edition_id=?", [edition])?;
    db.execute("DELETE FROM reading_resource WHERE edition_id=?", [edition])?;
    db.execute("DELETE FROM edition_metadata WHERE edition_id=?", [edition])?;
    db.execute("DELETE FROM reading_edition WHERE id=?", [edition])?;
    Ok(())
}

pub fn delete_profile(db: &Connection, principal: &str) -> Result<()> {
    db.execute_batch("PRAGMA defer_foreign_keys=ON")?;
    remove_legacy_receipts(db, principal, None)?;
    delete_where(
        db,
        "enrichment_field_revision",
        "owner_principal_id",
        "AND audience='private'",
        &[principal],
    )?;
    db.execute(
        "DELETE FROM automation_delivery WHERE automation_id IN (SELECT id FROM automation WHERE principal_id=?)",
        [principal],
    )?;
    record_withdrawn_keys(db, principal)?;
    for table in PERSONAL {
        delete_where(db, table, "principal_id", "", &[principal])?;
    }
    delete_where(db, "reader_session", "reader_id", "", &[principal])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personal_tables_are_named_once() {
        let unique: std::collections::HashSet<&str> = PERSONAL.iter().copied().collect();
        assert_eq!(unique.len(), PERSONAL.len());
    }
}
