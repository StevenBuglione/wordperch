package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.client.ApiException
import wordperch.client.KeyValueStore
import wordperch.client.ReaderNote
import wordperch.client.ReaderNoteInput
import wordperch.client.noteTags
import wordperch.ui.screens.notebook.NoteQueue
import wordperch.ui.screens.notebook.NoteSender
import wordperch.ui.screens.notebook.noteSuggestion
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class NoteQueueTest {
    private class Memory : KeyValueStore {
        val map = mutableMapOf<String, String>()
        override fun get(key: String) = map[key]
        override fun put(key: String, value: String) { map[key] = value }
        override fun remove(key: String) { map.remove(key) }
    }

    private class Server(var down: Boolean = true) : NoteSender {
        val calls = mutableListOf<String>()
        override suspend fun add(bookId: String, input: ReaderNoteInput): ReaderNote {
            if (down) throw IllegalStateException("offline")
            calls += "add ${input.id} ${input.body}"
            return ReaderNote(input.id!!, bookId, input.href, input.start, input.end, input.quote, input.body, input.chapter, 1, 1)
        }
        override suspend fun change(id: String, body: String, revision: Int?): ReaderNote {
            if (id == "conflict" && revision != 4) throw ApiException(409, "note_changed")
            if (down) throw IllegalStateException("offline")
            if (id == "refused") throw ApiException(400, "invalid_note")
            calls += "change $id $body"
            return ReaderNote(id, "b", "c1", 0, 1, "q", body, null, 1, 1)
        }
        override suspend fun delete(id: String) {
            if (down) throw IllegalStateException("offline")
            calls += "delete $id"
        }
    }

    private fun input(id: String, body: String = "") = ReaderNoteInput("c1", 0, 10, "The quay", body, 1, id)

    @Test
    fun notesWaitInOrderSurviveARestartAndGoOnceTheServerIsBack() = runTest {
        val store = Memory()
        val queue = NoteQueue(store)
        queue.add("b", input("n1", "first"))
        queue.change("b", "n1", "first, changed")
        queue.add("b", input("n2"))
        queue.delete("b", "n2")
        queue.change("b", "old", "words")
        queue.delete("b", "gone")
        val server = Server()
        assertEquals(0, queue.send(server))
        assertEquals(3, NoteQueue(store).waiting.size, "kept across a restart, a note made and removed offline is never sent")
        assertEquals(listOf("first, changed"), NoteQueue(store).over("b", emptyList()).map { it.body })
        server.down = false
        val again = NoteQueue(store)
        assertEquals(0, again.send(server))
        assertEquals(listOf("add n1 first, changed", "change old words", "delete gone"), server.calls)
        assertEquals(0, again.waiting.size)
    }

    @Test
    fun aRefusedNoteIsDroppedAndCounted() = runTest {
        val queue = NoteQueue(Memory())
        queue.change("b", "refused", "x")
        queue.add("b", input("n3"))
        assertEquals(1, queue.send(Server(down = false)))
        assertEquals(0, queue.waiting.size)
    }

    @Test fun offlineChangesAreIsolatedAndConflictsKeepBothVersionsUntilChosen() = runTest {
        val store = Memory()
        val legacy = NoteQueue(store)
        legacy.add("b", input("unassigned"))
        val reader = NoteQueue(store, "one.reader.a")
        reader.change("b", "conflict", "my draft", 3)
        reader.add("b", input("other"))
        assertTrue(NoteQueue(store, "two.reader.a").waiting.isEmpty())
        assertTrue(NoteQueue(store, "one.reader.b").waiting.isEmpty())
        val server = Server(false)
        reader.send(server) { false }
        assertTrue(server.calls.isEmpty())
        reader.send(server)
        assertEquals("add other ", server.calls.single())
        val resumed = NoteQueue(store, "one.reader.a")
        assertTrue(resumed.waiting.single().conflict)
        assertEquals("my draft", resumed.waiting.single().body)
        resumed.resolve("conflict", useMineAt = 4)
        resumed.send(server)
        assertEquals("change conflict my draft", server.calls.last())
        assertEquals("unassigned", legacy.waiting.single().id)
        resumed.recoverFrom(legacy)
        assertTrue(legacy.waiting.isEmpty())
        assertEquals("unassigned", resumed.waiting.single().id)
    }

    @Test fun editingAnInFlightAddKeepsTheNewerWordsAndOtherQueuedWork() = runTest {
        val queue = NoteQueue(Memory(), "one")
        queue.add("b", input("first", "initial"))
        queue.add("b", input("second", "unchanged"))
        val server = Server(false)
        queue.send(object : NoteSender by server {
            override suspend fun add(bookId: String, input: ReaderNoteInput): ReaderNote {
                if (input.id == "first") queue.change(bookId, "first", "revised", 1)
                return server.add(bookId, input)
            }
        })
        assertEquals(listOf("add first initial", "add second unchanged", "change first revised"), server.calls)
        assertTrue(queue.waiting.isEmpty())
    }

    @Test
    fun atOffersPeopleMetAndHashOffersTagsUsed() {
        val people = listOf("Edda", "Maren Holt", "Tomas")
        assertEquals(listOf("@Edda", "@Maren Holt", "@Tomas"), noteSuggestion("Ask @", 5, people, emptyList())?.choices)
        assertEquals(listOf("@Maren Holt"), noteSuggestion("Ask @ho", 7, people, emptyList())?.choices)
        assertEquals(4, noteSuggestion("Ask @ho", 7, people, emptyList())?.from)
        assertNull(noteSuggestion("mail me@ed", 10, people, emptyList()), "an address is not a mention")
        assertEquals(listOf("#theme"), noteSuggestion("Light #th", 9, people, listOf("theme", "word"))?.choices)
        assertNull(noteSuggestion("Light #theme", 12, people, listOf("theme")), "nothing to offer for a tag already typed")
        assertEquals(listOf("theme", "word", "x-ray"), noteTags("A #Theme, #word and #x-ray. Not&#39; or a#b or #theme again"))
    }
}
