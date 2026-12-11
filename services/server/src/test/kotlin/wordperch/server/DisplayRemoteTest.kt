package wordperch.server

import wordperch.server.display.*
import wordperch.server.install.*
import wordperch.server.library.*
import wordperch.server.reading.*
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class DisplayRemoteTest {
    @get:Rule val folder = TemporaryFolder()
    private val tv = "6d0a3c1e-1b2c-4d5e-8f90-123456789abc"
    private val text = "The harbour lamps came on one by one. Edda waited at the quay with the letter folded twice.\n\nNobody came."

    private fun store(): Store {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','${source.id}',1,'Ada',X'00',1),('bea','${source.id}',2,'Bea',X'00',1)")
                it.execute("INSERT INTO library_series(id, connection_id, upstream_id) VALUES('book','${source.id}',1)")
                it.execute("INSERT INTO reading_edition VALUES('edition','book','hash','text-v1')")
            }
            db.prepareStatement("INSERT INTO reading_resource VALUES('edition','c1.xhtml',?,'h')").use { it.setString(1, text); it.executeUpdate() }
            db.prepareStatement("INSERT INTO display_device VALUES(?,'ada','Living room TV',X'01',100000)").use { it.setString(1, tv); it.executeUpdate() }
        }
        return store
    }

    private fun reading(offset: Int = 0, playing: Boolean? = null, mode: String = "pages") =
        DisplayNowInput(mode, "book", "edition", "The Lantern Keeper", "Chapter 1", "c1.xhtml", offset, playing)

    @Test
    fun thePhoneSeesWhatTheTvShowsAndOnlyItsOwnReadersTv() {
        store().transaction { db ->
            assertFalse(DisplayRemote.now(db, "ada", tv, 1000).live, "a TV that never reported isn't live")
            DisplayRemote.report(db, tv, "ada", reading(offset = 38, playing = true, mode = "focus"), 1000)
            val now = DisplayRemote.now(db, "ada", tv, 1010)
            assertTrue(now.live)
            assertEquals("Living room TV", now.device)
            assertEquals("focus", now.mode)
            assertEquals(true, now.playing)
            assertEquals("Edda waited at the quay with the letter folded twice.", now.passage, "the paragraph from the TV's place, to its end")
            assertEquals(38, now.passageStart)
            assertFalse(DisplayRemote.now(db, "ada", tv, 1000 + DisplayRemote.LIVE_SECONDS + 1).live, "a TV that went quiet isn't live")
            assertFailsWith<ReaderFailure> { DisplayRemote.now(db, "bea", tv, 1010) }
            // A place outside the book is refused, as it is for the reader's own places.
            assertFailsWith<ReaderFailure> { DisplayRemote.report(db, tv, "ada", reading().copy(href = "elsewhere.xhtml"), 1020) }
        }
    }

    @Test
    fun theTvTakesEachRequestOnceAndAnOldOneLapses() {
        store().transaction { db ->
            assertFailsWith<ReaderFailure>("nothing to pause on a TV that isn't reading") { DisplayRemote.command(db, "ada", tv, "pause", 1000) }
            DisplayRemote.report(db, tv, "ada", reading(playing = true, mode = "listen"), 1000)
            DisplayRemote.command(db, "ada", tv, "pause", 1001)
            DisplayRemote.command(db, "ada", tv, "next", 1002)
            assertFailsWith<ReaderFailure> { DisplayRemote.command(db, "ada", tv, "erase", 1002) }
            assertFailsWith<ReaderFailure> { DisplayRemote.command(db, "bea", tv, "pause", 1002) }
            assertEquals(listOf("pause", "next"), DisplayRemote.report(db, tv, "ada", reading(playing = false, mode = "listen"), 1003).commands.map { it.action })
            assertTrue(DisplayRemote.report(db, tv, "ada", reading(mode = "listen"), 1005).commands.isEmpty(), "each request comes once")
            DisplayRemote.command(db, "ada", tv, "play", 1006)
            assertTrue(DisplayRemote.report(db, tv, "ada", reading(mode = "listen"), 1006 + DisplayRemote.COMMAND_SECONDS + 1).commands.isEmpty(),
                "a request the TV didn't take in time doesn't fire later")
            // On Home there is nothing to act on.
            DisplayRemote.report(db, tv, "ada", DisplayNowInput("home"), 1100)
            assertEquals("home", DisplayRemote.now(db, "ada", tv, 1101).mode)
            assertFailsWith<ReaderFailure> { DisplayRemote.command(db, "ada", tv, "pause", 1101) }
            // Unpairing the TV takes what it showed with it.
            revokeDisplay(db, "ada", tv)
            assertEquals(null, DisplayRemote.bookOf(db, tv))
        }
    }

    @Test
    fun aSavedPlaceNamesTheDeviceThatSavedIt() {
        store().transaction { db ->
            saveCheckpoint(db, "ada", "edition", "op-1", 0, CheckpointRequest("c1.xhtml", 38, "Pixel 9"))
            assertEquals("Pixel 9", checkpoint(db, "ada", "edition")?.savedBy)
            saveCheckpoint(db, "ada", "edition", "op-2", 1, CheckpointRequest("c1.xhtml", 40, "a\u0007bell"))
            assertEquals(null, checkpoint(db, "ada", "edition")?.savedBy, "a name with control characters isn't shown")
        }
    }

    @Test
    fun theTvNeverOverwritesAPlaceReadFurtherElsewhere() {
        store().transaction { db ->
            val first = saveTvPlace(db, "ada", "edition", DisplayProgressSave("c1.xhtml", 10, 0), "Living room TV")
            assertTrue(first.saved)
            // The phone reads on.
            val phone = saveTvPlace(db, "ada", "edition", DisplayProgressSave("c1.xhtml", 60, first.checkpoint.revision), "Phone")
            assertTrue(phone.saved)
            // The TV, still at the revision it saw, pages back: nothing is written, and it learns of the further place.
            val tvAgain = saveTvPlace(db, "ada", "edition", DisplayProgressSave("c1.xhtml", 12, first.checkpoint.revision), "Living room TV")
            assertFalse(tvAgain.saved)
            assertEquals(60, tvAgain.checkpoint.offset)
            assertEquals(60, checkpoint(db, "ada", "edition")!!.offset)
            // Choosing to stay, it saves against the place it now knows.
            val stay = saveTvPlace(db, "ada", "edition", DisplayProgressSave("c1.xhtml", 12, tvAgain.checkpoint.revision), "Living room TV")
            assertTrue(stay.saved)
            assertEquals(12, checkpoint(db, "ada", "edition")!!.offset)
            // An older TV that sends no revision saves as before.
            assertTrue(saveTvPlace(db, "ada", "edition", DisplayProgressSave("c1.xhtml", 20), "Old TV").saved)
            // A place outside the book is refused.
            assertFailsWith<ReaderFailure> { saveTvPlace(db, "ada", "edition", DisplayProgressSave("elsewhere.xhtml", 0), "Living room TV") }
        }
    }

    @Test
    fun thePhoneCanAskATvThatIsOnToOpenABook() {
        store().transaction { db ->
            val book = "0f1e2d3c-4b5a-4968-8776-655443322110"
            // Off: never reported.
            assertFailsWith<ReaderFailure> { DisplayRemote.command(db, "ada", tv, "open:$book", 1000) }
            // On Home: pausing has nothing to act on, but a book can be opened.
            DisplayRemote.report(db, tv, "ada", DisplayNowInput("home"), 1000)
            assertFailsWith<ReaderFailure> { DisplayRemote.command(db, "ada", tv, "pause", 1005) }
            DisplayRemote.command(db, "ada", tv, "open:$book", 1005)
            assertEquals(listOf("open:$book"), DisplayRemote.report(db, tv, "ada", DisplayNowInput("home"), 1010).commands.map { it.action })
            // Only a book id, and only the TV's own reader.
            assertFailsWith<ReaderFailure> { DisplayRemote.command(db, "ada", tv, "open:../etc", 1010) }
            assertFailsWith<ReaderFailure> { DisplayRemote.command(db, "bea", tv, "open:$book", 1010) }
            assertEquals(book, DisplayRemote.opens("open:$book"))
            assertEquals(null, DisplayRemote.opens("pause"))
        }
    }
}
