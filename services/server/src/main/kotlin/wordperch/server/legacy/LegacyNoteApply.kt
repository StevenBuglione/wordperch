package wordperch.server.legacy

import wordperch.server.http.*
import wordperch.server.install.*
import wordperch.server.providers.*

import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.sql.Connection
import java.util.UUID
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.longOrNull
import wordperch.reader.validOffsets

@Serializable internal data class LegacyNoteApproval(
    val archiveSha256: String, val note: String, val reader: String, val edition: String, val href: String, val offset: Int,
)

@Serializable internal data class AppliedLegacyNote(
    val archiveSha256: String, val sourceNote: String, val noteId: String, val revisions: Int,
)

private data class SourceRevision(val id: String, val parent: String, val payload: JsonObject)
private val sourceNoteId = Regex("[A-Za-z0-9_-]{1,96}")
private val sourceHash = Regex("[a-f0-9]{64}")

internal fun applyLegacyNote(store: Store, source: Path, approvalFile: Path): AppliedLegacyNote {
    require(Files.isRegularFile(approvalFile, NOFOLLOW_LINKS) && Files.size(approvalFile) in 1..16_384) {
        "Supply a regular note review JSON file of at most 16 KiB."
    }
    val approval = Json.decodeFromString<LegacyNoteApproval>(Files.readString(approvalFile))
    require(sourceHash.matches(approval.archiveSha256) && sourceNoteId.matches(approval.note) &&
        approval.reader.isNotBlank() && approval.edition.isNotBlank() && approval.href.length in 1..1024 && approval.offset >= 0) {
        "The note review fields are invalid."
    }
    val history = readLegacyVerifiedDatabase(source) { digest, legacy ->
        require(digest == approval.archiveSha256) { "The reviewed V1 archive does not match this file." }
        readSourceHistory(legacy, approval.note)
    }
    val original = history.first().payload
    val digest = original.string("edition", 64).also { require(sourceHash.matches(it)) { "The note lacks a verified EPUB fingerprint." } }
    val quote = original.string("quote", 4000)
    val headline = original.string("headline", 84)
    val createdAt = (original["created"] as? JsonPrimitive)?.longOrNull?.takeIf { it >= 0 }?.div(1000)
        ?: error("Invalid source note creation date.")
    val operation = UUID.nameUUIDFromBytes("legacy-note:${approval.archiveSha256}/${approval.note}".encodeToByteArray()).toString()
    val review = verifier(Json.encodeToString(approval))
    val result = AppliedLegacyNote(approval.archiveSha256, approval.note, operation, history.size)
    return store.transaction { db ->
        db.prepareStatement("SELECT review FROM legacy_note_receipt WHERE operation=?").use {
            it.setString(1, operation)
            it.executeQuery().use { rows ->
                if (rows.next()) {
                    require(rows.getBytes(1).contentEquals(review)) { "This V1 note already has a different reviewed import." }
                    return@transaction result
                }
            }
        }
        val text = db.prepareStatement("""
            SELECT t.text FROM reading_resource t JOIN reading_edition e ON e.id=t.edition_id
            JOIN library_series s ON s.id=e.series_id JOIN library_active_source a ON a.connection_id=s.connection_id
            JOIN library_reader r ON r.id=? AND r.active=1 AND r.connection_id=a.connection_id
            WHERE t.edition_id=? AND e.source_sha256=? AND t.href=?
        """).use {
            it.setString(1, approval.reader)
            it.setString(2, approval.edition)
            it.setString(3, digest)
            it.setString(4, approval.href)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        }
        require(text != null) { "The reviewed reader and edition fingerprint do not match a prepared resource." }
        require(approval.offset <= text.length - quote.length && validOffsets(text, approval.offset, approval.offset + quote.length) &&
            text.startsWith(quote, approval.offset)) { "The V1 quote does not occur at the reviewed UTF-16 position." }
        val entry = StudyPrompt(headline, quote, approval.href, approval.offset, approval.offset + quote.length)
        db.prepareStatement("""
            INSERT INTO saved_study_note(id,principal_id,edition_id,href,source_job,content,created_at,original_reflection)
            VALUES(?,?,?,?,?,?,?,?)
        """).use {
            it.setString(1, operation)
            it.setString(2, approval.reader)
            it.setString(3, approval.edition)
            it.setString(4, approval.href)
            it.setString(5, "legacy:$operation")
            it.setString(6, Json.encodeToString(entry))
            it.setLong(7, createdAt)
            it.setString(8, original.string("text", 32_000))
            it.executeUpdate()
        }
        db.prepareStatement("""
            INSERT INTO study_note_revision(note_id,revision,reflection,operation,request,created_at)
            VALUES(?,?,?,?,?,?)
        """).use {
            history.drop(1).forEachIndexed { index, revision ->
                it.setString(1, operation)
                it.setInt(2, index + 2)
                it.setString(3, revision.payload.string("text", 32_000))
                it.setString(4, "legacy:${revision.id}")
                it.setString(5, "legacy import")
                it.setLong(6, createdAt)
                it.addBatch()
            }
            it.executeBatch()
        }
        db.prepareStatement("INSERT INTO legacy_note_receipt VALUES(?,?,?,?)").use {
            it.setString(1, operation)
            it.setBytes(2, review)
            it.setString(3, operation)
            it.setString(4, Json.encodeToString<List<JsonElement>>(history.map(SourceRevision::payload)))
            it.executeUpdate()
        }
        result
    }
}

