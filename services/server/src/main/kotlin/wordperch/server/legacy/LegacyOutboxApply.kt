package wordperch.server.legacy

import wordperch.server.content.*
import wordperch.server.install.*

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.time.Instant
import java.util.UUID

@Serializable internal data class LegacyClientOutboxNote(val id: String, val text: String)

@Serializable internal data class LegacyClientOutboxPayload(
    val bookId: String,
    val edition: String,
    val base: String = "",
    val notes: List<LegacyClientOutboxNote> = emptyList(),
    val progress: JsonObject? = null,
    val pendingRecordings: List<String> = emptyList(),
)

@Serializable internal data class LegacyOutboxApproval(
    val origin: String,
    val reader: String,
    val payloadSha256: String,
)

@Serializable internal data class AppliedLegacyOutbox(
    val id: String,
    val origin: String,
    val reader: String,
    val editionSha256: String,
    val payloadSha256: String,
    val pendingNotes: Int,
    val pendingRecordings: Int,
    val hasProgress: Boolean,
)

private val outboxShaRegex = Regex("[a-f0-9]{64}")
private val originLabelRegex = Regex("[a-z0-9._-]{1,48}")
private val outboxJson = Json { ignoreUnknownKeys = true }

internal fun applyLegacyClientOutbox(store: Store, outboxFile: Path, approvalFile: Path): AppliedLegacyOutbox {
    require(Files.isRegularFile(outboxFile, NOFOLLOW_LINKS) && Files.size(outboxFile) in 1..262_144) {
        "Supply a regular device outbox JSON file of at most 256 KiB."
    }
    require(Files.isRegularFile(approvalFile, NOFOLLOW_LINKS) && Files.size(approvalFile) in 1..16_384) {
        "Supply a regular outbox review JSON file of at most 16 KiB."
    }
    val rawBytes = Files.readAllBytes(outboxFile)
    val actualSha = sha256(rawBytes)
    val approval = outboxJson.decodeFromString<LegacyOutboxApproval>(Files.readString(approvalFile))
    require(originLabelRegex.matches(approval.origin) && approval.reader.isNotBlank() && outboxShaRegex.matches(approval.payloadSha256)) {
        "The outbox review fields are invalid."
    }
    require(actualSha == approval.payloadSha256) { "The device outbox digest does not match the review." }
    val rawText = rawBytes.decodeToString(throwOnInvalidSequence = true)
    val payload = outboxJson.decodeFromString<LegacyClientOutboxPayload>(rawText)
    require(outboxShaRegex.matches(payload.edition)) { "The device outbox lacks a verified EPUB fingerprint." }

    val id = UUID.nameUUIDFromBytes("legacy-outbox:${approval.origin}:$actualSha".encodeToByteArray()).toString()
    val now = Instant.now().epochSecond
    return store.transaction { db ->
        val readerOk = db.prepareStatement("""
            SELECT 1 FROM library_reader r JOIN library_active_source a ON a.connection_id=r.connection_id
            WHERE r.id=? AND r.active=1
        """).use {
            it.setString(1, approval.reader)
            it.executeQuery().use { rs -> rs.next() }
        }
        require(readerOk) { "The reviewed reader is not active in this installation." }

        val existingOwner = db.prepareStatement("SELECT principal_id FROM legacy_client_outbox WHERE id=?").use {
            it.setString(1, id)
            it.executeQuery().use { rs -> if (rs.next()) rs.getString(1) else null }
        }
        if (existingOwner != null) {
            require(existingOwner == approval.reader) { "This device outbox was already imported for a different reader." }
        } else {
            db.prepareStatement("""
                INSERT INTO legacy_client_outbox(
                    id, principal_id, origin_label, edition_sha256, payload_sha256,
                    pending_notes_count, pending_recordings_count, has_progress, payload_json, created_at
                ) VALUES(?,?,?,?,?,?,?,?,?,?)
            """).use {
                it.setString(1, id)
                it.setString(2, approval.reader)
                it.setString(3, approval.origin)
                it.setString(4, payload.edition)
                it.setString(5, actualSha)
                it.setInt(6, payload.notes.size)
                it.setInt(7, payload.pendingRecordings.size)
                it.setInt(8, if (payload.progress != null) 1 else 0)
                it.setString(9, rawText)
                it.setLong(10, now)
                it.executeUpdate()
            }
        }
        AppliedLegacyOutbox(
            id = id,
            origin = approval.origin,
            reader = approval.reader,
            editionSha256 = payload.edition,
            payloadSha256 = actualSha,
            pendingNotes = payload.notes.size,
            pendingRecordings = payload.pendingRecordings.size,
            hasProgress = payload.progress != null,
        )
    }
}
