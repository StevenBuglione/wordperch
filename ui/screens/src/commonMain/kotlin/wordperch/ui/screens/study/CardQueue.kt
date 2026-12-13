package wordperch.ui.screens.study

import androidx.compose.runtime.*
import kotlinx.coroutines.CancellationException
import wordperch.client.ApiException
import wordperch.client.DisplayNote
import wordperch.client.KeyValueStore
import wordperch.study.CardGrade
import wordperch.study.CardReview
import wordperch.ui.screens.QueueStorage
import wordperch.ui.screens.reader.operationUuid

/** Only opaque ids, revisions and self-grades survive an interruption. Never cache the card or book. */
internal class CardQueue(private val store: KeyValueStore, val owner: String) {
    private val handled = mutableStateMapOf<String, Int>()
    private fun handled(grade: CardGrade) {
        handled[grade.reviewId] = maxOf(handled[grade.reviewId] ?: -1, grade.revision)
    }
    private val storage = QueueStorage(store, "cards.waiting.$owner", CardGrade.serializer(), ::handled)
    val waiting get() = storage.items
    fun refresh() { runCatching { storage.refresh() } }
    var conflicts by mutableIntStateOf(0)
        private set

    fun available(state: CardReview) = state.due && (handled[state.id] ?: -1) < state.revision &&
        waiting.none { it.reviewId == state.id && it.revision == state.revision }

    suspend fun record(state: CardReview, recalled: Boolean): Boolean = storage.access {
        if (!available(state) || waiting.size >= 500) return@access false
        storage.save(waiting + CardGrade(state.id, state.revision, recalled, operationUuid()))
        true
    } ?: false

    suspend fun send(active: () -> Boolean, submit: suspend (CardGrade) -> CardReview) = storage.drain {
        while (active()) {
            val next = storage.access { waiting.firstOrNull() } ?: break
            if (!active()) break
            var rejected = false
            try {
                val result = submit(next)
                if (result.id != next.reviewId || result.revision <= next.revision) break
            } catch (e: CancellationException) {
                throw e
            } catch (e: ApiException) {
                if (e.code !in setOf("note_not_found", "card_review_changed", "operation_reused", "invalid_card_grade")) break
                rejected = true
            } catch (_: Throwable) {
                // A rejected browser fetch can arrive as a JS Throwable on Wasm.
                break
            }
            // A second tab may have acknowledged this operation or appended a different card.
            if (!active() || storage.access {
                    if (!active()) return@access false
                    if (next in waiting) {
                        storage.save(waiting - next)
                        if (rejected) conflicts++
                    }
                    handled(next)
                    true
                } != true) break
        }
    }
}

internal fun CardQueue.dueCards(notes: List<DisplayNote>) = notes.filter { note ->
    note.review?.let { available(it) } == true && note.kind == "note" && studyDraft(note.body).mode == StudyForm.Card
}.sortedBy { it.review?.dueAt?.takeIf { at -> at > 0 } ?: Long.MAX_VALUE }
