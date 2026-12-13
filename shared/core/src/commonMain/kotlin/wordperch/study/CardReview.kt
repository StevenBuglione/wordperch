package wordperch.study

import kotlinx.serialization.Serializable

/** The server owns both the schedule and the clock. A fresh id invalidates offline grades after an edit. */
@Serializable
data class CardReview(val id: String, val revision: Int, val streak: Int, val dueAt: Long, val due: Boolean) {
    fun daysIfRecalled(): Int = when (streak) {
        0 -> 1
        1 -> 3
        2 -> 7
        3 -> 14
        else -> 30
    }

    fun after(recalled: Boolean, now: Long) = copy(
        revision = revision + 1,
        streak = if (recalled) (streak + 1).coerceAtMost(5) else 0,
        dueAt = now + if (recalled) daysIfRecalled() * 86_400L else 600L,
        due = false,
    )
}

/** Only this content-free operation is stored locally when connectivity drops. */
@Serializable
data class CardGrade(val reviewId: String, val revision: Int, val recalled: Boolean, val operationId: String)
