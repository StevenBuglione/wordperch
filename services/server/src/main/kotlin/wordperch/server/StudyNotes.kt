package wordperch.server

import java.sql.Connection
import java.util.UUID
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

@Serializable internal data class StudyNote(val id: String, val question: String, val quote: String, val href: String,
    val start: Int, val end: Int, val createdAt: Long)
@Serializable internal data class StudyNoteInput(val jobId: String)

internal fun saveStudyNote(db: Connection, reader: String, edition: String, jobId: String, now: Long): StudyNote {
    db.prepareStatement("""
        SELECT id,content,created_at FROM saved_study_note WHERE principal_id=? AND edition_id=? AND source_job=?
    """).use {
        it.setString(1, reader)
        it.setString(2, edition)
        it.setString(3, jobId)
        it.executeQuery().use { rows ->
            if (rows.next()) return studyNote(rows.getString(1), rows.getString(2), rows.getLong(3))
        }
    }
    val prompt = studyJob(db, reader, edition, jobId, now).result ?: throw ReaderFailure("study_note_needs_result")
    val id = UUID.randomUUID().toString()
    val content = Json.encodeToString(prompt)
    db.prepareStatement("INSERT INTO saved_study_note VALUES(?,?,?,?,?,?,?)").use {
        it.setString(1, id)
        it.setString(2, reader)
        it.setString(3, edition)
        it.setString(4, prompt.href)
        it.setString(5, jobId)
        it.setString(6, content)
        it.setLong(7, now)
        it.executeUpdate()
    }
    return studyNote(id, content, now)
}

internal fun listStudyNotes(db: Connection, reader: String, edition: String): List<StudyNote> =
    db.prepareStatement("""
        SELECT id,content,created_at FROM saved_study_note WHERE principal_id=? AND edition_id=?
        ORDER BY created_at DESC,id LIMIT 100
    """).use {
        it.setString(1, reader)
        it.setString(2, edition)
        it.executeQuery().use { rows ->
            buildList { while (rows.next()) add(studyNote(rows.getString(1), rows.getString(2), rows.getLong(3))) }
        }
    }

private fun studyNote(id: String, content: String, created: Long): StudyNote {
    val prompt = Json.decodeFromString<StudyPrompt>(content)
    return StudyNote(id, prompt.question, prompt.quote, prompt.href, prompt.start, prompt.end, created)
}
