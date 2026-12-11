package wordperch.server.assistant

import wordperch.server.content.*
import wordperch.server.install.*
import wordperch.server.library.*
import wordperch.server.providers.*
import wordperch.server.reading.*
import wordperch.server.study.*

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.nio.file.Files
import java.nio.file.Path
import java.sql.Connection
import java.util.UUID

@Serializable internal data class DictationReceipt(
    val id: String,
    val operationId: String,
    val state: String,
    val transcript: String? = null,
    val noteId: String? = null,
    val audioSha256: String,
    val audioBytes: Int,
)

@Serializable internal data class RetentionCleanupResult(
    val expiredStagingDeleted: Int,
    val expiredTicketsDeleted: Int,
    val expiredClarificationsCleared: Int,
)

internal fun interface SpeechTranscriber {
    fun transcribe(audioPath: Path): String
}

private const val MAX_DICTATION_BYTES = 8 * 1024 * 1024 // ~2 minutes PCM / compressed audio
private val decoderMarkerRegex = Regex("""(?i)^\s*(?:\[(?:blank_audio|silence|inaudible|music)]|\(blank audio\)|)\s*$""")

/**
 * Retryable dictation intake with idempotency by (principal, operationId).
 * Stages bounded audio bytes privately, transcribes locally, commits a durable study note + receipt
 * in one SQLite transaction, and deletes the staged audio file ONLY after the durable commit succeeds.
 */
internal fun ingestDictation(
    store: Store,
    stagingDir: Path,
    principal: String,
    editionId: String,
    href: String,
    offset: Int,
    operationId: String,
    audioBytes: ByteArray,
    transcriber: SpeechTranscriber,
    now: Long,
): DictationReceipt {
    if (audioBytes.isEmpty() || audioBytes.size > MAX_DICTATION_BYTES) {
        throw ReaderFailure("invalid_dictation_audio")
    }
    val audioSha = sha256(audioBytes)

    // Fast idempotent replay check before touching staging or running transcription.
    val existing = store.dataSource.connection.use { db ->
        db.prepareStatement("""
            SELECT id, audio_sha256, audio_bytes, state, transcript, note_id
            FROM dictation_intake WHERE principal_id=? AND operation_id=?
        """).use {
            it.setString(1, principal)
            it.setString(2, operationId)
            it.executeQuery().use { rs ->
                if (!rs.next()) null else Triple(
                    rs.getString(2),
                    rs.getString(4),
                    DictationReceipt(rs.getString(1), operationId, rs.getString(4), rs.getString(5), rs.getString(6), rs.getString(2), rs.getInt(3)),
                )
            }
        }
    }
    if (existing != null) {
        if (existing.first != audioSha) throw ReaderFailure("operation_reused")
        if (existing.second == "committed") return existing.third
    }

    Files.createDirectories(stagingDir)
    val intakeId = existing?.third?.id ?: UUID.randomUUID().toString()
    val stagedFile = stagingDir.resolve("$intakeId.bin")
    Files.write(stagedFile, audioBytes)

    store.transaction { db ->
        db.prepareStatement("""
            INSERT OR IGNORE INTO dictation_intake(
                id, principal_id, edition_id, href, utf16_offset, operation_id,
                audio_sha256, audio_bytes, state, staging_path, staging_expires_at, created_at
            ) VALUES(?,?,?,?,?,?,?,?,'staged',?,?,?)
        """).use {
            it.setString(1, intakeId)
            it.setString(2, principal)
            it.setString(3, editionId)
            it.setString(4, href)
            it.setInt(5, offset)
            it.setString(6, operationId)
            it.setString(7, audioSha)
            it.setInt(8, audioBytes.size)
            it.setString(9, stagedFile.toString())
            it.setLong(10, now + 3600)
            it.setLong(11, now)
            it.executeUpdate()
        }
    }

    val transcript = try {
        transcriber.transcribe(stagedFile).trim()
    } catch (_: Exception) {
        store.transaction { db ->
            db.prepareStatement("UPDATE dictation_intake SET state='failed' WHERE id=?").use {
                it.setString(1, intakeId)
                it.executeUpdate()
            }
        }
        throw ReaderFailure("transcription_unavailable")
    }

    if (transcript.isEmpty() || transcript.length > 1800 || decoderMarkerRegex.matches(transcript)) {
        // Reject empty/no-speech/decoder markers and release staged audio.
        Files.deleteIfExists(stagedFile)
        store.transaction { db ->
            db.prepareStatement("UPDATE dictation_intake SET state='failed', staging_path=NULL WHERE id=?").use {
                it.setString(1, intakeId)
                it.executeUpdate()
            }
        }
        throw ReaderFailure("empty_dictation_transcript")
    }

    val noteId = UUID.nameUUIDFromBytes("dictation:$principal:$operationId".encodeToByteArray()).toString()
    val committed = store.transaction { db ->
        // Recheck for concurrent commit on same operationId.
        db.prepareStatement("SELECT state, transcript, note_id FROM dictation_intake WHERE principal_id=? AND operation_id=?").use {
            it.setString(1, principal)
            it.setString(2, operationId)
            it.executeQuery().use { rs ->
                if (rs.next() && rs.getString(1) == "committed") {
                    return@transaction DictationReceipt(intakeId, operationId, "committed", rs.getString(2), rs.getString(3), audioSha, audioBytes.size)
                }
            }
        }
        val text = evidenceText(db, editionId, href)
        val safeStart = offset.coerceIn(0, text.length)
        val quoteEnd = (safeStart + 80).coerceAtMost(text.length).let { end ->
            if (wordperch.reader.validOffsets(text, safeStart, end)) end else (end - 1).coerceAtLeast(safeStart)
        }
        val quote = text.substring(safeStart, quoteEnd).ifBlank { text.take(40) }
        val prompt = StudyPrompt("Dictated note", quote, href, safeStart, quoteEnd)
        db.prepareStatement("""
            INSERT OR IGNORE INTO saved_study_note(id, principal_id, edition_id, href, source_job, content, created_at, original_reflection)
            VALUES(?,?,?,?,?,?,?,?)
        """).use {
            it.setString(1, noteId)
            it.setString(2, principal)
            it.setString(3, editionId)
            it.setString(4, href)
            it.setString(5, "dictation:$operationId")
            it.setString(6, Json.encodeToString(prompt))
            it.setLong(7, now)
            it.setString(8, transcript)
            it.executeUpdate()
        }
        val savedNote = readStudyNote(db, principal, editionId, noteId)
        indexNoteInFts(db, principal, editionId, savedNote)
        db.prepareStatement("""
            UPDATE dictation_intake SET state='committed', transcript=?, note_id=?, staging_path=NULL, completed_at=?
            WHERE id=?
        """).use {
            it.setString(1, transcript)
            it.setString(2, noteId)
            it.setLong(3, now)
            it.setString(4, intakeId)
            it.executeUpdate()
        }
        DictationReceipt(intakeId, operationId, "committed", transcript, noteId, audioSha, audioBytes.size)
    }

    // Delete staged pending audio ONLY after durable SQLite commit succeeded.
    Files.deleteIfExists(stagedFile)
    return committed
}

