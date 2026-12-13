package wordperch.ui.screens

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.test.runTest
import wordperch.client.ApiException
import wordperch.client.DisplayNote
import wordperch.client.MemoryStore
import wordperch.study.CardReview
import wordperch.ui.screens.study.CardQueue
import wordperch.ui.screens.study.dueCards
import kotlin.test.*

class CardQueueTest {
    private val first = CardReview("a".repeat(32), 0, 0, 0, true)
    private val second = first.copy(id = "b".repeat(32), dueAt = 50, revision = 2)
    private fun note(state: CardReview) = DisplayNote("id", "title", "book", "chapter",
        "Who kept the key?\n\nJory\n\n#flashcard", 1, kind = "note", review = state)

    @Test fun offlineGradeSurvivesRestartWithoutBookTextAndOnlyReplaysForItsOwner() = runTest {
        val store = MemoryStore()
        val q = CardQueue(store, "server.reader.one")
        assertTrue(q.record(first, true))
        assertFalse(q.record(first, false))
        val id = q.waiting.single().operationId
        q.send({ true }) { throw IllegalStateException("lost response") }
        assertEquals(id, q.waiting.single().operationId)
        assertFalse(store.get("cards.waiting.server.reader.one")!!.contains("Jory"))
        for (owner in listOf("server.reader.two", "server.display.one", "other.reader.one"))
            assertTrue(CardQueue(store, owner).waiting.isEmpty())
        val resumed = CardQueue(store, q.owner)
        resumed.send({ false }) { fail("session lost") }
        assertFalse(resumed.available(first))
        resumed.send({ true }) {
            assertEquals(id, it.operationId)
            first.after(true, 10)
        }
        assertFalse(resumed.available(first))
        assertTrue(resumed.available(first.copy(revision = 1)))
        assertNull(store.get("cards.waiting.server.reader.one"))
    }

    @Test fun retiredCardDoesNotBlockFollowingGradesOrOverwriteNewerData() = runTest {
        val q = CardQueue(MemoryStore(), "one")
        assertTrue(q.record(first, false))
        q.send({ true }) {
            if (it.reviewId == first.id) {
                assertTrue(q.record(second, true))
                throw ApiException(409, "card_review_changed")
            }
            second.after(true, 10)
        }
        assertEquals(1, q.conflicts)
        assertTrue(q.waiting.isEmpty())
        assertFalse(q.available(first))
        assertFalse(q.available(second))
        assertTrue(q.available(second.copy(revision = 3)))
    }

    @Test fun interruptionsAndUnrelatedRepliesNeverAcknowledgeAnOperation() = runTest {
        val q = CardQueue(MemoryStore(), "one")
        q.record(first, true)
        val original = q.waiting.single()
        q.send({ true }) { second }
        q.send({ true }) { throw ApiException(401, "sign_in_required") }
        assertFailsWith<CancellationException> { q.send({ true }) { throw CancellationException() } }
        assertEquals(original, q.waiting.single())
        q.send({ true }) { throw ApiException(404, "note_not_found") }
        assertEquals(1, q.conflicts)
        assertTrue(q.waiting.isEmpty())
    }

    @Test fun oldDueCardsComeFirstAndMalformedOrFutureCardsDoNotEnterTheDeck() = runTest {
        val q = CardQueue(MemoryStore(), "one")
        val deck = listOf(note(first), note(second), note(first.copy(due = false)),
            note(first).copy(body = "No answer\n\n#flashcard"), note(first).copy(kind = "study"))
        assertEquals(listOf(note(second), note(first)), q.dueCards(deck))
        q.record(second, false)
        assertEquals(listOf(note(first)), q.dueCards(deck))
    }
}
