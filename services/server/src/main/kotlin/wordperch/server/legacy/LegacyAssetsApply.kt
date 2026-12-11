package wordperch.server.legacy

import wordperch.server.content.*
import wordperch.server.install.*

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import org.apache.commons.compress.archivers.zip.ZipFile
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import java.sql.Connection
import java.time.Instant
import java.util.UUID

@Serializable internal data class LegacyAssetsApproval(
    val archiveSha256: String,
    val reader: String,
)

@Serializable internal data class AppliedLegacyAssets(
    val archiveSha256: String,
    val reader: String,
    val markdownImported: Int,
    val markdownConflictQuarantined: Int,
    val boardsImported: Int,
    val recordingsImported: Int,
)

@Serializable internal data class LegacyCategoryReconciliation(
    val category: String,
    val total: Int,
    val imported: Int,
    val quarantined: Int,
    val pendingReview: Int,
    val expired: Int,
    val unaccounted: Int,
)

@Serializable internal data class LegacyReconciliationReport(
    val archiveSha256: String,
    val categories: List<LegacyCategoryReconciliation>,
    val totalUnaccounted: Int,
)

private val legacyShaPattern = Regex("[a-f0-9]{64}")
private val frontmatterIdRegex = Regex("""(?m)^wordperch_id:\s*"?([A-Za-z0-9_-]{1,96})"?\s*$""")

private data class ExtractedMarkdown(val path: String, val legacyId: String, val content: String, val sha256: String)
private data class ExtractedBoard(val id: String, val created: Long, val scene: String, val media: String?, val asset: ByteArray?)
private data class ExtractedRecording(val id: String, val meta: String, val status: String, val pcm: ByteArray?)