/**
 * Fake-clock-testable retention cleanup: removes expired staged audio, expired audio tickets,
 * and expired pending clarification options while preserving all committed notes and revision history.
 */
internal fun cleanupExpiredRetention(db: Connection, now: Long): RetentionCleanupResult {
    val expiredFiles = db.prepareStatement("""
        SELECT id, staging_path FROM dictation_intake
        WHERE state IN ('staged','failed') AND staging_path IS NOT NULL AND staging_expires_at<=?
    """).use {
        it.setLong(1, now)
        it.executeQuery().use { rs ->
            buildList { while (rs.next()) add(rs.getString(1) to rs.getString(2)) }
        }
    }
    for ((id, path) in expiredFiles) {
        path?.let { p -> try { Files.deleteIfExists(Path.of(p)) } catch (_: Exception) {} }
        db.prepareStatement("UPDATE dictation_intake SET state='expired', staging_path=NULL WHERE id=?").use {
            it.setString(1, id)
            it.executeUpdate()
        }
    }
    val ticketsDeleted = db.prepareStatement("DELETE FROM audio_ticket WHERE expires_at<=? OR consumed=1").use {
        it.setLong(1, now)
        it.executeUpdate()
    }
    val clarificationsCleared = db.prepareStatement("""
        UPDATE assistant_turn SET pending_options_json=NULL, pending_expires_at=NULL
        WHERE pending_expires_at IS NOT NULL AND pending_expires_at<=?
    """).use {
        it.setLong(1, now)
        it.executeUpdate()
    }
    return RetentionCleanupResult(expiredFiles.size, ticketsDeleted, clarificationsCleared)
}
