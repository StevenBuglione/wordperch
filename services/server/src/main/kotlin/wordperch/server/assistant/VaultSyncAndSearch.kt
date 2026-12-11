package wordperch.server.assistant

import wordperch.server.content.*
import wordperch.server.http.*
import wordperch.server.library.*
import wordperch.server.metadata.*
import wordperch.server.study.*

import kotlinx.serialization.Serializable
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import java.sql.Connection
import java.util.UUID

@Serializable internal data class VaultSyncResult(
    val exported: Int,
    val imported: Int,
    val renamed: Int,
    val conflicts: Int,
    val skippedUnmounted: Boolean = false,
)

@Serializable internal data class VaultConflictView(
    val id: String,
    val noteId: String,
    val conflictPath: String,
    val reason: String,
    val baseRevision: Int,
    val serverRevision: Int,
    val localContent: String,
    val resolved: Boolean,
)

@Serializable internal data class NoteSearchHit(
    val noteId: String,
    val editionId: String,
    val href: String,
    val question: String,
    val quote: String,
    val reflection: String,
    val revision: Int,
)

private val vaultIdRegex = Regex("""(?m)^wordperch_id:\s*([A-Za-z0-9_-]{1,96})\s*$""")
private val vaultRevRegex = Regex("""(?m)^wordperch_revision:\s*(\d{1,9})\s*$""")

internal fun indexNoteInFts(db: Connection, principal: String, editionId: String, note: StudyNote) {
    db.prepareStatement("DELETE FROM note_search_fts WHERE note_id=?").use {
        it.setString(1, note.id)
        it.executeUpdate()
    }
    db.prepareStatement("""
        INSERT INTO note_search_fts(note_id, principal_id, edition_id, href, question, quote, reflection)
        VALUES(?,?,?,?,?,?,?)
    """).use {
        it.setString(1, note.id)
        it.setString(2, principal)
        it.setString(3, editionId)
        it.setString(4, note.href)
        it.setString(5, note.question)
        it.setString(6, note.quote)
        it.setString(7, note.reflection)
        it.executeUpdate()
    }
}

internal fun rebuildNoteFtsIndex(db: Connection, principal: String) {
    db.prepareStatement("DELETE FROM note_search_fts WHERE principal_id=?").use {
        it.setString(1, principal)
        it.executeUpdate()
    }
    val editions = db.prepareStatement("SELECT DISTINCT edition_id FROM saved_study_note WHERE principal_id=?").use {
        it.setString(1, principal)
        it.executeQuery().use { rs -> buildList { while (rs.next()) add(rs.getString(1)) } }
    }
    for (ed in editions) {
        for (note in listStudyNotes(db, principal, ed)) {
            indexNoteInFts(db, principal, ed, note)
        }
    }
}

/**
 * Owner-scoped and spoiler-filtered FTS5 search over saved study notes.
 * Applies principal + edition ACL + confirmed coverage BEFORE ranking and returning hits.
 */
internal fun searchNotesFts(
    db: Connection,
    principal: String,
    query: String,
    allowedEditions: Set<String>? = null,
    limit: Int = 25,
): List<NoteSearchHit> {
    val tokens = Regex("[A-Za-z0-9]{2,}").findAll(query.trim()).map { "${it.value}*" }.distinct().toList()
    if (tokens.isEmpty()) return emptyList()
    val ftsQuery = tokens.joinToString(" AND ")
    val rawHits = db.prepareStatement("""
        SELECT f.note_id, f.edition_id
        FROM note_search_fts f
        WHERE f.principal_id=? AND note_search_fts MATCH ?
        ORDER BY bm25(note_search_fts)
        LIMIT ?
    """).use {
        it.setString(1, principal)
        it.setString(2, ftsQuery)
        it.setInt(3, (limit * 4).coerceAtMost(200))
        it.executeQuery().use { rs ->
            buildList { while (rs.next()) add(rs.getString(1) to rs.getString(2)) }
        }
    }
    val results = mutableListOf<NoteSearchHit>()
    for ((noteId, editionId) in rawHits) {
        if (allowedEditions != null && editionId !in allowedEditions) continue
        val note = try {
            readStudyNote(db, principal, editionId, noteId)
        } catch (_: ReaderFailure) {
            continue
        }
        // Apply spoiler scope before returning snippets.
        if (!coversInputScope(db, principal, editionId, note.href, note.end)) continue
        results.add(NoteSearchHit(note.id, editionId, note.href, note.question, note.quote, note.reflection, note.revision))
        if (results.size >= limit) break
    }
    return results
}