private fun readSourceHistory(db: Connection, note: String): List<SourceRevision> {
    val head = db.prepareStatement("SELECT CASE WHEN length(payload)<=64000 THEN payload END FROM structured_notes WHERE id=?").use {
        it.setString(1, note)
        it.executeQuery().use { rows -> if (rows.next()) rows.getString(1)?.let(::sourcePayload) else null }
    } ?: error("Missing or invalid V1 structured note.")
    val history = db.prepareStatement("""
        SELECT revision,parent,CASE WHEN length(payload)<=64000 THEN payload END
        FROM structured_note_revisions WHERE id=? LIMIT 101
    """).use {
        it.setString(1, note)
        it.executeQuery().use { rows ->
            buildMap {
                while (rows.next()) {
                    val id = rows.getString(1)
                    val payload = rows.getString(3)?.let(::sourcePayload) ?: error("A source revision exceeds the import limit.")
                    require(sourceNoteId.matches(id) && payload.string("id", 96) == note && payload.string("revision", 96) == id) {
                        "Source revision identifiers differ."
                    }
                    put(id, SourceRevision(id, rows.getString(2), payload))
                }
            }
        }
    }
    require(history.size in 1..100) { "Source note history must contain 1 to 100 revisions." }
    val chain = mutableListOf<SourceRevision>()
    var id = head.string("revision", 96)
    while (id.isNotEmpty()) {
        require(chain.size < history.size) { "The source revision history contains a cycle." }
        val revision = history[id] ?: error("A parent revision is missing.")
        chain += revision
        id = revision.parent
    }
    require(chain.size == history.size && chain.first().payload == head) { "The source note has conflicting revisions." }
    require(chain.all { it.payload["edition"] == head["edition"] && it.payload["quote"] == head["quote"] &&
        it.payload["created"] == head["created"] }) { "The source note anchor changed between revisions." }
    return chain.asReversed()
}

private fun sourcePayload(text: String): JsonObject =
    Json.parseToJsonElement(text) as? JsonObject ?: error("Invalid source note payload.")

private fun JsonObject.string(field: String, limit: Int): String =
    (this[field] as? JsonPrimitive)?.takeIf(JsonPrimitive::isString)?.content?.takeIf { it.isNotBlank() && it.length <= limit }
        ?: error("Invalid source note field: $field.")
