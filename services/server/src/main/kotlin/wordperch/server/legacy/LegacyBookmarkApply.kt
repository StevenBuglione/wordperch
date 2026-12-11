package wordperch.server.legacy

import wordperch.server.install.*
import wordperch.server.reading.*

import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.time.Instant
import java.util.UUID
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.reader.validOffsets

@Serializable internal data class LegacyBookmarkApproval(
    val archiveSha256: String, val record: Int, val reader: String, val edition: String, val href: String,
    val offset: Int, val quote: String, val expectedRevision: Int,
)

@Serializable internal data class AppliedLegacyBookmark(val archiveSha256: String, val record: Int, val checkpoint: Checkpoint)

internal fun applyLegacyBookmark(store: Store, source: Path, approvalFile: Path): AppliedLegacyBookmark {
    require(Files.isRegularFile(approvalFile, NOFOLLOW_LINKS) && Files.size(approvalFile) in 1..16_384) {
        "Supply a regular bookmark review JSON file of at most 16 KiB."
    }
    val approval = Json.decodeFromString<LegacyBookmarkApproval>(Files.readString(approvalFile))
    require(approval.record >= 1 && approval.reader.isNotBlank() && approval.edition.isNotBlank() &&
        approval.href.length in 1..1024 && approval.offset >= 0 && approval.expectedRevision >= 0 &&
        approval.quote.length in 4..240 && approval.quote.isNotBlank()) { "The bookmark review fields are invalid." }
    val archive = reviewLegacySnapshot(source)
    require(archive.inventory.archiveSha256 == approval.archiveSha256) { "The reviewed V1 archive does not match this file." }
    val old = archive.bookmarks.getOrNull(approval.record - 1)
    require(old?.disposition == "reanchor_review_required" && old.sourceSha256 != null) {
        "This V1 record requires a verified EPUB and a reviewed exact location."
    }
    val operation = UUID.nameUUIDFromBytes("legacy-bookmark:${approval.archiveSha256}/${approval.record}".encodeToByteArray()).toString()
    val bookmark = store.transaction { db ->
        val reviewFingerprint = verifier(Json.encodeToString(approval))
        val applied = db.prepareStatement("SELECT review FROM legacy_bookmark_receipt WHERE operation=?").use {
            it.setString(1, operation)
            it.executeQuery().use { rows -> if (rows.next()) rows.getBytes(1) else null }
        }
        require(applied == null || applied.contentEquals(reviewFingerprint)) { "This V1 record already has a different reviewed import." }
        // The operator selects a single active principal and a prepared edition within that principal's source generation.
        val text = db.prepareStatement("""
            SELECT t.text FROM reading_edition e JOIN reading_resource t ON t.edition_id=e.id
                JOIN library_series s ON s.id=e.series_id JOIN library_active_source a ON a.connection_id=s.connection_id
                JOIN library_reader r ON r.id=? AND r.active=1 AND r.connection_id=a.connection_id
            WHERE e.id=? AND e.source_sha256=? AND t.href=?
        """).use {
            it.setString(1, approval.reader)
            it.setString(2, approval.edition)
            it.setString(3, old.sourceSha256)
            it.setString(4, approval.href)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        }
        require(text != null) { "The reviewed principal and edition fingerprint do not match prepared text." }
        require(approval.offset <= text.length - approval.quote.length &&
            validOffsets(text, approval.offset, approval.offset + approval.quote.length) &&
            text.startsWith(approval.quote, approval.offset)) { "The reviewed quote does not occur at the approved UTF-16 position." }
        val write = saveCheckpoint(db, approval.reader, approval.edition, operation, approval.expectedRevision,
            CheckpointRequest(approval.href, approval.offset))
        val saved = (write as? CheckpointWrite.Saved)?.checkpoint
        require(saved != null) { "The bookmark revision or earlier import differs. Review the current position before importing." }
        if (applied == null) {
            db.prepareStatement("INSERT INTO legacy_bookmark_receipt VALUES(?,?)").use {
                it.setString(1, operation)
                it.setBytes(2, reviewFingerprint)
                it.executeUpdate()
            }
            db.prepareStatement("INSERT INTO installation_audit(action,occurred_at) VALUES('legacy-bookmark-applied',?)").use {
                it.setLong(1, Instant.now().epochSecond)
                it.executeUpdate()
            }
        }
        saved
    }
    return AppliedLegacyBookmark(approval.archiveSha256, approval.record, bookmark)
}