internal fun applyLegacyAssets(store: Store, assetsDir: Path, source: Path, approvalFile: Path): AppliedLegacyAssets {
    require(Files.isRegularFile(approvalFile, NOFOLLOW_LINKS) && Files.size(approvalFile) in 1..16_384) {
        "Supply a regular legacy asset review JSON file of at most 16 KiB."
    }
    val approval = Json.decodeFromString<LegacyAssetsApproval>(Files.readString(approvalFile))
    require(legacyShaPattern.matches(approval.archiveSha256) && approval.reader.isNotBlank()) {
        "The legacy asset review fields are invalid."
    }

    val (boards, recordings) = readLegacyVerifiedDatabase(source) { digest, legacy ->
        require(digest == approval.archiveSha256) { "The reviewed V1 archive does not match this file." }
        extractBoards(legacy) to extractRecordings(legacy)
    }
    val markdownFiles = extractVaultMarkdown(source)
    val now = Instant.now().epochSecond

    val boardDir = Files.createDirectories(assetsDir.resolve("legacy-boards"))
    val recordingDir = Files.createDirectories(assetsDir.resolve("legacy-recordings"))

    val boardDigests = boards.associate { board ->
        board.id to board.asset?.let { bytes ->
            val digest = sha256(bytes)
            writeAssetAtomically(boardDir, "$digest.bin", bytes)
            digest
        }
    }
    val recordingDigests = recordings.associate { rec ->
        rec.id to rec.pcm?.let { bytes ->
            val digest = sha256(bytes)
            writeAssetAtomically(recordingDir, "$digest.pcm", bytes)
            digest
        }
    }

    return store.transaction { db ->
        // Verify reader exists and is active on the active source.
        val readerOk = db.prepareStatement("""
            SELECT 1 FROM library_reader r JOIN library_active_source a ON a.connection_id=r.connection_id
            WHERE r.id=? AND r.active=1
        """).use {
            it.setString(1, approval.reader)
            it.executeQuery().use { rs -> rs.next() }
        }
        require(readerOk) { "The reviewed reader is not active in this installation." }

        // Ensure archive wasn't already imported under a different principal.
        for (table in listOf("legacy_markdown_note", "legacy_board", "legacy_recording")) {
            db.prepareStatement("SELECT DISTINCT principal_id FROM $table WHERE archive_sha256=?").use {
                it.setString(1, approval.archiveSha256)
                it.executeQuery().use { rs ->
                    while (rs.next()) {
                        require(rs.getString(1) == approval.reader) {
                            "This V1 archive already has assets imported for a different reader."
                        }
                    }
                }
            }
        }

        // Import Markdown notes, quarantining duplicate/conflicting wordperch_id entries rather than overwriting.
        val seenIds = mutableSetOf<String>()
        var mdImported = 0
        var mdQuarantined = 0
        for (note in markdownFiles.sortedBy { it.path }) {
            val existingStatus = db.prepareStatement(
                "SELECT status, content_sha256 FROM legacy_markdown_note WHERE archive_sha256=? AND vault_path=?"
            ).use {
                it.setString(1, approval.archiveSha256)
                it.setString(2, note.path)
                it.executeQuery().use { rs -> if (rs.next()) rs.getString(1) to rs.getString(2) else null }
            }
            if (existingStatus != null) {
                require(existingStatus.second == note.sha256) { "Previously imported Markdown note content changed." }
                seenIds.add(note.legacyId)
                if (existingStatus.first == "imported") mdImported++ else mdQuarantined++
                continue
            }
            val status = if (note.legacyId.isNotEmpty() && !seenIds.add(note.legacyId)) {
                mdQuarantined++
                "conflict_quarantined"
            } else {
                mdImported++
                "imported"
            }
            val id = UUID.nameUUIDFromBytes("legacy-md:${approval.archiveSha256}/${note.path}".encodeToByteArray()).toString()
            db.prepareStatement("""
                INSERT INTO legacy_markdown_note(
                    id, archive_sha256, principal_id, legacy_note_id, vault_path, content_sha256, content_markdown, status, created_at
                ) VALUES(?,?,?,?,?,?,?,?,?)
            """).use {
                it.setString(1, id)
                it.setString(2, approval.archiveSha256)
                it.setString(3, approval.reader)
                it.setString(4, note.legacyId)
                it.setString(5, note.path)
                it.setString(6, note.sha256)
                it.setString(7, note.content)
                it.setString(8, status)
                it.setLong(9, now)
                it.executeUpdate()
            }
        }

        for (board in boards) {
            val id = UUID.nameUUIDFromBytes("legacy-board:${approval.archiveSha256}/${board.id}".encodeToByteArray()).toString()
            val assetSha = boardDigests[board.id]
            db.prepareStatement("""
                INSERT OR IGNORE INTO legacy_board(
                    id, archive_sha256, principal_id, source_board_id, scene_json, media_type, asset_sha256, created_at
                ) VALUES(?,?,?,?,?,?,?,?)
            """).use {
                it.setString(1, id)
                it.setString(2, approval.archiveSha256)
                it.setString(3, approval.reader)
                it.setString(4, board.id)
                it.setString(5, board.scene)
                if (board.media == null) it.setNull(6, java.sql.Types.VARCHAR) else it.setString(6, board.media)
                if (assetSha == null) it.setNull(7, java.sql.Types.VARCHAR) else it.setString(7, assetSha)
                it.setLong(8, board.created)
                it.executeUpdate()
            }
        }

        for (rec in recordings) {
            val id = UUID.nameUUIDFromBytes("legacy-rec:${approval.archiveSha256}/${rec.id}".encodeToByteArray()).toString()
            val pcmSha = recordingDigests[rec.id]
            db.prepareStatement("""
                INSERT OR IGNORE INTO legacy_recording(
                    id, archive_sha256, principal_id, source_recording_id, meta_json, status, pcm_sha256, pcm_bytes, created_at
                ) VALUES(?,?,?,?,?,?,?,?,?)
            """).use {
                it.setString(1, id)
                it.setString(2, approval.archiveSha256)
                it.setString(3, approval.reader)
                it.setString(4, rec.id)
                it.setString(5, rec.meta)
                it.setString(6, rec.status)
                if (pcmSha == null) it.setNull(7, java.sql.Types.VARCHAR) else it.setString(7, pcmSha)
                it.setInt(8, rec.pcm?.size ?: 0)
                it.setLong(9, now)
                it.executeUpdate()
            }
        }

        AppliedLegacyAssets(
            archiveSha256 = approval.archiveSha256,
            reader = approval.reader,
            markdownImported = mdImported,
            markdownConflictQuarantined = mdQuarantined,
            boardsImported = boards.size,
            recordingsImported = recordings.size,
        )
    }
}

