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

/**
 * When Kavita replaces a book's file (F-14), or the book has another edition in another library (#188), notes, the
 * reader's place and their confirmed reading follow their text word for word, and nothing moves on a guess.
 */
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
                it.addBook("book", "${source.id}", 1)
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

    // Two editions of one book in two libraries: the second added a preface and reworded the harbour chapter's end.
    private val arrival = "Arrival\n\nThe ferry left at dawn. Mara counted the gulls on the rail.\n\nThe bell rang twice. Nobody turned."
    private val harbour = "The Harbour\n\nLamps came on along the quay one by one.\n\nEdda kept the letter folded in her coat."
    private val harbourNew = "The Harbour\n\nLamps came on along the quay, slowly.\n\nEdda kept the letter in her coat."
    // Even its first 24 characters changed: no part of "Edda kept the letter folded…" is in the new edition.

    private fun editions(): Store {
        val root = folder.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','${source.id}',1,'Ada',X'00',1)")
                it.addBook("book", "${source.id}", 1)
                it.execute("INSERT INTO reading_edition VALUES('a','book','hash-a','text-v1')")
                it.execute("INSERT INTO reading_edition VALUES('b','book','hash-b','text-v1')")
            }
            val texts = listOf("a" to listOf("one.xhtml" to arrival, "two.xhtml" to harbour),
                "b" to listOf("preface.xhtml" to "Preface\n\nThis edition adds a map.", "ch1.xhtml" to arrival, "ch2.xhtml" to harbourNew))
            for ((e, resources) in texts) for ((href, text) in resources)
                db.prepareStatement("INSERT INTO reading_resource VALUES(?,?,?,'h')").use { it.setString(1, e); it.setString(2, href); it.setString(3, text); it.executeUpdate() }
        }
        return store
    }

    private fun java.sql.Connection.place(edition: String, href: String, offset: Int, at: Long) = createStatement().use {
        it.execute("INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at,saved_by) VALUES('ada','$edition','$href',$offset,1,$at,'Phone')")
    }

    private fun java.sql.Connection.confirmed(edition: String) =
        prepareStatement("SELECT href, start_utf16, end_utf16 FROM confirmed_reading_range WHERE principal_id='ada' AND edition_id=? ORDER BY href, start_utf16").use {
            it.setString(1, edition); it.executeQuery().use { r -> buildList { while (r.next()) add(Triple(r.getString(1), r.getInt(2), r.getInt(3))) } }
        }

    @Test
    fun aPlaceFoundWordForWordOpensThereInTheOtherEdition() {
        editions().transaction { db ->
            db.place("a", "one.xhtml", arrival.indexOf("Mara counted"), 1000)
            val carried = NoteCarryOver.carryPlaces(db, "ada", "book", "b")
            assertEquals(false, carried.lostPlace)
            val place = assertNotNull(checkpoint(db, "ada", "b"))
            assertEquals("ch1.xhtml" to arrival.indexOf("Mara counted"), place.href to place.offset, "found once, in the renamed section")
        }
    }

    @Test
    fun aPlaceWhoseTextChangedOpensAtItsSectionAndSaysSo() {
        editions().transaction { db ->
            db.place("a", "two.xhtml", harbour.indexOf("Edda kept"), 1000)
            val carried = NoteCarryOver.carryPlaces(db, "ada", "book", "b")
            assertTrue(carried.lostPlace, "the reader is told their place was in another edition")
            val place = assertNotNull(checkpoint(db, "ada", "b"))
            assertEquals("ch2.xhtml" to 0, place.href to place.offset, "the start of the section with the same title")
        }
        editions().transaction { db ->
            // A section no longer there by its title: the book's start, and no saved place to guess with.
            db.createStatement().use { it.execute("UPDATE reading_resource SET text='Chapter Two' || substr(text, 12) WHERE edition_id='b' AND href='ch2.xhtml'") }
            db.place("a", "two.xhtml", harbour.indexOf("Edda kept"), 1000)
            assertTrue(NoteCarryOver.carryPlaces(db, "ada", "book", "b").lostPlace)
            assertNull(checkpoint(db, "ada", "b"))
        }
    }

    @Test
    fun confirmedReadingCarriesOnlyWhereBothEndsAreFound() {
        editions().transaction { db ->
            db.place("a", "one.xhtml", 0, 1000)
            // The whole of Arrival, and the harbour chapter up to its changed end.
            saveRange(db, "ada", "a", "one.xhtml", arrival, wordperch.reader.ReadRange(0, arrival.length))
            saveRange(db, "ada", "a", "two.xhtml", harbour, wordperch.reader.ReadRange(0, harbour.length))
            NoteCarryOver.carryPlaces(db, "ada", "book", "b")
            assertEquals(listOf(Triple("ch1.xhtml", 0, arrival.length)), db.confirmed("b"), "the reworded chapter isn't read in the new edition")
            // Reading confirmed later in the other library's edition comes over too, and carrying again adds nothing twice.
            db.createStatement().use { it.execute("DELETE FROM confirmed_reading_range WHERE edition_id='a' AND href='two.xhtml'") }
            saveRange(db, "ada", "a", "two.xhtml", harbour, wordperch.reader.ReadRange(0, 11))
            NoteCarryOver.carryPlaces(db, "ada", "book", "b")
            NoteCarryOver.carryPlaces(db, "ada", "book", "b")
            assertEquals(listOf(Triple("ch1.xhtml", 0, arrival.length), Triple("ch2.xhtml", 0, 11)), db.confirmed("b"))
        }
    }

    @Test
    fun aNoteAnchoredToAnotherEditionIsInPlaceAgainOnItsOwn() {
        editions().transaction { db ->
            val quote = "Lamps came on along the quay one by one."
            val start = harbour.indexOf(quote)
            ReaderNoteStore.insert(db, "ada", "book", "a", ReaderNoteInput("two.xhtml", start, start + quote.length, quote, "lovely", 1, kept), 1000)
            NoteCarryOver.carryOver(db, "ada", "book", "b", 2000)
            val anchored = ReaderNoteStore.forBook(db, "ada", "book").single()
            val edition = db.prepareStatement("SELECT edition_id FROM reader_note WHERE id=?").use { it.setString(1, kept); it.executeQuery().use { r -> r.next(); r.getString(1) } }
            assertEquals("review" to "a", anchored.placement to edition, "it keeps its own edition and highlights nothing in the other")
            NoteCarryOver.carryOver(db, "ada", "book", "a", 3000)
            val back = ReaderNoteStore.forBook(db, "ada", "book").single()
            assertNull(back.placement, "opening its own edition shows it in place as before")
            assertEquals(start, back.start)
        }
    }
}