/**
 * Exports all notes owned by [principal] into the owner's dedicated [vaultRoot] directory using
 * atomic temp-file writes and frontmatter checksum tracking. Never overwrites a locally modified file;
 * instead writes a versioned sibling file and records a conflict for review.
 */
internal fun exportNotesToVault(db: Connection, principal: String, vaultRoot: Path, now: Long): VaultSyncResult {
    if (!Files.isDirectory(vaultRoot, NOFOLLOW_LINKS)) {
        return VaultSyncResult(exported = 0, imported = 0, renamed = 0, conflicts = 0, skippedUnmounted = true)
    }
    val canonicalRoot = vaultRoot.toRealPath()
    val editions = db.prepareStatement("SELECT DISTINCT edition_id FROM saved_study_note WHERE principal_id=?").use {
        it.setString(1, principal)
        it.executeQuery().use { rs -> buildList { while (rs.next()) add(rs.getString(1)) } }
    }
    var exported = 0
    var conflicts = 0

    for (editionId in editions) {
        for (note in listStudyNotes(db, principal, editionId)) {
            val tracked = db.prepareStatement(
                "SELECT relative_path, base_revision, last_sha256 FROM vault_sync_file WHERE principal_id=? AND note_id=?"
            ).use {
                it.setString(1, principal)
                it.setString(2, note.id)
                it.executeQuery().use { rs ->
                    if (rs.next()) Triple(rs.getString(1), rs.getInt(2), rs.getString(3)) else null
                }
            }
            val relPath = tracked?.first ?: "note-${note.id}.md"
            val target = canonicalRoot.resolve(relPath).normalize()
            if (!target.startsWith(canonicalRoot)) continue

            val markdown = studyNoteMarkdown(note)
            val newSha = sha256(markdown.encodeToByteArray())
            if (tracked != null && tracked.second == note.revision && tracked.third == newSha && Files.isRegularFile(target, NOFOLLOW_LINKS)) {
                continue
            }

            // Recheck disk hash before replacing: if modified independently on disk, isolate sibling instead of clobbering.
            if (tracked != null && Files.isRegularFile(target, NOFOLLOW_LINKS)) {
                val diskBytes = Files.readAllBytes(target)
                val diskSha = sha256(diskBytes)
                if (diskSha != tracked.third) {
                    val siblingName = "${relPath.removeSuffix(".md")}.rev-${note.revision}.md"
                    val sibling = canonicalRoot.resolve(siblingName).normalize()
                    writeAtomically(sibling, markdown.encodeToByteArray())
                    recordVaultConflict(
                        db, principal, note.id, relPath, "concurrent_edit",
                        tracked.second, note.revision, diskBytes.decodeToString(), diskSha, now,
                    )
                    conflicts++
                    continue
                }
            }

            writeAtomically(target, markdown.encodeToByteArray())
            db.prepareStatement("""
                INSERT INTO vault_sync_file(principal_id, note_id, relative_path, base_revision, last_sha256, updated_at)
                VALUES(?,?,?,?,?,?)
                ON CONFLICT(principal_id, note_id) DO UPDATE SET
                    relative_path=excluded.relative_path, base_revision=excluded.base_revision,
                    last_sha256=excluded.last_sha256, updated_at=excluded.updated_at
            """).use {
                it.setString(1, principal)
                it.setString(2, note.id)
                it.setString(3, relPath)
                it.setInt(4, note.revision)
                it.setString(5, newSha)
                it.setLong(6, now)
                it.executeUpdate()
            }
            exported++
        }
    }
    return VaultSyncResult(exported = exported, imported = 0, renamed = 0, conflicts = conflicts)
}

