package wordperch.server

import wordperch.server.install.*
import wordperch.server.library.*
import wordperch.server.reading.*
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** When Kavita replaces a book's file, notes follow their passages word for word, and wait for the reader otherwise (F-14). */
class NoteCarryOverTest {
    @get:Rule val folder = TemporaryFolder()
    private val kept = "11111111-1111-4111-8111-111111111111"
    private val reworded = "22222222-2222-4222-8222-222222222222"
    private val gone = "33333333-3333-4333-8333-333333333333"
    private val old = "The harbour lamps came on one by one. Edda waited at the quay with the letter folded twice. Nobody came that night."
    // A new opening line shifts every offset; the second sentence lost its ending; the last one was cut.
    private val new = "A preface was added here. The harbour lamps came on one by one. Edda waited at the quay with the letter, which she had folded twice."

    private fun store(): Store {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','${source.id}',1,'Ada',X'00',1),('bea','${source.id}',2,'Bea',X'00',1)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book','${source.id}',1)")
                it.execute("INSERT INTO reading_edition VALUES('v1','book','hash1','text-v1')")
                it.execute("INSERT INTO reading_edition VALUES('v2','book','hash2','text-v1')")
            }
            for ((e, t) in listOf("v1" to old, "v2" to new))
                db.prepareStatement("INSERT INTO reading_resource VALUES(?,'c1.xhtml',?,'h')").use { it.setString(1, e); it.setString(2, t); it.executeUpdate() }
            fun note(id: String, quote: String) {
                val start = old.indexOf(quote)
                ReaderNoteStore.insert(db, "ada", "book", "v1", ReaderNoteInput("c1.xhtml", start, start + quote.length, quote, "mine", 1, id), 1000)
            }
            note(kept, "The harbour lamps came on one by one.")
            note(reworded, "Edda waited at the quay with the letter folded twice.")
            note(gone, "Nobody came that night.")
        }
        return store
    }

    @Test
    fun anUnchangedPassageMovesAndTheRestWaitWithAClosestSpot() {
        store().transaction { db ->
            assertEquals(1, NoteCarryOver.carryOver(db, "ada", "book", "v2", 2000))
            val notes = ReaderNoteStore.forBook(db, "ada", "book").associateBy { it.id }
            val moved = notes.getValue(kept)
            assertNull(moved.placement)
            assertEquals(new.indexOf("The harbour lamps"), moved.start, "it found the passage at its new offset")
            assertEquals("The harbour lamps came on one by one.", new.substring(moved.start, moved.end))
            assertEquals("review", notes.getValue(reworded).placement, "nothing is moved on a guess")
            assertEquals("review", notes.getValue(gone).placement)

            val reviews = NoteCarryOver.reviews(db, "ada", "book", "v2").associateBy { it.note.id }
            val spot = assertNotNull(reviews.getValue(reworded).spot, "the closest spot starts where the old passage's opening is")
            assertTrue(new.substring(spot.start).startsWith("Edda waited at the quay with the letter"))
            assertTrue(spot.end == new.length || !new[spot.end].isLetterOrDigit(), "the spot ends on a whole word: '${spot.text}'")
            assertNull(reviews.getValue(gone).spot, "no spot when nothing of it is left")

            // Use this spot; leave the other one unplaced.
            val placed = NoteCarryOver.place(db, "ada", reworded, "v2", NotePlace(spot.href, spot.start, spot.end), 2100)
            assertNull(placed.placement)
            assertEquals(spot.text.trim(), placed.quote, "its quote is the new passage")
            assertEquals("mine", placed.body, "the reader's words are kept")
            NoteCarryOver.leave(db, "ada", gone)
            assertTrue(NoteCarryOver.reviews(db, "ada", "book", "v2").isEmpty())
            assertEquals("left", ReaderNoteStore.forBook(db, "ada", "book").first { it.id == gone }.placement)
            // Preparing again leaves a note left unplaced alone.
            NoteCarryOver.carryOver(db, "ada", "book", "v2", 2200)
            assertEquals("left", ReaderNoteStore.forBook(db, "ada", "book").first { it.id == gone }.placement)
        }
    }

    @Test
    fun bookmarksAndTheSavedPlaceFollowTheirTextIntoTheNewFile() {
        store().transaction { db ->
            val edda = old.indexOf("Edda waited")
            ReaderBookmarkStore.insert(db, "ada", "book", "v1", ReaderBookmarkInput("c1.xhtml", edda, "Edda waited"), 1, 1000)
            // A bookmark on text the new file cut stays where it was.
            ReaderBookmarkStore.insert(db, "ada", "book", "v1", ReaderBookmarkInput("c1.xhtml", old.indexOf("Nobody"), "Nobody came"), 1, 1001)
            db.createStatement().use {
                it.execute("INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at,saved_by) VALUES('ada','v1','c1.xhtml',0,4,1500,'Living room TV')")
            }
            NoteCarryOver.carryPlaces(db, "ada", "book", "v2")
            val marks = ReaderBookmarkStore.forBook(db, "ada", "book").map { it.offset }.toSet()
            assertTrue(new.indexOf("Edda waited") in marks, "the bookmark moved to the same words: $marks")
            assertTrue(old.indexOf("Nobody") in marks, "the one whose words are gone stayed")
            val place = assertNotNull(checkpoint(db, "ada", "v2"))
            assertEquals(new.indexOf("The harbour lamps"), place.offset)
            assertEquals("Living room TV", place.savedBy)
            // Once there is a place in the new file, an older one never overwrites it.
            db.createStatement().use { it.execute("UPDATE reading_checkpoint SET utf16_offset=0, saved_at=9999 WHERE edition_id='v1'") }
            NoteCarryOver.carryPlaces(db, "ada", "book", "v2")
            assertEquals(new.indexOf("The harbour lamps"), checkpoint(db, "ada", "v2")!!.offset)
        }
    }

    @Test
    fun onlyTheReaderPlacesTheirNotesAndOnlyOnRealText() {
        store().transaction { db ->
            NoteCarryOver.carryOver(db, "ada", "book", "v2", 2000)
            assertFailsWith<ReaderFailure> { NoteCarryOver.place(db, "bea", reworded, "v2", NotePlace("c1.xhtml", 0, 10), 2100) }
            assertFailsWith<ReaderFailure> { NoteCarryOver.leave(db, "bea", reworded) }
            assertFailsWith<ReaderFailure> { NoteCarryOver.place(db, "ada", reworded, "v2", NotePlace("c1.xhtml", 0, 10_000), 2100) }
            assertFailsWith<ReaderFailure> { NoteCarryOver.place(db, "ada", reworded, "v2", NotePlace("missing.xhtml", 0, 10), 2100) }
        }
    }
}
