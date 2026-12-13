package wordperch.server

import wordperch.server.install.*
import wordperch.server.library.*
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Note revisions, and the notebook's suggested merges, tags and filing with Accept, Skip and Accept all (F-14). */
class NoteSuggestionsTest {
    @get:Rule val folder = TemporaryFolder()
    private val text = "The harbour lamps came on one by one. Edda waited at the quay with the letter folded twice. " +
        "Nobody came that night. In the morning the gulls were loud. Edda went back to the lamp house and read the letter again. " +
        "The keeper said nothing about it."
    private fun id(n: Int) = "%08d-0000-4000-8000-000000000000".format(n)

    private fun store(): Store {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','${source.id}',1,'Ada',X'00',1),('bea','${source.id}',2,'Bea',X'00',1)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book','${source.id}',1)")
                it.execute("INSERT INTO reading_edition VALUES('v1','book','hash1','text-v1')")
            }
            db.prepareStatement("INSERT INTO reading_resource VALUES('v1','c1.xhtml',?,'h')").use { it.setString(1, text); it.executeUpdate() }
            fun note(n: Int, quote: String, body: String, chapter: Int? = 1) {
                val start = text.indexOf(quote)
                ReaderNoteStore.insert(db, "ada", "book", "v1", ReaderNoteInput("c1.xhtml", start, start + quote.length, quote, body, chapter, id(n)), 1000L + n)
            }
            note(1, "The harbour lamps came on one by one.", "Lamps again.")
            note(2, "Edda waited at the quay", "She expects someone #waiting")          // a few words from note 1: merge
            note(3, "Nobody came", "#waiting #edda")
            note(4, "In the morning", "", chapter = null)          // no chapter: file
            note(5, "Edda went back to the lamp house", "#edda first time she goes back")
            note(6, "The keeper said nothing about it.", "Edda will ask her later.") // mentions Edda: tag
        }
        return store
    }

    @Test
    fun studyEntriesStaySeparateFromTheirSourceAndKeepTheirTerminalTags() {
        store().transaction { db ->
            val old = NoteSuggestionStore.suggestions(db, "ada", null, 1500).first { it.kind == "merge" }
            for ((i, tag) in listOf("explanation", "recap", "reflection", "flashcard").withIndex()) {
                val body = "Who waited?\n\nEdda\n\n#$tag"
                ReaderNoteStore.change(db, "ada", id(2), body, 2000L + i, expected = i + 1)
                val found = NoteSuggestionStore.suggestions(db, "ada", null, 3000L + i)
                assertTrue(found.none { it.note.id == id(2) || it.other?.id == id(2) })
            }
            assertEquals(listOf(old.id), NoteSuggestionStore.accept(db, "ada", listOf(old.id), null, 3100).stale)
            ReaderNoteStore.change(db, "ada", id(2), "My #recap", 3200, expected = 5)
            assertTrue(NoteSuggestionStore.suggestions(db, "ada", null, 3300).any { it.other?.id == id(2) })
        }
    }

    @Test
    fun editsAreRevisionsAndAnOlderOneCanBeRestored() {
        store().transaction { db ->
            val one = ReaderNoteStore.change(db, "ada", id(1), "Lamps, again and again.", 2000, expected = 1)
            assertEquals(2, one.revision)
            assertEquals(2, ReaderNoteStore.change(db, "ada", id(1), "Lamps, again and again.", 2001, expected = 1).revision, "the same words make no new revision")
            assertFailsWith<ReaderFailure> { ReaderNoteStore.change(db, "ada", id(1), "From another device", 2002, expected = 1) }.also { assertEquals("note_changed", it.reason) }
            val history = NoteSuggestionStore.revisions(db, "ada", id(1))
            assertEquals(listOf(2, 1), history.map { it.revision })
            assertEquals("Lamps again.", history.last().body)
            assertTrue(history.first().current)
            val back = NoteSuggestionStore.restore(db, "ada", id(1), NoteRestore(1, 2), 2100)
            assertEquals(3, back.revision); assertEquals("Lamps again.", back.body)
            assertEquals("restore", NoteSuggestionStore.revisions(db, "ada", id(1)).first().reason)
            assertFailsWith<ReaderFailure> { NoteSuggestionStore.revisions(db, "bea", id(1)) }
        }
    }

    @Test
    fun suggestionsMergeTagAndFileAndSkippedOnesStayAway() {
        store().transaction { db ->
            val found = NoteSuggestionStore.suggestions(db, "ada", null, 3000).associateBy { it.kind }
            val merge = assertNotNull(found["merge"])
            assertEquals(setOf(id(1), id(2)), setOf(merge.note.id, merge.other!!.id))
            assertEquals("The harbour lamps came on one by one. Edda waited at the quay", merge.after.quote, "the merged passage spans both")
            assertEquals("Lamps again.\n\nShe expects someone #waiting", merge.after.body)
            val file = assertNotNull(found["file"]); assertEquals(id(4), file.note.id); assertEquals("1", file.value)
            val tag = assertNotNull(found["tag"]); assertEquals(id(6), tag.note.id); assertEquals("edda", tag.value)
            assertTrue(tag.after.body.endsWith("#edda"))

            val original = assertNotNull(ReaderNoteStore.one(db, "ada", tag.note.id))
            val revisions = NoteSuggestionStore.revisions(db, "ada", tag.note.id)
            NoteSuggestionStore.skip(db, "ada", tag.id, 3100)
            assertEquals(original, ReaderNoteStore.one(db, "ada", tag.note.id))
            assertEquals(revisions, NoteSuggestionStore.revisions(db, "ada", tag.note.id))
            assertNull(NoteSuggestionStore.suggestions(db, "ada", null, 3200).firstOrNull { it.kind == "tag" }, "a skipped suggestion stays away")
            assertFailsWith<ReaderFailure> { NoteSuggestionStore.skip(db, "bea", file.id, 3200) }
        }
    }

    @Test
    fun acceptAllMakesOneRevisionPerNoteAndReplayingMakesNone() {
        store().transaction { db ->
            val all = NoteSuggestionStore.suggestions(db, "ada", null, 3000)
            val op = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee"
            val done = NoteSuggestionStore.accept(db, "ada", all.map { it.id }, op, 3300)
            assertEquals(all.size, done.accepted.size)
            assertEquals(listOf(id(2)), done.removed, "the later note of the merge is merged into the earlier")
            val notes = ReaderNoteStore.forBook(db, "ada", "book").associateBy { it.id }
            assertNull(notes[id(2)])
            assertEquals(2, notes.getValue(id(1)).revision)
            assertEquals(1, notes.getValue(id(4)).chapter); assertEquals(2, notes.getValue(id(4)).revision)
            assertEquals(2, notes.getValue(id(6)).revision)
            val revisions = { db.createStatement().use { s -> s.executeQuery("SELECT COUNT(*) FROM reader_note_revision").use { it.next(); it.getInt(1) } } }
            val before = revisions()
            assertEquals(done, NoteSuggestionStore.accept(db, "ada", all.map { it.id }, op, 3400), "replaying returns the first result")
            NoteSuggestionStore.accept(db, "ada", all.map { it.id }, null, 3500)
            assertEquals(before, revisions(), "replaying creates no revisions")
            // A device that sends the merged note again gets the note it became.
            val again = ReaderNoteStore.insert(db, "ada", "book", "v1", ReaderNoteInput("c1.xhtml", 38, 61, "Edda waited at the quay", "x", 1, id(2)), 3600)
            assertEquals(id(1), again.id)
            // Restoring the note before the merge brings the merged note back as its own.
            val restored = NoteSuggestionStore.restore(db, "ada", id(1), NoteRestore(1, 2), 3700)
            assertEquals("Lamps again.", restored.body)
            assertEquals("Edda waited at the quay", assertNotNull(ReaderNoteStore.forBook(db, "ada", "book").firstOrNull { it.id == id(2) }).quote)
        }
    }

    @Test
    fun aSuggestionWhoseNoteChangedIsStale() {
        store().transaction { db ->
            val tag = NoteSuggestionStore.suggestions(db, "ada", null, 3000).first { it.kind == "tag" }
            ReaderNoteStore.change(db, "ada", id(6), "Edda will ask her tomorrow.", 3100)
            val done = NoteSuggestionStore.accept(db, "ada", listOf(tag.id), null, 3200)
            assertEquals(listOf(tag.id), done.stale)
            assertEquals("Edda will ask her tomorrow.", ReaderNoteStore.forBook(db, "ada", "book").first { it.id == id(6) }.body)
        }
    }
}