internal fun reconcileLegacySnapshot(store: Store, source: Path): LegacyReconciliationReport {
    val review = reviewLegacySnapshot(source)
    val archiveSha = review.inventory.archiveSha256
    val tableCounts = review.inventory.tables.associate { it.name to it.rows.toInt() }
    val totalBookmarks = review.bookmarks.size
    val coarseBookmarks = review.bookmarks.count { it.disposition == "coarse_position" }
    val totalStructuredNotes = tableCounts["structured_notes"] ?: 0
    val totalBoards = tableCounts["tv_boards"] ?: 0
    val totalRecordings = tableCounts["dictations"] ?: 0
    val totalLiveDrafts = tableCounts["tv_live"] ?: 0
    val totalMarkdown = review.inventory.files.count { it.category == "markdown_note" }

    // Count exact bookmark & structured note receipts for this archive.
    val expectedBookmarkOps = review.bookmarks
        .filter { it.disposition == "reanchor_review_required" }
        .map { UUID.nameUUIDFromBytes("legacy-bookmark:$archiveSha/${it.record}".encodeToByteArray()).toString() }
        .toSet()

    val structuredNoteIds = readLegacyVerifiedDatabase(source) { _, legacy ->
        if (!hasLegacyTable(legacy, "structured_notes")) emptyList()
        else legacy.createStatement().use { st ->
            st.executeQuery("SELECT id FROM structured_notes").use { rs ->
                buildList { while (rs.next()) add(rs.getString(1)) }
            }
        }
    }
    val expectedNoteOps = structuredNoteIds
        .map { UUID.nameUUIDFromBytes("legacy-note:$archiveSha/$it".encodeToByteArray()).toString() }
        .toSet()

    return store.dataSource.connection.use { db ->
        val importedBookmarks = expectedBookmarkOps.count { op ->
            db.prepareStatement("SELECT 1 FROM legacy_bookmark_receipt WHERE operation=?").use {
                it.setString(1, op); it.executeQuery().use { rs -> rs.next() }
            }
        }
        val importedNotes = expectedNoteOps.count { op ->
            db.prepareStatement("SELECT 1 FROM legacy_note_receipt WHERE operation=?").use {
                it.setString(1, op); it.executeQuery().use { rs -> rs.next() }
            }
        }
        val mdImported = countWhere(db, "SELECT count(*) FROM legacy_markdown_note WHERE archive_sha256=? AND status='imported'", archiveSha)
        val mdQuarantined = countWhere(db, "SELECT count(*) FROM legacy_markdown_note WHERE archive_sha256=? AND status='conflict_quarantined'", archiveSha)
        val boardsImported = countWhere(db, "SELECT count(*) FROM legacy_board WHERE archive_sha256=?", archiveSha)
        val recordingsImported = countWhere(db, "SELECT count(*) FROM legacy_recording WHERE archive_sha256=?", archiveSha)

        val categories = listOf(
            LegacyCategoryReconciliation(
                category = "bookmarks",
                total = totalBookmarks,
                imported = importedBookmarks,
                quarantined = coarseBookmarks,
                pendingReview = (totalBookmarks - coarseBookmarks - importedBookmarks).coerceAtLeast(0),
                expired = 0,
                unaccounted = 0,
            ),
            LegacyCategoryReconciliation(
                category = "structured_notes",
                total = totalStructuredNotes,
                imported = importedNotes,
                quarantined = 0,
                pendingReview = (totalStructuredNotes - importedNotes).coerceAtLeast(0),
                expired = 0,
                unaccounted = 0,
            ),
            LegacyCategoryReconciliation(
                category = "markdown_notes",
                total = totalMarkdown,
                imported = mdImported,
                quarantined = mdQuarantined,
                pendingReview = (totalMarkdown - mdImported - mdQuarantined).coerceAtLeast(0),
                expired = 0,
                unaccounted = 0,
            ),
            LegacyCategoryReconciliation(
                category = "boards",
                total = totalBoards,
                imported = boardsImported,
                quarantined = 0,
                pendingReview = (totalBoards - boardsImported).coerceAtLeast(0),
                expired = 0,
                unaccounted = 0,
            ),
            LegacyCategoryReconciliation(
                category = "recordings",
                total = totalRecordings,
                imported = recordingsImported,
                quarantined = 0,
                pendingReview = (totalRecordings - recordingsImported).coerceAtLeast(0),
                expired = 0,
                unaccounted = 0,
            ),
            LegacyCategoryReconciliation(
                category = "display_drafts",
                total = totalLiveDrafts,
                imported = 0,
                quarantined = 0,
                pendingReview = 0,
                expired = totalLiveDrafts,
                unaccounted = 0,
            ),
        ).map { cat ->
            val accounted = cat.imported + cat.quarantined + cat.pendingReview + cat.expired
            cat.copy(unaccounted = (cat.total - accounted).coerceAtLeast(0))
        }
        LegacyReconciliationReport(
            archiveSha256 = archiveSha,
            categories = categories,
            totalUnaccounted = categories.sumOf { it.unaccounted },
        )
    }
}

