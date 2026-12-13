package wordperch.server

import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.display.loadDisplayNotes
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ReaderNoteInput
import wordperch.server.library.ReaderNoteStore
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class ReaderNotesTest {
    @get:Rule val folder = TemporaryFolder()

    @Test
    fun notebookPagesKeepTiedTimestampsAndSeparateReaders() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.dataSource.connection.use { db ->
            val passage = ReaderNoteInput("chapter.xhtml", 0, 4, "Rain", body = "A".repeat(520), chapter = 1)
            val ids = (0..64).map { i ->
                ReaderNoteStore.insert(db, "alice", "book", "edition", passage.copy(start = i, end = i + 4), 100).id
            }
            ReaderNoteStore.insert(db, "bob", "book", "edition", passage, 300)
            val updated = ReaderNoteStore.change(db, "alice", ids.last(), "Edited", 200)
            val first = loadDisplayNotes(db, "alice", 61, full = true)
            assertEquals(61, first.size)
            assertEquals(updated.id, first.first().id)
            assertEquals(updated.revision, first.first().revision)
            assertEquals(passage.body, first[1].body)
            val cursor = first[59]
            val rest = loadDisplayNotes(db, "alice", 61, cursor.createdAt, cursor.id, full = true)
            assertEquals(first.last(), rest.first())
            assertEquals(listOf(updated.id) + ids.dropLast(1).sorted(), (first.take(60) + rest).map { it.id })
        }
    }

    @Test
    fun highlightsAndNotesAreTheReadersOwnAndCanBeChangedAndRemoved() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val passage = ReaderNoteInput("ch1.xhtml", 120, 180, "Fear is the mind-killer.", chapter = 1)
        val (highlight, note) = store.dataSource.connection.use { db ->
            ReaderNoteStore.insert(db, "alice", "dune", "ed-1", passage, 100) to
                ReaderNoteStore.insert(db, "alice", "dune", "ed-1", passage.copy(start = 10, end = 40, body = " Paul's litany. "), 200)
        }
        assertEquals("Paul's litany.", note.body)
        store.dataSource.connection.use { db ->
            // Reading order within the book; another reader sees none of them.
            assertEquals(listOf(note.id, highlight.id), ReaderNoteStore.forBook(db, "alice", "dune").map { it.id })
            assertTrue(ReaderNoteStore.forBook(db, "bob", "dune").isEmpty())
            assertFailsWith<ReaderFailure> { ReaderNoteStore.change(db, "bob", highlight.id, "mine now", 300) }
            assertFailsWith<ReaderFailure> { ReaderNoteStore.delete(db, "bob", highlight.id) }

            val changed = ReaderNoteStore.change(db, "alice", highlight.id, "Worth remembering.", 300)
            assertEquals("Worth remembering.", changed.body)
            assertEquals(listOf(highlight.id, note.id), ReaderNoteStore.recent(db, "alice", 10).map { it.id })

            ReaderNoteStore.delete(db, "alice", note.id)
            assertEquals(listOf(highlight.id), ReaderNoteStore.forBook(db, "alice", "dune").map { it.id })
        }
    }

    @Test
    fun aNoteNeedsAPassage() {
        for (bad in listOf(
            ReaderNoteInput("", 0, 10, "text"),
            ReaderNoteInput("a", 10, 10, "text"),
            ReaderNoteInput("a", 0, 10, "  "),
            ReaderNoteInput("a", 0, 10, "text", body = "x".repeat(8001)),
        )) assertFailsWith<ReaderFailure> { ReaderNoteStore.validate(bad) }
        ReaderNoteStore.validate(ReaderNoteInput("a", 0, 10, "text", body = "fine"))
    }

    @Test
    fun aNoteSentAgainWithItsIdIsKeptOnceAndAnotherReadersIdIsRefused() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val id = "3f2a8c10-1b2c-4d5e-8f90-a1b2c3d4e5f6"
        val passage = ReaderNoteInput("ch1.xhtml", 120, 180, "Fear is the mind-killer.", body = "#litany", chapter = 1, id = id)
        store.dataSource.connection.use { db ->
            val first = ReaderNoteStore.insert(db, "alice", "dune", "ed-1", passage, 100)
            val again = ReaderNoteStore.insert(db, "alice", "dune", "ed-1", passage, 200)
            assertEquals(id, first.id)
            assertEquals(first, again)
            assertEquals(1, ReaderNoteStore.forBook(db, "alice", "dune").size)
            assertFailsWith<ReaderFailure> { ReaderNoteStore.insert(db, "bob", "dune", "ed-1", passage, 300) }
        }
        assertFailsWith<ReaderFailure> { ReaderNoteStore.validate(passage.copy(id = "not-an-id")) }
    }
}
