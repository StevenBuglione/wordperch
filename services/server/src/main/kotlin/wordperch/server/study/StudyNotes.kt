package wordperch.server.study

import wordperch.server.assistant.*
import wordperch.server.library.*
import wordperch.server.providers.*

import java.sql.Connection
import java.util.UUID
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

@Serializable internal data class StudyNote(val id: String, val question: String, val quote: String, val href: String,
    val start: Int, val end: Int, val createdAt: Long, val revision: Int = 1, val reflection: String = "")
@Serializable internal data class StudyNoteInput(val jobId: String)
@Serializable internal data class StudyNoteChange(val revision: Int, val operationId: String, val reflection: String? = null,
    val restoreRevision: Int? = null)
@Serializable internal data class StudyNoteRevision(val revision: Int, val reflection: String, val createdAt: Long,
    val restoredFrom: Int? = null)

internal fun saveStudyNote(db: Connection, reader: String, edition: String, jobId: String, now: Long): StudyNote {
    db.prepareStatement("""
        SELECT id FROM saved_study_note WHERE principal_id=? AND edition_id=? AND source_job=?
    """).use {
        it.setString(1, reader)
        it.setString(2, edition)
        it.setString(3, jobId)
        it.executeQuery().use { rows ->
            if (rows.next()) return readStudyNote(db, reader, edition, rows.getString(1))
        }
    }
    val prompt = studyJob(db, reader, edition, jobId, now).result ?: throw ReaderFailure("study_note_needs_result")
    val id = UUID.randomUUID().toString()
    val content = Json.encodeToString(prompt)
    db.prepareStatement("""
        INSERT INTO saved_study_note(id,principal_id,edition_id,href,source_job,content,created_at) VALUES(?,?,?,?,?,?,?)
    """).use {
        it.setString(1, id)
        it.setString(2, reader)
        it.setString(3, edition)
        it.setString(4, prompt.href)
        it.setString(5, jobId)
        it.setString(6, content)
        it.setLong(7, now)
        it.executeUpdate()
    }
    val created = studyNote(id, content, now)
    indexNoteInFts(db, reader, edition, created)
    return created
}

private val projection = """
    SELECT n.id,n.content,n.created_at,r.revision,coalesce(r.reflection,n.original_reflection)
    FROM saved_study_note n LEFT JOIN study_note_revision r ON r.note_id=n.id AND r.revision=(
        SELECT MAX(revision) FROM study_note_revision WHERE note_id=n.id
    ) WHERE n.principal_id=? AND n.edition_id=?
"""

internal fun listStudyNotes(db: Connection, reader: String, edition: String): List<StudyNote> =
    db.prepareStatement("$projection ORDER BY n.created_at DESC,n.id LIMIT 100").use {
        it.setString(1, reader)
        it.setString(2, edition)
        it.executeQuery().use { rows ->
            buildList { while (rows.next()) add(studyNote(rows.getString(1), rows.getString(2), rows.getLong(3),
                rows.getInt(4).coerceAtLeast(1), rows.getString(5).orEmpty())) }
        }
    }

internal fun readStudyNote(db: Connection, reader: String, edition: String, id: String): StudyNote =
    db.prepareStatement("$projection AND n.id=?").use {
        it.setString(1, reader)
        it.setString(2, edition)
        it.setString(3, id)
        it.executeQuery().use { rows ->
            if (!rows.next()) throw ReaderFailure("study_note_not_found")
            studyNote(id, rows.getString(2), rows.getLong(3), rows.getInt(4).coerceAtLeast(1), rows.getString(5).orEmpty())
        }
    }

internal fun studyNoteHistory(db: Connection, reader: String, edition: String, id: String): List<StudyNoteRevision> {
    val base = readStudyNote(db, reader, edition, id)
    val original = originalReflection(db, id)
    return db.prepareStatement("""
        SELECT revision,reflection,created_at,undone_from FROM study_note_revision
        WHERE note_id=? ORDER BY revision DESC LIMIT 100
    """).use {
        it.setString(1, id)
        it.executeQuery().use { rows ->
            buildList {
                while (rows.next()) {
                    val from = rows.getInt(4).takeIf { !rows.wasNull() }
                    add(StudyNoteRevision(rows.getInt(1), rows.getString(2), rows.getLong(3), from))
                }
                add(StudyNoteRevision(1, original, base.createdAt))
            }
        }
    }
}

private fun originalReflection(db: Connection, id: String): String =
    db.prepareStatement("SELECT original_reflection FROM saved_study_note WHERE id=?").use {
        it.setString(1, id)
        it.executeQuery().use { row -> check(row.next()); row.getString(1) }
    }

internal fun changeStudyNote(db: Connection, reader: String, edition: String, id: String, change: StudyNoteChange,
                             now: Long): StudyNote {
    val current = readStudyNote(db, reader, edition, id)
    val input = Json.encodeToString(change)
    db.prepareStatement("SELECT revision,reflection,request FROM study_note_revision WHERE note_id=? AND operation=?").use {
        it.setString(1, id)
        it.setString(2, change.operationId)
        it.executeQuery().use { rows ->
            if (rows.next()) {
                if (rows.getString(3) != input) throw ReaderFailure("operation_reused")
                return current.copy(revision = rows.getInt(1), reflection = rows.getString(2))
            }
        }
    }
    if (change.revision != current.revision || change.revision == Int.MAX_VALUE) throw ReaderFailure("study_note_changed")
    val value = if (change.restoreRevision == null) requireNotNull(change.reflection).trim() else when (change.restoreRevision) {
        1 -> originalReflection(db, id)
        in 2 until current.revision -> db.prepareStatement("SELECT reflection FROM study_note_revision WHERE note_id=? AND revision=?").use {
            it.setString(1, id)
            it.setInt(2, change.restoreRevision)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else throw ReaderFailure("study_note_revision_not_found") }
        }
        else -> throw ReaderFailure("study_note_revision_not_found")
    }
    if (change.restoreRevision != null && change.restoreRevision >= current.revision) throw ReaderFailure("study_note_revision_not_found")
    val next = current.revision + 1
    db.prepareStatement("INSERT INTO study_note_revision VALUES(?,?,?,?,?,?,?)").use {
        it.setString(1, id)
        it.setInt(2, next)
        it.setString(3, value)
        it.setString(4, change.operationId)
        it.setString(5, input)
        it.setLong(6, now)
        if (change.restoreRevision == null) it.setNull(7, java.sql.Types.INTEGER) else it.setInt(7, change.restoreRevision)
        it.executeUpdate()
    }
    val updated = current.copy(revision = next, reflection = value)
    indexNoteInFts(db, reader, edition, updated)
    return updated
}

internal fun studyNoteMarkdown(note: StudyNote): String = buildString {
    appendLine("---")
    appendLine("wordperch_id: ${note.id}")
    appendLine("wordperch_revision: ${note.revision}")
    appendLine("---")
    appendLine()
    appendLine("# Study note")
    appendLine()
    appendLine(note.question)
    appendLine()
    note.quote.lineSequence().forEach { appendLine("> $it") }
    if (note.reflection.isNotEmpty()) {
        appendLine()
        appendLine("## Reflection")
        appendLine()
        appendLine(note.reflection)
    }
}

private fun studyNote(id: String, content: String, created: Long, revision: Int = 1, reflection: String = ""): StudyNote {
    val prompt = Json.decodeFromString<StudyPrompt>(content)
    return StudyNote(id, prompt.question, prompt.quote, prompt.href, prompt.start, prompt.end, created, revision, reflection)
}