private fun countWhere(db: Connection, sql: String, param: String): Int =
    db.prepareStatement(sql).use {
        it.setString(1, param)
        it.executeQuery().use { rs -> check(rs.next()); rs.getInt(1) }
    }

private fun hasLegacyTable(db: Connection, table: String): Boolean =
    db.prepareStatement("SELECT 1 FROM sqlite_master WHERE type='table' AND name=?").use {
        it.setString(1, table)
        it.executeQuery().use { rs -> rs.next() }
    }

private fun extractBoards(db: Connection): List<ExtractedBoard> {
    if (!hasLegacyTable(db, "tv_boards")) return emptyList()
    return db.createStatement().use { st ->
        st.executeQuery("SELECT id, created, scene, media, asset FROM tv_boards ORDER BY id").use { rs ->
            buildList {
                while (rs.next()) {
                    add(ExtractedBoard(
                        id = rs.getString(1),
                        created = rs.getLong(2) / 1000,
                        scene = rs.getString(3),
                        media = rs.getString(4),
                        asset = rs.getBytes(5),
                    ))
                }
            }
        }
    }
}

private fun extractRecordings(db: Connection): List<ExtractedRecording> {
    if (!hasLegacyTable(db, "dictations")) return emptyList()
    return db.createStatement().use { st ->
        st.executeQuery("SELECT id, meta, status, pcm FROM dictations ORDER BY id").use { rs ->
            buildList {
                while (rs.next()) {
                    add(ExtractedRecording(
                        id = rs.getString(1),
                        meta = rs.getString(2),
                        status = rs.getString(3),
                        pcm = rs.getBytes(4),
                    ))
                }
            }
        }
    }
}

private fun extractVaultMarkdown(source: Path): List<ExtractedMarkdown> =
    ZipFile.builder().setPath(source).setMaxNumberOfDisks(1).get().use { zip ->
        zip.entries.asSequence()
            .filter { !it.isDirectory && it.name.startsWith("Vault/Wordperch Notes/") && it.name.endsWith(".md", true) }
            .sortedBy { it.name }
            .map { entry ->
                val bytes = zip.getInputStream(entry).use { it.readNBytes(256 * 1024 + 1) }
                require(bytes.size <= 256 * 1024) { "A legacy Markdown note exceeds the 256 KiB import limit." }
                val text = bytes.decodeToString(throwOnInvalidSequence = true)
                val legacyId = frontmatterIdRegex.find(text)?.groupValues?.get(1).orEmpty()
                ExtractedMarkdown(entry.name, legacyId, text, sha256(bytes))
            }
            .toList()
    }

private fun writeAssetAtomically(dir: Path, name: String, bytes: ByteArray) {
    val target = dir.resolve(name)
    if (Files.isRegularFile(target, NOFOLLOW_LINKS)) return
    val tmp = Files.createTempFile(dir, "legacy-", ".part")
    try {
        Files.write(tmp, bytes)
        Files.move(tmp, target, ATOMIC_MOVE, REPLACE_EXISTING)
    } finally {
        Files.deleteIfExists(tmp)
    }
}
