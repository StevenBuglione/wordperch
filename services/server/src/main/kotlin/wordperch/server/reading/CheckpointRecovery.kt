package wordperch.server.reading

import wordperch.server.install.*
import wordperch.server.library.*

import java.sql.Connection
import java.util.UUID
import kotlinx.serialization.Serializable

@Serializable internal data class CheckpointRecoveryCode(val code: String, val expiresAt: Long)
@Serializable internal data class CheckpointRecoveryInput(val code: String)
@Serializable internal data class CheckpointRecoveryPreview(val sourceGeneration: Int, val href: String, val offset: Int)

internal fun exportCheckpointRecovery(db: Connection, reader: String, edition: String, now: Long): CheckpointRecoveryCode {
    val position = checkpoint(db, reader, edition) ?: throw ReaderFailure("checkpoint_recovery_missing")
    val expires = now + 30 * 24 * 3600L
    val code = secretToken()
    db.prepareStatement("DELETE FROM checkpoint_recovery WHERE expires_at<=?").use {
        it.setLong(1, now)
        it.executeUpdate()
    }
    db.prepareStatement("""
        DELETE FROM checkpoint_recovery WHERE previous_principal=? AND previous_edition=? AND accepted_principal IS NULL
    """).use {
        it.setString(1, reader)
        it.setString(2, edition)
        it.executeUpdate()
    }
    db.prepareStatement("INSERT INTO checkpoint_recovery VALUES(?,?,?,?,?,?,?,NULL,NULL)").use {
        it.setBytes(1, verifier(code))
        it.setString(2, reader)
        it.setString(3, edition)
        it.setString(4, position.href)
        it.setInt(5, position.offset)
        it.setString(6, UUID.randomUUID().toString())
        it.setLong(7, expires)
        it.executeUpdate()
    }
    return CheckpointRecoveryCode(code, expires)
}

private data class Recovery(val preview: CheckpointRecoveryPreview, val operation: String, val accepted: Boolean)

private fun recovery(db: Connection, reader: String, edition: String, code: String, now: Long): Recovery {
    val position = db.prepareStatement("""
        SELECT original.generation,r.href,r.utf16_offset,r.operation_id,r.accepted_principal,r.accepted_edition
        FROM checkpoint_recovery r
        JOIN library_reader oldreader ON oldreader.id=r.previous_principal
        JOIN library_connection original ON original.id=oldreader.connection_id
        JOIN library_reader newreader ON newreader.id=?1
        JOIN library_connection target ON target.id=newreader.connection_id
        JOIN reading_edition prior ON prior.id=r.previous_edition
        JOIN reading_edition current ON current.id=?2
        JOIN reading_resource previous_text ON previous_text.edition_id=prior.id AND previous_text.href=r.href
        JOIN reading_resource current_text ON current_text.edition_id=current.id AND current_text.href=r.href
        WHERE r.verifier=?3 AND r.expires_at>?4 AND original.generation<target.generation
            AND prior.source_sha256=current.source_sha256 AND prior.text_version=current.text_version
            AND previous_text.sha256=current_text.sha256
    """).use {
        it.setString(1, reader)
        it.setString(2, edition)
        it.setBytes(3, verifier(code))
        it.setLong(4, now)
        it.executeQuery().use { rows ->
            if (!rows.next()) throw ReaderFailure("checkpoint_recovery_invalid")
            val accepted = rows.getString(5)
            if (accepted != null && (accepted != reader || rows.getString(6) != edition))
                throw ReaderFailure("checkpoint_recovery_invalid")
            Recovery(CheckpointRecoveryPreview(rows.getInt(1), rows.getString(2), rows.getInt(3)), rows.getString(4), accepted != null)
        }
    }
    if (!position.accepted && checkpoint(db, reader, edition) != null) throw ReaderFailure("checkpoint_recovery_conflict")
    return position
}

internal fun previewCheckpointRecovery(db: Connection, reader: String, edition: String, code: String, now: Long) =
    recovery(db, reader, edition, code, now).preview

internal fun restoreCheckpointRecovery(db: Connection, reader: String, edition: String, code: String, now: Long): Checkpoint {
    val position = recovery(db, reader, edition, code, now)
    val saved = saveCheckpoint(db, reader, edition, position.operation, 0, CheckpointRequest(position.preview.href, position.preview.offset))
    if (saved !is CheckpointWrite.Saved) throw ReaderFailure("checkpoint_recovery_conflict")
    if (!position.accepted) {
        db.prepareStatement("UPDATE checkpoint_recovery SET accepted_principal=?,accepted_edition=? WHERE verifier=?").use {
            it.setString(1, reader)
            it.setString(2, edition)
            it.setBytes(3, verifier(code))
            it.executeUpdate()
        }
        db.prepareStatement("INSERT INTO installation_audit(action,occurred_at) VALUES('archived-checkpoint-restored',?)").use {
            it.setLong(1, now)
            it.executeUpdate()
        }
    }
    return saved.checkpoint
}