/**
 * Rescans [vaultRoot] for local edits, renames, and duplicate IDs.
 * An unmounted or missing vault root is treated as a safe no-op with zero deletion semantics.
 * Symlinks resolving outside [vaultRoot] are skipped.
 */
internal fun rescanVaultDirectory(db: Connection, principal: String, vaultRoot: Path, now: Long): VaultSyncResult {
    if (!Files.isDirectory(vaultRoot, NOFOLLOW_LINKS)) {
        return VaultSyncResult(exported = 0, imported = 0, renamed = 0, conflicts = 0, skippedUnmounted = true)
    }
    val canonicalRoot = vaultRoot.toRealPath()
    val files = Files.walk(canonicalRoot, 4).use { stream ->
        stream.filter { p ->
            Files.isRegularFile(p, NOFOLLOW_LINKS) &&
                !Files.isSymbolicLink(p) &&
                p.toRealPath().startsWith(canonicalRoot) &&
                p.fileName.toString().endsWith(".md", ignoreCase = true) &&
                !p.fileName.toString().contains(".rev-")
        }.sorted().toList()
    }

    val byNoteId = mutableMapOf<String, MutableList<Pair<String, String>>>()
    for (file in files) {
        val size = Files.size(file)
        if (size !in 1..(256 * 1024)) continue
        val text = Files.readAllBytes(file).decodeToString(throwOnInvalidSequence = true)
        val id = vaultIdRegex.find(text)?.groupValues?.get(1) ?: continue
        val rel = canonicalRoot.relativize(file).toString().replace('\\', '/')
        byNoteId.getOrPut(id) { mutableListOf() }.add(rel to text)
    }

    var imported = 0
    var renamed = 0
    var conflicts = 0

    for ((noteId, entries) in byNoteId) {
        val tracked = db.prepareStatement("""
            SELECT v.relative_path, v.base_revision, v.last_sha256, n.edition_id
            FROM vault_sync_file v JOIN saved_study_note n ON n.id=v.note_id
            WHERE v.principal_id=? AND v.note_id=?
        """).use {
            it.setString(1, principal)
            it.setString(2, noteId)
            it.executeQuery().use { rs ->
                if (rs.next()) listOf(rs.getString(1), rs.getInt(2), rs.getString(3), rs.getString(4)) else null
            }
        } ?: continue

        val trackedPath = tracked[0] as String
        val baseRev = tracked[1] as Int
        val lastSha = tracked[2] as String
        val editionId = tracked[3] as String
        val currentNote = readStudyNote(db, principal, editionId, noteId)

        // Duplicate wordperch_id in multiple vault files -> isolate conflict without deleting or clobbering.
        if (entries.size > 1) {
            for ((rel, text) in entries) {
                val diskSha = sha256(text.encodeToByteArray())
                if (diskSha != lastSha || rel != trackedPath) {
                    recordVaultConflict(
                        db, principal, noteId, rel, "duplicate_note_id",
                        baseRev, currentNote.revision, text, diskSha, now,
                    )
                    conflicts++
                }
            }
            continue
        }

        val (rel, text) = entries.single()
        val diskSha = sha256(text.encodeToByteArray())
        if (rel != trackedPath) {
            db.prepareStatement("UPDATE vault_sync_file SET relative_path=?, updated_at=? WHERE principal_id=? AND note_id=?").use {
                it.setString(1, rel)
                it.setLong(2, now)
                it.setString(3, principal)
                it.setString(4, noteId)
                it.executeUpdate()
            }
            renamed++
        }
        if (diskSha == lastSha) continue

        val fileBaseRev = vaultRevRegex.find(text)?.groupValues?.get(1)?.toIntOrNull() ?: baseRev
        if (fileBaseRev != currentNote.revision) {
            recordVaultConflict(
                db, principal, noteId, rel, "stale_base_revision",
                fileBaseRev, currentNote.revision, text, diskSha, now,
            )
            conflicts++
            continue
        }

        val reflection = extractReflectionSection(text)
        val opId = UUID.nameUUIDFromBytes("vault:$principal:$noteId:$diskSha".encodeToByteArray()).toString()
        val updated = changeStudyNote(
            db, principal, editionId, noteId,
            StudyNoteChange(revision = currentNote.revision, operationId = opId, reflection = reflection),
            now,
        )
        indexNoteInFts(db, principal, editionId, updated)
        val rewritten = studyNoteMarkdown(updated)
        val rewrittenSha = sha256(rewritten.encodeToByteArray())
        writeAtomically(canonicalRoot.resolve(rel).normalize(), rewritten.encodeToByteArray())
        db.prepareStatement("""
            UPDATE vault_sync_file SET base_revision=?, last_sha256=?, updated_at=?
            WHERE principal_id=? AND note_id=?
        """).use {
            it.setInt(1, updated.revision)
            it.setString(2, rewrittenSha)
            it.setLong(3, now)
            it.setString(4, principal)
            it.setString(5, noteId)
            it.executeUpdate()
        }
        imported++
    }
    return VaultSyncResult(exported = 0, imported = imported, renamed = renamed, conflicts = conflicts)
}

