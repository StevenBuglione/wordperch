package wordperch.server.assistant

import java.sql.Connection
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.server.library.ReaderFailure
import wordperch.study.*

/** Only the active session retains passages. Completed sessions retain counts and skill names. */
@Serializable
internal data class StudyHistory(
    val record: StudyRecord = StudyRecord(),
    val active: StudyPage? = null,
    val revision: Int = 0,
    val lastSession: String? = null,
) {
    fun summary() = record.copy(pending = active?.results?.size ?: 0, total = active?.questions?.size ?: 0)

    fun answer(input: StudyRequest): Pair<StudyHistory, StudyPage> {
        val page = active ?: throw ReaderFailure("invalid_question")
        if (input.session != page.session || input.index !in page.questions.indices || input.index > page.results.size)
            throw ReaderFailure("invalid_question")
        if (input.index < page.results.size) return this to page // a reply raced a retry on a second device
        val q = page.questions[input.index]
        val recall = q.options.size == 1
        if (input.picks.size != q.correct.size || input.picks.distinct() != input.picks ||
            input.picks.any { it !in (if (recall) 0..1 else q.options.indices) }) throw ReaderFailure("invalid_question")
        val correct = q.correct == input.picks
        val results = page.results + correct
        val done = results.size == page.questions.size
        val weak = if (correct) record.weak - q.kind else (listOf(q.kind) + record.weak).distinct().take(6)
        val next = record.copy(
            correct = record.correct + if (correct) 1 else 0, attempts = record.attempts + 1,
            complete = record.complete + if (done) 1 else 0, weak = weak,
            recent = if (done) (listOf("${results.count { it }}/${results.size}") + record.recent).take(8) else record.recent,
        )
        val updated = page.copy(results = results, record = next)
        return copy(record = next, active = updated.takeUnless { done }, revision = revision + 1,
            lastSession = if (done) page.session else lastSession) to updated
    }
}

internal fun loadStudy(db: Connection, principal: String, book: String, edition: String): StudyHistory =
    db.prepareStatement("SELECT state FROM reader_study WHERE principal_id=? AND book_id=? AND edition_id=?").use {
        it.setString(1, principal); it.setString(2, book); it.setString(3, edition)
        it.executeQuery().use { rs -> if (rs.next()) Json.decodeFromString<StudyHistory>(rs.getString(1)) else StudyHistory() }
    }

internal fun saveStudy(db: Connection, principal: String, book: String, edition: String, history: StudyHistory) {
    db.prepareStatement("INSERT OR REPLACE INTO reader_study(principal_id,book_id,edition_id,revision,state) VALUES(?,?,?,?,?)").use {
        it.setString(1, principal); it.setString(2, book); it.setString(3, edition)
        it.setInt(4, history.revision); it.setString(5, Json.encodeToString(history)); it.executeUpdate()
    }
}

internal class StudyStream(val first: StudyPage, val finish: (suspend (suspend (StudyPage) -> Unit) -> StudyPage)? = null)

internal fun StudyPage.authorized(scope: AskScope): Boolean {
    if (!valid() || (scope.upTo ?: 0) < (upTo ?: 0)) return false
    return sources.all { s -> scope.passages.any { p ->
        p.chapter == s.chapter && p.cites(s.href, s.start, s.end, s.quote)
    } }
}
