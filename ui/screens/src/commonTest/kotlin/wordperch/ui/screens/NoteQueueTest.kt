package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.client.ApiException
import wordperch.client.DisplayNote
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
    fun anEditTheServerTookShowsUntilTheNotebookHasFetchedIt() = runTest {
        val queue = NoteQueue(Memory())
        val loaded = DisplayNote("n1", "Chapter 1", "The Lantern", "Chapter 1", "A promise at dusk.", 1, "note", revision = 2)
        queue.taken(ReaderNote("n1", "b", "c1", 0, 1, "q", "Kept lit.", null, 1, 1, revision = 3))
        val shown = queue.overNotebook(listOf(loaded), 1).single()
        assertEquals("Kept lit." to 3, shown.body to shown.revision, "a refresh cut off before it arrived still shows the saved edit")
        queue.taken(ReaderNote("n1", "b", "c1", 0, 1, "q", "", null, 1, 1, revision = 4))
        assertEquals("highlight", queue.overNotebook(listOf(loaded), 1).single().kind, "an edit that left no words is a highlight")
        val newer = loaded.copy(body = "Changed elsewhere.", revision = 5)
        assertEquals(newer, queue.overNotebook(listOf(newer), 1).single(), "a newer copy from the server wins")
        queue.change("b", "n1", "Offline words.", 5, "Changed elsewhere.")
        assertEquals("Offline words.", queue.overNotebook(listOf(newer), 1).single().body, "what waits goes over what was taken")
    }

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
    fun aNotebookEditMadeOfflineShowsAsWaitingSurvivesARestartAndIsSentLater() = runTest {
        val store = Memory()
        val listed = listOf(DisplayNote("old", "Chapter 1", "The Quay", "Chapter 1", "before", 10, kind = "note",
            quote = "The quay", bookId = "b", href = "c1#0", revision = 3))
        val queue = NoteQueue(store, "reader")
        // The editor couldn't reach the server: the edit and a note started in the notebook wait on this device.
        assertTrue(queue.change("b", "old", "after", 3, "before"))
        assertTrue(queue.add("b", input("fresh", "a new thought"), attempted = true))
        val shown = queue.overNotebook(listed, now = 99)
        assertEquals("after", shown.single { it.id == "old" }.body)
        val fresh = shown.single { it.id == "fresh" }
        assertEquals(listOf("The Quay", "Chapter 1", "note", "c1#0"), listOf(fresh.bookTitle, fresh.title, fresh.kind, fresh.href))
        // Editing the waiting entry again replaces that edit and keeps the revision it was based on.
        assertTrue(queue.change("b", "old", "after again", 3, "after"))
        assertEquals("after again", queue.overNotebook(listed, now = 99).single { it.id == "old" }.body)

        val restarted = NoteQueue(store, "reader")
        assertEquals(2, restarted.waiting.size, "kept across a restart")
        val server = Server()
        assertEquals(0, restarted.send(server))
        assertEquals(2, restarted.waiting.size, "still waiting while the server is away")
        server.down = false
        assertEquals(0, restarted.send(server))
        assertEquals(listOf("add fresh a new thought", "change old after again"), server.calls)
        assertTrue(restarted.waiting.isEmpty())
        assertEquals(listed, restarted.overNotebook(listed, now = 99), "nothing left to apply once sent")
    }

    @Test
    fun aQueuedNotebookEditThatConflictsWaitsForAChoiceInsteadOfOverwriting() = runTest {
        val queue = NoteQueue(Memory(), "reader")
        val listed = listOf(DisplayNote("conflict", "Chapter 1", "The Quay", "Chapter 1", "base", 10, kind = "note", bookId = "b", revision = 2))
        assertTrue(queue.change("b", "conflict", "mine", 2, "base"))
        val server = Server(down = false)
        assertEquals(0, queue.send(server))
        assertTrue(server.calls.isEmpty(), "the newer revision on the server is not overwritten")
        assertTrue(queue.waiting.single().conflict)
        assertEquals("mine", queue.overNotebook(listed, now = 99).single().body, "the reader's words are kept to compare")
        assertTrue(queue.resolve("conflict", useMineAt = 4, expected = queue.waiting.single()))
        assertEquals(0, queue.send(server))
        assertEquals(listOf("change conflict mine"), server.calls)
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