internal fun listVaultConflicts(db: Connection, principal: String): List<VaultConflictView> =
    db.prepareStatement("""
        SELECT id, note_id, conflict_path, reason, base_revision, server_revision, local_content, resolved
        FROM vault_sync_conflict WHERE principal_id=? AND resolved=0 ORDER BY created_at DESC, id
    """).use {
        it.setString(1, principal)
        it.executeQuery().use { rs ->
            buildList {
                while (rs.next()) add(VaultConflictView(
                    rs.getString(1), rs.getString(2), rs.getString(3), rs.getString(4),
                    rs.getInt(5), rs.getInt(6), rs.getString(7), rs.getInt(8) == 1,
                ))
            }
        }
    }

private fun recordVaultConflict(
    db: Connection, principal: String, noteId: String, path: String, reason: String,
    baseRev: Int, serverRev: Int, content: String, sha: String, now: Long,
) {
    val existing = db.prepareStatement(
        "SELECT 1 FROM vault_sync_conflict WHERE principal_id=? AND note_id=? AND conflict_path=? AND local_sha256=? AND resolved=0"
    ).use {
        it.setString(1, principal)
        it.setString(2, noteId)
        it.setString(3, path)
        it.setString(4, sha)
        it.executeQuery().use { rs -> rs.next() }
    }
    if (existing) return
    db.prepareStatement("""
        INSERT INTO vault_sync_conflict(id, principal_id, note_id, conflict_path, reason, base_revision, server_revision, local_content, local_sha256, resolved, created_at)
        VALUES(?,?,?,?,?,?,?,?,?,0,?)
    """).use {
        it.setString(1, UUID.randomUUID().toString())
        it.setString(2, principal)
        it.setString(3, noteId)
        it.setString(4, path)
        it.setString(5, reason)
        it.setInt(6, baseRev)
        it.setInt(7, serverRev)
        it.setString(8, content)
        it.setString(9, sha)
        it.setLong(10, now)
        it.executeUpdate()
    }
}

private fun extractReflectionSection(markdown: String): String {
    val marker = "\n## Reflection\n"
    val idx = markdown.indexOf(marker)
    return if (idx < 0) "" else markdown.substring(idx + marker.length).trim().take(1800)
}

private fun writeAtomically(target: Path, bytes: ByteArray) {
    Files.createDirectories(target.parent)
    val tmp = Files.createTempFile(target.parent, ".wordperch-", ".tmp")
    try {
        Files.write(tmp, bytes)
        Files.move(tmp, target, ATOMIC_MOVE, REPLACE_EXISTING)
    } finally {
        Files.deleteIfExists(tmp)
    }
}
