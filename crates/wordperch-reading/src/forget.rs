//! Taking a reader's data away (Kotlin `ReaderAccountStore.forgetBook` and `deleteProfile`): one book's private
//! reading data, or the reader's whole WordPerch profile. Kavita's own account, files and progress are never touched,
//! and shared results (published metadata, the admin's records) stay.
//!
//! Both run in the caller's transaction, statement by statement in Kotlin's order. Like Kotlin's `deleteWhere`, a
//! table without the column named is skipped.

use rusqlite::{Connection, OptionalExtension as _, params_from_iter};
use wordperch_accounts::Result;
use wordperch_library::suggestions;

/// `tableHas`: whether `table` has `column`.
fn table_has(db: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM pragma_table_info(?) WHERE name=?",
            [table, column],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// `deleteWhere`: `DELETE FROM table WHERE column=? tail`, with `args` bound in order; nothing when the table
/// lacks the column.
fn delete_where(db: &Connection, table: &str, column: &str, tail: &str, args: &[&str]) -> rusqlite::Result<usize> {
    if !table_has(db, table, column)? {
        return Ok(0);
    }
    db.execute(
        &format!("DELETE FROM {table} WHERE {column}=? {tail}"),
        params_from_iter(args),
    )
}

/// `removeLegacyReceipts`: imports' receipts point at saved study notes without `ON DELETE CASCADE`.
fn remove_legacy_receipts(db: &Connection, principal: &str, book: Option<&str>) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM legacy_note_receipt WHERE note_id IN (
            SELECT n.id FROM saved_study_note n JOIN reading_edition e ON e.id=n.edition_id
            WHERE n.principal_id=? AND (? IS NULL OR e.series_id=?))",
        rusqlite::params![principal, book, book],
    )?;
    Ok(())
}

/// `forgetMetadata`: the book leaves the reader's schedules and batches; a changed schedule's open editor goes stale.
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

/// Tables keyed by the book's editions, in `forgetBook`'s first loop.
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

/// Tables keyed by the book's editions, after the notebook's accept results.
const BY_EDITION_AFTER: [&str; 4] = [
    "reading_checkpoint_receipt",
    "reading_checkpoint",
    "confirmed_reading_range",
    "reader_chapter_completion",
];

/// Tables keyed by `book_id`, after the reader's notes.
const BY_BOOK: [&str; 7] = [
    "voice_bookmark_turn",
    "reader_bookmark",
    "ai_operation",
    "ai_book_policy",
    "ask_history",
    "ai_message",
    "ai_thread",
];

/// Tables keyed by `book_id`, after the conversations.
const BY_BOOK_AFTER: [&str; 10] = [
    "reader_book_mark",
    "reading_app_download",
    "agent_activity",
    "offline_access",
    "reader_book_rating",
    "reader_finish_event",
    "reader_reading_time",
    "reader_inbox_item",
    "reader_study",
    "note_draft",
];

/// `forgetBook`: forgets the reader's private reading data about `book` and the jobs that could make it again.
/// Shared results stay published.
pub fn forget_book(db: &Connection, principal: &str, book: &str) -> Result<()> {
    const EDITIONS: &str = "AND edition_id IN (SELECT id FROM reading_edition WHERE series_id=?)";
    const NOTES: &str = "(SELECT id FROM reader_note WHERE book_id=?)";
    forget_metadata(db, principal, book)?;
    remove_legacy_receipts(db, principal, Some(book))?;
    for table in BY_EDITION {
        delete_where(db, table, "principal_id", EDITIONS, &[principal, book])?;
    }
    suggestions::forget_book_results(db, principal, book)?;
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
        // Conversations about the book (#211): their messages, then the threads.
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

/// The reader's own records, children first (`personal`). Shared metadata, the admin's records and Kavita stay.
const PERSONAL: [&str; 71] = [
    "metadata_schedule",
    "metadata_batch",
    "metadata_unbound_import",
    "metadata_import_receipt",
    "enrichment_curator_grant",
    "reading_checkpoint_receipt",
    "reading_checkpoint",
    "confirmed_reading_range",
    "reader_chapter_completion",
    "reader_note",
    "reader_bookmark",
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
    "ai_operation",
    "ai_book_policy",
    "ai_preference",
    "offline_access",
    "reader_spend_consent",
    "ask_history",
    "reader_preference",
    "reader_book_mark",
    "reader_book_rating",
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
    // The vault: deleting the reader's data key leaves any copy of their ciphertext unopenable. The audit stays.
    "reader_credential",
    "reader_vault_key",
    // Reading apps (#129): their download log first, then the passwords it names.
    "reading_app_download",
    "reading_app_password",
    // AI agents over MCP (#109) and scripts' API keys (#149): their logs first, then the keys. Plugins' choices.
    "agent_activity",
    "api_key_use",
    "api_key",
    "plugin_reader_choice",
    // Automations (#108): their deliveries went first; then the events and the automations with their secrets.
    "automation_event",
    "automation",
    // Fonts (#144); collections and smart shelves (#135), a collection's books first.
    "reader_font",
    "reader_shelf_book",
    "reader_shelf",
    // Server jobs (#150) run for this reader; AI conversations (#211), messages first, and AI tasks (#212).
    "server_job",
    "ai_message",
    "ai_thread",
    "ai_task",
];

/// `deleteProfile`: deletes the reader's WordPerch profile and signs them out everywhere, foreign keys checked at
/// the end of the transaction. Their Kavita account and books stay.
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
