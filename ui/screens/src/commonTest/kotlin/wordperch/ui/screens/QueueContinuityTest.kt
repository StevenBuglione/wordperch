package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.client.*
import wordperch.study.CardReview
import wordperch.ui.screens.notebook.NoteQueue
import wordperch.ui.screens.notebook.NoteSender
import wordperch.ui.screens.study.CardQueue
import kotlin.test.*

class QueueContinuityTest {
    private val store = MemoryStore()
    private val owner = "house.reader.alex"
    private val one = CardReview("1".repeat(32), 0, 0, 0, true)
    private val two = one.copy(id = "2".repeat(32))
    private val item = ReaderNoteInput("story", 0, 5, "River", "my first words", id = "abc")
    private val saved = ReaderNote("abc", "bk", "story", 0, 5, "River", "my first words", 1, 1, 1)
    private open class Sender : NoteSender {
        override suspend fun add(bookId: String, input: ReaderNoteInput): ReaderNote = error("unexpected addition")
        override suspend fun change(id: String, body: String, revision: Int?): ReaderNote = error("unexpected edit")
        override suspend fun delete(id: String): Unit = error("unexpected delete")
    }

    @Test fun staleTabCannotReplaceAQueuedGradeOrLoseAnotherDuringAcknowledgement() = runTest {
        val a = CardQueue(store, owner)
        val b = CardQueue(store, owner)
        assertTrue(a.record(one, true))
        assertFalse(b.record(one, false))
        var submitted = 0
        a.send({ true }) {
            if (++submitted == 2) return@send one
            assertTrue(b.record(two, false))
            one.after(true, 5)
        }
        // A mismatched second reply must leave the second grade queued.
        assertEquals(two.id, CardQueue(store, owner).waiting.single().reviewId)
        b.refresh()
        assertFalse(b.available(one))
        b.send({ true }) {
            assertFalse(it.recalled)
            two.after(false, 5)
        }
        a.refresh()
        assertFalse(a.available(two))
        assertTrue(a.waiting.isEmpty())
    }

    @Test fun twoOfflineWritersPreserveBothNotesAndTheExactRevisionOfAnEdit() = runTest {
        val a = NoteQueue(store, owner)
        val b = NoteQueue(store, owner)
        assertTrue(a.add("bk", item))
        assertTrue(b.add("bk", item.copy(id = "second")))
        assertTrue(a.change("bk", "abc", "new words", 1, "my first words"))
        assertTrue(b.delete("bk", "second"))
        assertEquals("new words", NoteQueue(store, owner).waiting.single().input?.body)
        assertFalse(b.delete("bk", "abc", "my first words"))
        assertEquals("new words", b.waiting.single().input?.body)
    }

    @Test fun editsFromSiblingDuringCreateSurviveLostResponseAndRetry() = runTest {
        val a = NoteQueue(store, owner)
        val b = NoteQueue(store, owner)
        a.add("bk", item)
        a.send(object : Sender() {
            override suspend fun add(bookId: String, input: ReaderNoteInput): ReaderNote {
                assertTrue(b.change("bk", "abc", "edited", 1, input.body))
                throw IllegalStateException("network timeout")
            }
        })
        val c = NoteQueue(store, owner)
        assertEquals(listOf("add", "change"), c.waiting.map { it.kind })
        val sent = mutableListOf<String>()
        c.send(object : Sender() {
            override suspend fun add(bookId: String, input: ReaderNoteInput): ReaderNote {
                sent += input.body
                return saved
            }
            override suspend fun change(id: String, body: String, revision: Int?): ReaderNote {
                assertEquals(1, revision)
                sent += body
                return saved.copy(body = body, revision = 2)
            }
        })
        assertEquals(listOf(item.body, "edited"), sent)
        assertTrue(c.waiting.isEmpty())
    }

    @Test fun concurrentOfflineWritingLeavesBothVersionsUntilTheReaderDecides() = runTest {
        val a = NoteQueue(store, owner)
        val b = NoteQueue(store, owner)
        a.change("bk", "abc", "first tab", 1, item.body)
        b.change("bk", "abc", "second tab", 1, item.body)
        var remote = saved
        val server = object : Sender() {
            override suspend fun change(id: String, body: String, revision: Int?): ReaderNote {
                if (revision != remote.revision) throw ApiException(409, "note_changed")
                remote = remote.copy(body = body, revision = remote.revision + 1)
                return remote
            }
        }
        a.send(server)
        assertEquals("first tab", remote.body)
        val conflict = a.waiting.single()
        assertTrue(conflict.conflict)
        assertEquals("second tab", conflict.body)
        assertTrue(b.resolve("abc", 2, conflict))
        assertFalse(a.resolve("abc", expected = conflict))
        b.send(server)
        assertEquals("second tab", remote.body)
        assertTrue(a.apply { refresh() }.waiting.isEmpty())
    }

    @Test fun refusedOrCorruptStorageNeverReportsSavedOrOverwritesAnything() = runTest {
        val blocked = object : KeyValueStore by store {
            override fun put(key: String, value: String) {}
        }
        assertFalse(NoteQueue(blocked, owner).add("bk", item))
        assertFalse(CardQueue(blocked, owner).record(one, false))
        store.put("notes.waiting.$owner", "[damaged]")
        store.put("cards.waiting.$owner", "[damaged]")
        assertFalse(NoteQueue(store, owner).add("bk", item))
        assertFalse(CardQueue(store, owner).record(one, false))
        assertEquals("[damaged]", store.get("notes.waiting.$owner"))
        assertEquals("[damaged]", store.get("cards.waiting.$owner"))
    }
}
