package wordperch.server

import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.install.*
import wordperch.server.library.*
import wordperch.server.reading.*
import java.io.ByteArrayInputStream
import java.util.zip.ZipInputStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class ReaderArchiveTest {
    @get:Rule val folder = TemporaryFolder()

    private val first = "Edda stood at the window and counted the boats that had not yet left the harbour."
    private val second = "There had been a letter the night before, folded twice and sealed with wax."

    @Test
    fun anExportPutsBackNotesBookmarksPlacesAndMarksOnceAndFindsMovedPassages() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                for (who in listOf("ada", "bea")) it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('$who','${source.id}',${if (who == "ada") 1 else 2},'$who',X'00',1)")
                it.addBook("book", "${source.id}", 1)
                it.execute("INSERT INTO reading_edition VALUES('old','book','sha-old','text-v1')")
                it.execute("INSERT INTO reading_edition VALUES('new','book','sha-new','text-v1')")
            }
            fun resource(edition: String, href: String, text: String) =
                db.prepareStatement("INSERT INTO reading_resource VALUES(?,?,?,'h')").use { it.setString(1, edition); it.setString(2, href); it.setString(3, text); it.executeUpdate() }
            resource("old", "c1.xhtml", "$first $second")
            // The new file adds a preface, so every passage moves on.
            resource("new", "c1.xhtml", "A note on this edition. $first $second")
            val start = first.length + 1
            ReaderNoteStore.insert(db, "ada", "book", "old", ReaderNoteInput("c1.xhtml", start, start + second.length, second, "Who wrote it? #letter", 1), 100)
            db.createStatement().use {
                it.execute("INSERT INTO reader_bookmark VALUES('bm','ada','book','old','c1.xhtml',0,'${first.take(40)}',1,120)")
                it.execute("INSERT INTO reader_book_mark VALUES('ada','book','next',130)")
                it.execute("INSERT INTO reader_book_rating VALUES('ada','book','loved',140)")
            }
            saveCheckpoint(db, "ada", "old", "op-1", 0, CheckpointRequest("c1.xhtml", start))
        }
        val archive = store.dataSource.connection.use { db -> ReaderArchiveStore.archive(db, "ada", 1_000) }
        assertEquals(listOf("letter"), archive.notes.single().tags)
        assertEquals("sha-old", archive.notes.single().anchor.editionSha256)
        val text = ReaderArchiveStore.json.encodeToString(ReaderArchive.serializer(), archive)

        // Bea restores Ada's archive onto the same file: everything lands where it was, once.
        store.transaction { db ->
            val report = ReaderArchiveStore.restore(db, "bea", ReaderArchiveStore.parse(text), setOf("book"), mapOf("book" to ("old" to "sha-old")), 2_000)
            assertEquals(listOf(1, 1, 1, 1, 1), listOf(report.notes, report.bookmarks, report.places, report.marks, report.ratings))
            val note = ReaderNoteStore.forBook(db, "bea", "book").single()
            assertEquals(first.length + 1, note.start)
            assertTrue(note.id != archive.notes.single().id, "an ID that is someone else's note is not taken")
        }
        // Ada restores her own archive onto the new file: her note is already here; a fresh reader's lands on the moved passage.
        store.transaction { db ->
            val again = ReaderArchiveStore.restore(db, "ada", ReaderArchiveStore.parse(text), setOf("book"), mapOf("book" to ("new" to "sha-new")), 2_000)
            assertEquals(0, again.notes)
            assertTrue(again.alreadyHere >= 3)
        }
        store.transaction { db ->
            db.createStatement().use { it.execute("DELETE FROM reader_note WHERE principal_id='bea'"); it.execute("DELETE FROM reader_bookmark WHERE principal_id='bea'") }
            val moved = ReaderArchiveStore.restore(db, "bea", ReaderArchiveStore.parse(text), setOf("book"), mapOf("book" to ("new" to "sha-new")), 2_000)
            assertEquals(1, moved.notes)
            val note = ReaderNoteStore.forBook(db, "bea", "book").single()
            assertEquals("A note on this edition. ".length + first.length + 1, note.start)
            assertEquals(second, evidenceText(db, "new", "c1.xhtml").substring(note.start, note.end))
            // A book the reader can't open here is named, not guessed at.
            val elsewhere = ReaderArchiveStore.restore(db, "bea", ReaderArchiveStore.parse(text), emptySet(), emptyMap(), 2_000)
            assertEquals(listOf("A book no longer on the server"), elsewhere.missingBooks)
        }
        assertFailsWith<ReaderFailure> { ReaderArchiveStore.parse("""{"format":"something-else","version":1}""") }
        assertFailsWith<ReaderFailure> { ReaderArchiveStore.parse("not json") }

        // The export ZIP carries the archive and a Goodreads file.
        val zip = store.dataSource.connection.use { db -> ReaderAccountStore.export(db, "ada", "Ada", 3_000).bytes }
        val names = ZipInputStream(ByteArrayInputStream(zip)).use { z -> generateSequence { z.nextEntry }.map { it.name }.toList() }
        assertTrue("wordperch.json" in names && "goodreads.csv" in names, names.toString())
    }

    @Test
    fun completedChaptersGoOutInTheExportAndComeBackOnImportOnce() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                for (who in listOf("ada", "bea")) it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('$who','${source.id}',${if (who == "ada") 1 else 2},'$who',X'00',1)")
                it.addBook("book", "${source.id}", 1)
                it.execute("INSERT INTO reading_edition VALUES('old','book','sha-old','text-v1')")
                it.execute("INSERT INTO reading_edition VALUES('new','book','sha-new','text-v1')")
            }
            fun resource(edition: String, href: String, text: String) =
                db.prepareStatement("INSERT INTO reading_resource VALUES(?,?,?,'h')").use { it.setString(1, edition); it.setString(2, href); it.setString(3, text); it.executeUpdate() }
            resource("old", "c1.xhtml", first); resource("old", "c2.xhtml", second)
            // The new copy has the first chapter's file but not the second's.
            resource("new", "c1.xhtml", first)
            db.createStatement().use {
                it.execute("INSERT INTO reader_chapter_completion VALUES('ada','old','c1.xhtml',500,'page')")
                it.execute("INSERT INTO reader_chapter_completion VALUES('ada','old','c2.xhtml',600,'listen')")
            }
        }
        val archive = store.dataSource.connection.use { db -> ReaderArchiveStore.archive(db, "ada", 1_000) }
        assertEquals(listOf("c1.xhtml" to "page", "c2.xhtml" to "listen"), archive.chapters.map { it.href to it.mode })
        assertEquals("sha-old", archive.chapters.first().editionSha256)
        val text = ReaderArchiveStore.json.encodeToString(ReaderArchive.serializer(), archive)
        // An archive from before completed chapters still reads, with none.
        assertEquals(emptyList(), ReaderArchiveStore.parse("""{"format":"wordperch-reader-archive","version":1}""").chapters)

        store.transaction { db ->
            val report = ReaderArchiveStore.restore(db, "bea", ReaderArchiveStore.parse(text), setOf("book"), mapOf("book" to ("old" to "sha-old")), 2_000)
            assertEquals(2, report.chapters)
            val kept = db.prepareStatement("SELECT href, completed_at, mode FROM reader_chapter_completion WHERE principal_id='bea' ORDER BY href").use {
                it.executeQuery().use { r -> buildList { while (r.next()) add(Triple(r.getString(1), r.getLong(2), r.getString(3))) } }
            }
            assertEquals(listOf(Triple("c1.xhtml", 500L, "page"), Triple("c2.xhtml", 600L, "listen")), kept, "each keeps its time and how")
            val again = ReaderArchiveStore.restore(db, "bea", ReaderArchiveStore.parse(text), setOf("book"), mapOf("book" to ("old" to "sha-old")), 2_000)
            assertEquals(0, again.chapters)
            assertTrue(again.alreadyHere >= 2, "a chapter already completed is left as it was")
            // Onto a newer copy, only the chapter whose file it still has comes back.
            db.createStatement().use { it.execute("DELETE FROM reader_chapter_completion WHERE principal_id='bea'") }
            val newer = ReaderArchiveStore.restore(db, "bea", ReaderArchiveStore.parse(text), setOf("book"), mapOf("book" to ("new" to "sha-new")), 2_000)
            assertEquals(1, newer.chapters)
        }

        // The export ZIP lists them for people too.
        val zip = store.dataSource.connection.use { db -> ReaderAccountStore.export(db, "ada", "Ada", 3_000).bytes }
        val files = ZipInputStream(ByteArrayInputStream(zip)).use { z ->
            generateSequence { z.nextEntry }.associate { it.name to z.readBytes().decodeToString() }
        }
        val csv = files.getValue("chapters.csv").lines().filter { it.isNotBlank() }
        assertEquals("book,chapter_file,completed,how", csv.first())
        assertEquals(listOf("Complete chapter", "Listen"), csv.drop(1).map { it.substringAfterLast(',') })
        assertTrue("\"c2.xhtml\"" in csv[2], csv.toString())
    }
}
