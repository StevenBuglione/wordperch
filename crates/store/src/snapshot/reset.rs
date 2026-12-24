use std::path::Path;

use rusqlite::{Connection, OptionalExtension as _};

use super::SnapshotError;

pub(super) const CLEARED: [&str; 25] = [
    "admin_session_device",
    "admin_approval",
    "admin_trusted_device",
    "admin_account",
    "session_device",
    "admin_session",
    "bootstrap_challenge",
    "library_replacement_review",
    "shared_reading_receipt",
    "shared_reading",
    "voice_action",
    "voice_bookmark_turn",
    "display_command_receipt",
    "display_reader_session",
    "display_device",
    "display_pairing",
    "reading_evidence_writer",
    "account_session",
    "account_invitation",
    "reader_session",
    "local_provider_grant",
    "plugin_setup",
    "reader_ai_answer",
    "development_mode",
    "music_destination",
];

pub(crate) const NEVER_COPIED: [&str; 2] = ["backup_storage", "backup_storage_former"];

pub(crate) const KEPT_TODAY: [&str; 18] = [
    "reader_session",
    "session_device",
    "account_session",
    "admin_session",
    "admin_account",
    "admin_trusted_device",
    "admin_session_device",
    "display_device",
    "oidc_sign_in",
    "oidc_sign_in_display",
    "oidc_logout_token",
    "server_alert",
    "server_release",
    "push_device",
    "plugin_block_list",
    "telemetry_collector",
    "backup_storage",
    "backup_storage_former",
];

pub(crate) const ADDED_TODAY: [&str; 2] = ["signed_out_session", "ai_forgotten"];

pub(super) fn leave_out(file: &Path) -> Result<(), SnapshotError> {
    let mut db = Connection::open(file)?;
    let mut held = Vec::new();
    for table in NEVER_COPIED {
        let known: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?)",
            [table],
            |row| row.get(0),
        )?;
        if known && db.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table})"), [], |row| row.get(0))? {
            held.push(table);
        }
    }
    if held.is_empty() {
        return Ok(());
    }
    db.query_row("PRAGMA journal_mode=DELETE", [], |_| Ok(()))?;
    db.query_row("PRAGMA secure_delete=ON", [], |_| Ok(()))?;
    let tx = db.transaction()?;
    for table in held {
        tx.execute(&format!("DELETE FROM {table}"), [])?;
    }
    tx.commit()?;
    Ok(())
}

pub(super) fn reset(file: &Path) -> Result<(), SnapshotError> {
    let mut db = Connection::open(file)?;
    let tx = db.transaction()?;
    tx.execute_batch("PRAGMA defer_foreign_keys=ON")?;
    let table = |name: &str| -> rusqlite::Result<bool> {
        Ok(tx
            .query_row(
                "SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?",
                [name],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    };
    for name in CLEARED {
        if table(name)? {
            tx.execute(&format!("DELETE FROM {name}"), [])?;
        }
    }
    if table("ai_operation")? {
        tx.execute(
            "UPDATE ai_operation SET state='unknown',finished_at=unixepoch() WHERE finished_at IS NULL",
            [],
        )?;
    }
    if table("ai_card_review")? {
        tx.execute("DELETE FROM ai_card_action", [])?;
        tx.execute("UPDATE ai_card_review SET id=lower(hex(randomblob(16)))", [])?;
    }
    if table("metadata_schedule")? {
        tx.execute(
            "UPDATE metadata_schedule SET paused=1,etag=lower(hex(randomblob(16)))",
            [],
        )?;
        tx.execute(
            "UPDATE metadata_job SET state='blocked',fence=NULL,reason='restored_work_requires_review' \
             WHERE state IN ('queued','running')",
            [],
        )?;
    }
    if table("server_job")? {
        tx.execute("DELETE FROM server_job", [])?;
    }
    if table("study_prompt_job")? {
        tx.execute(
            "UPDATE study_prompt_job SET state='failed',fence=NULL,reason='restored_work_requires_review' \
             WHERE state IN ('queued','running')",
            [],
        )?;
    }
    tx.commit()?;
    db.query_row("PRAGMA journal_mode=DELETE", [], |_| Ok(()))?;
    Ok(())
}
