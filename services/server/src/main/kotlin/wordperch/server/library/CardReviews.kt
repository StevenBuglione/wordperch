package wordperch.server.library

import java.sql.Connection
import java.sql.ResultSet
import wordperch.study.CardGrade
import wordperch.study.CardReview

internal object CardReviews {
    private val id = Regex("[a-f0-9]{32}")
    private val operation = Regex("[a-f0-9]{8}(-[a-f0-9]{4}){3}-[a-f0-9]{12}")

    private fun ResultSet.state(now: Long) = CardReview(getString("id"), getInt("revision"), getInt("streak"),
        getLong("due_at"), getLong("due_at") <= now)

    fun dueCount(db: Connection, principal: String, now: Long): Int =
        db.prepareStatement("SELECT count(*) FROM ai_card_review WHERE principal_id=? AND due_at<=?").use {
            it.setString(1, principal)
            it.setLong(2, now)
            it.executeQuery().use { r -> r.next(); r.getInt(1) }
        }

    fun page(db: Connection, principal: String, notes: List<ReaderNote>, now: Long): Map<Pair<String, Int>, CardReview> {
        if (notes.isEmpty()) return emptyMap()
        val slots = notes.joinToString(",") { "?" }
        return db.prepareStatement("SELECT * FROM ai_card_review WHERE principal_id=? AND note_id IN ($slots)").use {
            it.setString(1, principal)
            notes.forEachIndexed { i, note -> it.setString(i + 2, note.id) }
            it.executeQuery().use { r ->
                buildMap { while (r.next()) put(r.getString("note_id") to r.getInt("note_revision"), r.state(now)) }
            }
        }
    }

    /** Always inside the authenticated write transaction. A lost response can be retried across devices. */
    fun apply(db: Connection, principal: String, input: CardGrade, now: Long): CardReview {
        if (!operation.matches(input.operationId) || !id.matches(input.reviewId) || input.revision !in 0 until Int.MAX_VALUE)
            throw ReaderFailure("invalid_card_grade")
        val current = db.prepareStatement("SELECT * FROM ai_card_review WHERE principal_id=? AND id=?").use {
            it.setString(1, principal)
            it.setString(2, input.reviewId)
            it.executeQuery().use { r -> if (r.next()) r.state(now) else throw ReaderFailure("note_not_found") }
        }
        db.prepareStatement("SELECT review_id, base_revision, recalled FROM ai_card_action WHERE principal_id=? AND operation_id=?").use {
            it.setString(1, principal)
            it.setString(2, input.operationId)
            it.executeQuery().use { r ->
                if (r.next()) {
                    if (r.getString(1) != input.reviewId || r.getInt(2) != input.revision || r.getBoolean(3) != input.recalled)
                        throw ReaderFailure("operation_reused")
                    return current
                }
            }
        }
        if (input.revision != current.revision || !current.due) throw ReaderFailure("card_review_changed")
        val next = current.after(input.recalled, now)
        db.prepareStatement("""UPDATE ai_card_review SET revision=?, streak=?, due_at=?
            WHERE principal_id=? AND id=? AND revision=?""").use {
            it.setInt(1, next.revision)
            it.setInt(2, next.streak)
            it.setLong(3, next.dueAt)
            it.setString(4, principal)
            it.setString(5, current.id)
            it.setInt(6, current.revision)
            if (it.executeUpdate() != 1) throw ReaderFailure("card_review_changed")
        }
        db.prepareStatement("DELETE FROM ai_card_action WHERE principal_id=? AND received_at<?").use {
            it.setString(1, principal)
            it.setLong(2, now - 90 * 86_400L)
            it.executeUpdate()
        }
        db.prepareStatement("""INSERT INTO ai_card_action
            (principal_id,operation_id,review_id,base_revision,recalled,received_at) VALUES(?,?,?,?,?,?)""").use {
            it.setString(1, principal)
            it.setString(2, input.operationId)
            it.setString(3, current.id)
            it.setInt(4, current.revision)
            it.setBoolean(5, input.recalled)
            it.setLong(6, now)
            it.executeUpdate()
        }
        return next
    }
}
