package wordperch.server

import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.install.Store
import wordperch.server.library.ReaderBookmarkInput
import wordperch.server.library.ReaderBookmarkStore
import wordperch.server.library.ReaderFailure
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class ReaderBookmarksTest {
    @get:Rule val folder = TemporaryFolder()

    @Test
    fun bookmarksAreTheReadersOwnAndMarkingTwiceKeepsOne() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.dataSource.connection.use { db ->
            val later = ReaderBookmarkStore.insert(db, "alice", "dune", "ed-1", ReaderBookmarkInput("ch1.xhtml", 900, "  The   spice\nmust flow. "), 1, 100)
            val earlier = ReaderBookmarkStore.insert(db, "alice", "dune", "ed-1", ReaderBookmarkInput("ch1.xhtml", 40, "A beginning."), 1, 200)
            assertEquals("The spice must flow.", later.excerpt)
            // The same place again returns the bookmark already kept.
            assertEquals(later.id, ReaderBookmarkStore.insert(db, "alice", "dune", "ed-1", ReaderBookmarkInput("ch1.xhtml", 900, "again"), 1, 300).id)
            assertEquals(listOf(earlier.id, later.id), ReaderBookmarkStore.forBook(db, "alice", "dune").map { it.id })
            assertTrue(ReaderBookmarkStore.forBook(db, "bob", "dune").isEmpty())
            assertFailsWith<ReaderFailure> { ReaderBookmarkStore.delete(db, "bob", later.id) }
            ReaderBookmarkStore.delete(db, "alice", later.id)
            assertEquals(listOf(earlier.id), ReaderBookmarkStore.forBook(db, "alice", "dune").map { it.id })
        }
    }

    @Test
    fun aBookmarkNeedsAPlaceAndWords() {
        for (bad in listOf(
            ReaderBookmarkInput("", 0, "words"),
            ReaderBookmarkInput("a", -1, "words"),
            ReaderBookmarkInput("a", 0, "   "),
            ReaderBookmarkInput("a", 0, "x".repeat(401)),
        )) assertFailsWith<ReaderFailure> { ReaderBookmarkStore.validate(bad) }
        ReaderBookmarkStore.validate(ReaderBookmarkInput("a", 0, "fine"))
    }
}
