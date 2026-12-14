package wordperch.server

import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.install.Store
import wordperch.server.library.BookMarksChange
import wordperch.server.library.FeedbackInput
import wordperch.server.library.ReaderAccountStore
import wordperch.server.library.ExportOptions
import wordperch.server.library.renewReaderSession
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ReaderNoteInput
import wordperch.server.library.ReaderNoteStore
import java.io.ByteArrayInputStream
import java.util.zip.ZipInputStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class ReaderAccountTest {
    @get:Rule val folder = TemporaryFolder()

    private fun store(): Store {
        val root = folder.root.toPath()
        return Store(root.resolve("state"), root.resolve("assets"))
    }

    @Test
    fun preferencesHaveDefaultsAndAcceptOnlyKnownValues() {
        val store = store()
        store.dataSource.connection.use { db ->
            val defaults = ReaderAccountStore.preferences(db, "alice").values
            assertEquals("inbox", defaults["notify.newBooks"])
            assertEquals("90", defaults["ask.keepDays"])
            assertEquals("device", defaults["ui.language"])
            assertEquals("es", ReaderAccountStore.change(db, "alice", mapOf("ui.language" to "es"), 100).values["ui.language"])
            assertFailsWith<ReaderFailure> { ReaderAccountStore.change(db, "alice", mapOf("ui.language" to "xx"), 100) }
            ReaderAccountStore.change(db, "alice", mapOf("ui.language" to "device"), 100)
            assertEquals(ReaderAccountStore.defaults.keys, defaults.keys)

            val changed = ReaderAccountStore.change(db, "alice", mapOf("ask.keepDays" to "30", "notify.newBooks" to "off"), 100).values
            assertEquals("30", changed["ask.keepDays"])
            assertEquals("off", changed["notify.newBooks"])
            val routed = ReaderAccountStore.change(db, "alice", mapOf("notify.admin" to "phone", "notify.quiet" to "off", "notify.reminder" to "21:00"), 100).values
            assertEquals(listOf("phone", "off", "21:00", "hold"), listOf(routed["notify.admin"], routed["notify.quiet"], routed["notify.reminder"], routed["notify.whileReading"]))
            // Another reader keeps the defaults.
            assertEquals("inbox", ReaderAccountStore.preferences(db, "bob").values["notify.newBooks"])

            for (bad in listOf(mapOf("ask.keepDays" to "12"), mapOf("unknown" to "on"), mapOf("notify.xray" to "loud"), mapOf("notify.quiet" to "1-2"),
                    mapOf("notify.reminder" to "21:30"), mapOf("notify.whileReading" to "maybe"), emptyMap()))
                assertFailsWith<ReaderFailure> { ReaderAccountStore.change(db, "alice", bad, 200) }
        }
    }

    @Test
    fun askHistoryKeepsQuestionsForAsLongAsTheReaderChooses() {
        val store = store()
        val day = 86_400L
        store.dataSource.connection.use { db ->
            ReaderAccountStore.recordAsk(db, "alice", "dune", "Who is Stilgar?", 7, 0)
            ReaderAccountStore.recordAsk(db, "alice", "dune", "Where is Arrakeen?", 9, 10 * day)
            assertEquals(2, ReaderAccountStore.data(db, "alice").asks)
            // Keeping seven days drops the question from ten days ago.
            ReaderAccountStore.change(db, "alice", mapOf("ask.keepDays" to "7"), 10 * day + 1)
            assertEquals(1, ReaderAccountStore.data(db, "alice").asks)

            val log = ReaderAccountStore.aiLog(db, "alice").entries
            assertEquals(1, log.size)
            assertEquals("Chapters 1 to 9", log.single().read)
            assertTrue("Where is Arrakeen?" in log.single().why)
            assertTrue(ReaderAccountStore.aiLog(db, "bob").entries.isEmpty())
        }
    }

    @Test
    fun exportHoldsNotesReadingAndQuestionsAndForgettingABookRemovesThem() {
        val store = store()
        store.dataSource.connection.use { db ->
            ReaderNoteStore.insert(db, "alice", "dune", "ed-1", ReaderNoteInput("ch1.xhtml", 0, 20, "Fear is the mind-killer.", "The litany.", 1), 100)
            ReaderNoteStore.insert(db, "alice", "dune", "ed-1", ReaderNoteInput("ch2.xhtml", 0, 20, "A highlight only."), 110)
            ReaderNoteStore.insert(db, "alice", "emma", "ed-2", ReaderNoteInput("ch1.xhtml", 0, 20, "Emma Woodhouse, handsome."), 120)
            ReaderAccountStore.recordAsk(db, "alice", "dune", "Who is Jessica?", 3, 130)

            val data = ReaderAccountStore.data(db, "alice")
            assertEquals(1, data.notes)
            assertEquals(2, data.highlights)

            val files = HashMap<String, String>()
            ZipInputStream(ByteArrayInputStream(ReaderAccountStore.export(db, "alice", "Alice", 200).bytes)).use { zip ->
                while (true) { val e = zip.nextEntry ?: break; files[e.name] = zip.readBytes().decodeToString() }
            }
            assertEquals(setOf("README.txt", "notes.md", "reading.csv", "chapters.csv", "ask.json", "wordperch.json", "goodreads.csv"), files.keys)
            assertTrue("Fear is the mind-killer." in files.getValue("notes.md"))
            assertTrue("The litany." in files.getValue("notes.md"))
            assertTrue("Who is Jessica?" in files.getValue("ask.json"))

            ReaderAccountStore.forgetBook(db, "alice", "dune")
            assertTrue(ReaderNoteStore.forBook(db, "alice", "dune").isEmpty())
            assertEquals(1, ReaderNoteStore.forBook(db, "alice", "emma").size)
            assertEquals(0, ReaderAccountStore.data(db, "alice").asks)
        }
    }

    @Test
    fun exportChoicesPickFormatFolderContentsAndBook() {
        val store = store()
        store.dataSource.connection.use { db ->
            ReaderNoteStore.insert(db, "alice", "dune", "ed-1", ReaderNoteInput("ch1.xhtml", 0, 20, "Fear is the mind-killer.", "The litany. #fear", 1), 100)
            ReaderNoteStore.insert(db, "alice", "emma", "ed-2", ReaderNoteInput("ch1.xhtml", 0, 20, "Emma Woodhouse, handsome."), 120)
            ReaderAccountStore.recordAsk(db, "alice", "dune", "Who is Jessica?", 3, 130)
            fun unzip(b: ByteArray) = HashMap<String, String>().also { files ->
                ZipInputStream(ByteArrayInputStream(b)).use { zip -> while (true) { val e = zip.nextEntry ?: break; files[e.name] = zip.readBytes().decodeToString() } }
            }
            // Everything, without Ask history, for one book.
            val one = ReaderAccountStore.export(db, "alice", "Alice", 200, ExportOptions(ask = false, book = "dune"))
            val files = unzip(one.bytes)
            assertEquals(setOf("README.txt", "notes.md", "reading.csv", "chapters.csv", "wordperch.json"), files.keys)
            assertTrue("Fear is the mind-killer." in files.getValue("notes.md") && "Emma" !in files.getValue("notes.md"))
            assertTrue("Emma" !in files.getValue("wordperch.json"))
            // Markdown: a file per note with its id and revision in frontmatter, in the chosen folder.
            val md = ReaderAccountStore.export(db, "alice", "Alice", 200, ExportOptions(format = "markdown", folder = "Reading/Books?"))
            val notes = unzip(md.bytes)
            val note = notes.entries.single { it.key.endsWith(".md") && "wordperch_id:" in it.value && "Fear" in it.value }
            assertTrue(note.key.startsWith("Reading Books/"), note.key)
            assertTrue("wordperch_revision: 1" in note.value && "tags: [fear]" in note.value && "chapter: 1" in note.value, note.value)
            assertTrue(notes.keys.any { it.endsWith(".md") && notes.getValue(it).contains("[[") }, "each book has a list of its notes")
            // JSON alone, for importing on another server.
            val json = ReaderAccountStore.export(db, "alice", "Alice", 200, ExportOptions(format = "json"))
            assertTrue(!json.zip && json.name.endsWith(".json") && "wordperch-reader-archive" in json.bytes.decodeToString())
            assertFailsWith<ReaderFailure> { ReaderAccountStore.export(db, "alice", "Alice", 200, ExportOptions(format = "pdf")) }
        }
    }

    @Test
    fun deletingAProfileRemovesOnlyThatReadersRecords() {
        val store = store()
        store.transaction { db ->
            ReaderNoteStore.insert(db, "alice", "dune", "ed-1", ReaderNoteInput("ch1.xhtml", 0, 20, "Mine."), 100)
            ReaderNoteStore.insert(db, "bob", "dune", "ed-1", ReaderNoteInput("ch1.xhtml", 0, 20, "Bob's."), 100)
            ReaderAccountStore.change(db, "alice", mapOf("notify.xray" to "off"), 100)
            ReaderAccountStore.recordAsk(db, "alice", "dune", "Who is Paul?", 1, 100)
            ReaderAccountStore.deleteProfile(db, "alice")
        }
        store.dataSource.connection.use { db ->
            assertTrue(ReaderNoteStore.recent(db, "alice", 10).isEmpty())
            assertEquals(1, ReaderNoteStore.recent(db, "bob", 10).size)
            assertEquals("inbox", ReaderAccountStore.preferences(db, "alice").values["notify.xray"])
            assertEquals(0, ReaderAccountStore.data(db, "alice").asks)
        }
    }

    @Test
    fun feedbackReachesTheAdminAndIsChecked() {
        val store = store()
        store.dataSource.connection.use { db ->
            val sent = ReaderAccountStore.sendFeedback(db, "alice", "Alice", FeedbackInput("book", "The cover is wrong.", "dune"), 100)
            ReaderAccountStore.sendFeedback(db, "bob", "Bob", FeedbackInput("idea", "A darker Paper theme."), 200)
            assertFailsWith<ReaderFailure> { ReaderAccountStore.sendFeedback(db, "bob", "Bob", FeedbackInput("book", "No book named."), 300) }
            assertFailsWith<ReaderFailure> { ReaderAccountStore.sendFeedback(db, "bob", "Bob", FeedbackInput("rant", "Hm."), 300) }

            ReaderAccountStore.markFeedback(db, sent.id, "done")
            val items = ReaderAccountStore.feedback(db).items
            assertEquals(listOf("Bob", "Alice"), items.map { it.reader })
            assertEquals("done", items.last().state)
            assertFailsWith<ReaderFailure> { ReaderAccountStore.markFeedback(db, sent.id, "deleted") }
        }
    }

    @Test
    fun aReaderSessionStaysWhileUsedAndEndsAfterAMonthUnused() {
        val store = store()
        val month = Store.READER_SESSION_SECONDS.toLong()
        store.dataSource.connection.use { db ->
            fun expiry() = db.prepareStatement("SELECT expiry FROM reader_session WHERE verifier=X'01'").use { it.executeQuery().use { r -> if (r.next()) r.getLong(1) else null } }
            // Only the session row matters here, not the reader it belongs to.
            db.createStatement().use { it.execute("PRAGMA foreign_keys=OFF"); it.execute("INSERT INTO reader_session VALUES(X'01','alice',${1_000 + month})") }
            assertFalse(renewReaderSession(db, byteArrayOf(1), 1_000 + 3_600), "used within a day: not written again")
            assertTrue(renewReaderSession(db, byteArrayOf(1), 1_000 + 2 * 86_400))
            assertEquals(1_000 + 2 * 86_400 + month, expiry())
            // A session that already ended is not brought back.
            assertFalse(renewReaderSession(db, byteArrayOf(1), 1_000 + 2 * 86_400 + month + 1))
            assertFalse(renewReaderSession(db, byteArrayOf(2), 5_000))
        }
    }

    @Test
    fun theInboxShowsTheAdminsAnswersUntilTheReaderHasSeenThem() {
        val store = store()
        store.dataSource.connection.use { db ->
            val sent = ReaderAccountStore.sendFeedback(db, "alice", "Alice", FeedbackInput("idea", "A darker Paper theme."), 100)
            assertTrue(ReaderAccountStore.inbox(db, "alice", 200) { it.toSet() }.items.isEmpty())
            ReaderAccountStore.markFeedback(db, sent.id, "done")
            val inbox = ReaderAccountStore.inbox(db, "alice", java.time.Instant.now().epochSecond) { it.toSet() }
            assertEquals(1, inbox.unread)
            assertEquals("Your admin dealt with your idea", inbox.items.single().title)
            assertTrue(ReaderAccountStore.inbox(db, "bob", 200) { it.toSet() }.items.isEmpty())

            ReaderAccountStore.inboxSeen(db, "alice", java.time.Instant.now().epochSecond + 1)
            assertEquals(0, ReaderAccountStore.inbox(db, "alice", 300) { it.toSet() }.unread)
            // The hidden "seen" mark is not a setting the reader can see or change.
            assertTrue("inbox.seenAt" !in ReaderAccountStore.preferences(db, "alice").values)
            ReaderAccountStore.change(db, "alice", mapOf("notify.admin" to "off"), 400)
            assertTrue(ReaderAccountStore.inbox(db, "alice", 500) { it.toSet() }.items.isEmpty())
        }
    }

    @Test
    fun aReplyAboutLaterChaptersWaitsUntilTheReaderGetsThere() {
        val store = store()
        store.dataSource.connection.use { db ->
            val sent = ReaderAccountStore.sendFeedback(db, "alice", "Alice", FeedbackInput("book", "Is the letter a mistake?", "dune"), 100)
            ReaderAccountStore.replyFeedback(db, sent.id, "No: the letter comes back when the lamp keeper leaves.", 9, 200)
            var chapter: Int? = 7
            var place = 7
            fun inbox() = ReaderAccountStore.inbox(db, "alice", java.time.Instant.now().epochSecond, { chapter?.let { it to maxOf(it, place) } }) { it.toSet() }.items
            val waiting = inbox().single()
            assertEquals("A reply waits for Chapter 9", waiting.title)
            assertEquals(9, waiting.waitsFor)
            assertTrue("lamp keeper" !in waiting.body, "nothing of the reply shows before Chapter 9")
            // A place past the chapter isn't reading WordPerch has seen; the reader is told how to count it.
            place = 10
            assertTrue("Count up to my place" in inbox().single().body)
            assertEquals("A reply waits for Chapter 9", inbox().single().title)
            chapter = 9
            assertEquals("No: the letter comes back when the lamp keeper leaves.", inbox().single().body)
            // A reply that names no chapter shows at once; the admin sees their answer beside what was sent.
            val idea = ReaderAccountStore.sendFeedback(db, "alice", "Alice", FeedbackInput("idea", "Bigger margins."), 300)
            ReaderAccountStore.replyFeedback(db, idea.id, "Added in the next update.", null, 400)
            chapter = null
            assertEquals(listOf("Your admin replied to your idea", "A reply waits for Chapter 9"), inbox().map { it.title })
            assertEquals("Added in the next update.", ReaderAccountStore.feedback(db).items.first { it.id == idea.id }.reply)
            assertTrue(ReaderAccountStore.inbox(db, "bob", 500) { it.toSet() }.items.isEmpty())
        }
    }

    @Test
    fun eachFinishIsKeptThroughUnmarkingAndStartingOver() {
        val store = store()
        store.dataSource.connection.use { db ->
            ReaderAccountStore.mark(db, "alice", "dune", BookMarksChange(finished = true), 100)
            ReaderAccountStore.mark(db, "alice", "dune", BookMarksChange(finished = true), 150)
            ReaderAccountStore.mark(db, "alice", "dune", BookMarksChange(finished = false), 200)
            ReaderAccountStore.mark(db, "alice", "dune", BookMarksChange(finished = true), 300)
            assertEquals(listOf("dune" to 100L, "dune" to 300L), ReaderAccountStore.finishes(db, "alice"))
            assertTrue(ReaderAccountStore.finishes(db, "bob").isEmpty())
        }
    }

    @Test
    fun marksAreTheReadersOwnAndFinishingTakesABookOffUpNext() {
        val store = store()
        store.dataSource.connection.use { db ->
            ReaderAccountStore.mark(db, "alice", "dune", BookMarksChange(next = true, hidden = true), 100)
            ReaderAccountStore.mark(db, "alice", "emma", BookMarksChange(next = true), 200)
            assertEquals(listOf("emma", "dune"), ReaderAccountStore.marked(db, "alice", "next"))
            assertTrue(ReaderAccountStore.marked(db, "bob", "next").isEmpty())

            val after = ReaderAccountStore.mark(db, "alice", "dune", BookMarksChange(finished = true), 300)
            assertTrue(after.finished && after.hidden && !after.next)
            ReaderAccountStore.startOver(db, "alice", "dune")
            assertTrue(!ReaderAccountStore.marks(db, "alice", "dune").finished)
            ReaderAccountStore.mark(db, "alice", "dune", BookMarksChange(hidden = false), 400)
            assertEquals(wordperch.server.library.BookMarks(), ReaderAccountStore.marks(db, "alice", "dune"))
            assertEquals("loved", ReaderAccountStore.mark(db, "alice", "dune", BookMarksChange(rating = "loved"), 500).rating)
            assertEquals(null, ReaderAccountStore.mark(db, "alice", "dune", BookMarksChange(rating = ""), 600).rating)
            kotlin.test.assertFailsWith<wordperch.server.library.ReaderFailure> { ReaderAccountStore.mark(db, "alice", "dune", BookMarksChange(rating = "meh"), 700) }
        }
    }
}
