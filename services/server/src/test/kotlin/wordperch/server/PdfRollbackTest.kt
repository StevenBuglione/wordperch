package wordperch.server

import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.library.ContentReceipt
import wordperch.plugin.api.library.ContentSink
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.testing.library.ContractIds
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugin.testing.library.InMemoryLibraryProvider
import wordperch.server.content.PdfLayout
import wordperch.server.content.PdfWords
import wordperch.server.content.ReadingResource
import wordperch.server.content.readingBlocks
import wordperch.server.install.Store
import wordperch.server.library.Library
import wordperch.server.library.NoteCarryOver
import wordperch.server.library.OfflineCopies
import wordperch.server.library.PDF_TEXT_VERSION
import wordperch.server.library.ReaderBookmarkInput
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ReaderNoteInput
import wordperch.server.library.ReaderNoteStore
import wordperch.server.library.ShelfAsk
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.reading.CheckpointRequest
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Rolling back from the Rust server to this one after it prepared a PDF as `wp-pdf-text-2` (#266). The Rust server
 * stores its reading of a PDF as an edition of its own beside this server's `wp-pdf-text-1`, with its own layout and
 * words files (`layout-2.json`, `words-<n>-2.json`), and carries the reader's notes and places to it as this server
 * carries them between editions. Coming back here must leave every note and place on this server's own text, never
 * lose one, and never put this server's layout or words on the other text.
 *
 * The Rust edition here is the recorded `-2` vector of `text.pdf` with a running header kept at the start of its
 * second chapter, so its offsets there differ from this server's: what a pdfium upgrade or a stripper difference
 * would do.
 */
class PdfRollbackTest {
    @get:Rule val directory = TemporaryFolder()

    private val root = Path.of(System.getProperty("wordperch.projectRoot"))
    private val pdf: ByteArray = Files.readAllBytes(root.resolve("tests/fixtures/pdf/text.pdf"))
    private val sha = MessageDigest.getInstance("SHA-256").digest(pdf).toHexString()
    private val rust = Json.parseToJsonElement(Files.readString(root.resolve("tests/fixtures/formats/pdf-2/pdf/text.pdf.json"))).jsonObject
    private val shifted = "pdf-pages-0002-0003"
    private val header = "The Tide Clock\n\n"

    private class Books(private val inner: LibraryProvider, private val file: ByteArray) : LibraryProvider by inner {
        override suspend fun content(link: ReaderLink, book: String, limit: Long, sink: ContentSink): ContentReceipt {
            sink.write(file, 0, file.size)
            return ContentReceipt(file.size.toLong(), MessageDigest.getInstance("SHA-256").digest(file).toHexString(), file.size.toLong())
        }
    }

    private class Scene(val library: Library, val store: Store, val staging: Path, val token: String, val book: String, val reader: String)

    private fun scenario(test: suspend Scene.() -> Unit) = runBlocking {
        val dir = directory.root.toPath()
        val store = Store(dir.resolve("db"), dir.resolve("assets"))
        val origin = "http://127.0.0.1:9"
        val source = store.transaction { installSource(it, 1, origin, ContractLibrary.INSTALL_ID) }
        val key = dir.resolve("fixture.tink")
        initializeKey(key)
        val staging = Files.createDirectories(dir.resolve("staging"))
        Library(store, source, URI(origin), readKey(key), true, staging, provider = Books(InMemoryLibraryProvider(ids = ContractIds.NUMBERS), pdf)).use { library ->
            val token = library.signIn(ContractLibrary.reader.secret, null)
            var books: List<String> = emptyList()
            for (attempt in 0 until 200) {
                val shelf = library.shelf(token, ShelfAsk(), null)
                if (shelf.syncing == null && shelf.books.size == 3 && shelf.nextCursor?.startsWith("live.") != true) { books = shelf.books.map { it.id }; break }
                delay(50)
            }
            Scene(library, store, staging, token, books.first(), library.readerId(token)).test()
        }
    }

    /** The Rust server's resources for the book: the `-2` vector's, with the running header in [shifted]. */
    private fun rustResources(): List<ReadingResource> = rust.getValue("resources").jsonArray.map { r ->
        val href = r.jsonObject.getValue("href").jsonPrimitive.content
        val text = (if (href == shifted) header else "") + r.jsonObject.getValue("text").jsonPrimitive.content
        ReadingResource(href, text, text.length, MessageDigest.getInstance("SHA-256").digest(text.encodeToByteArray()).toHexString())
    }

    private fun shift(href: String) = if (href == shifted) header.length else 0

    /** What the Rust server stores when it prepares the file as `wp-pdf-text-2`, and how it carries the reader there. */
    private fun Scene.rustPrepares(carry: Boolean = true): String {
        val edition = UUID.randomUUID().toString()
        val resources = rustResources()
        store.transaction { db ->
            db.prepareStatement("INSERT INTO reading_edition VALUES(?,?,?,?)").use {
                it.setString(1, edition); it.setString(2, book); it.setString(3, sha); it.setString(4, "wp-pdf-text-2"); it.executeUpdate()
            }
            db.prepareStatement("INSERT INTO reading_resource VALUES(?,?,?,?)").use { insert ->
                for (r in resources) { insert.setString(1, edition); insert.setString(2, r.href); insert.setString(3, r.text); insert.setString(4, r.textSha256); insert.addBatch() }
                insert.executeBatch()
            }
            db.prepareStatement("INSERT INTO reading_block VALUES(?,?,?,?,?,?,?)").use { insert ->
                for (b in readingBlocks(resources)) {
                    insert.setString(1, edition); insert.setString(2, b.id); insert.setString(3, b.href); insert.setInt(4, b.spineIndex)
                    insert.setInt(5, b.start); insert.setInt(6, b.end); insert.setString(7, b.sha256); insert.addBatch()
                }
                insert.executeBatch()
            }
            db.prepareStatement("INSERT INTO edition_metadata VALUES(?,?)").use {
                it.setString(1, edition); it.setString(2, rust.getValue("metadata").jsonPrimitive.content); it.executeUpdate()
            }
            if (carry) {
                NoteCarryOver.carryOver(db, reader, book, edition, 1)
                NoteCarryOver.carryPlaces(db, reader, book, edition)
            }
        }
        val pages = Files.createDirectories(staging.resolve("pages").resolve(sha))
        val layout = Json.decodeFromString<PdfLayout>(rust.getValue("layout").jsonPrimitive.content)
        Files.writeString(pages.resolve("layout-2.json"), Json.encodeToString(layout.copy(pages = layout.pages.map { it.copy(offset = it.offset + shift(it.href)) })))
        for ((page, json) in rust.getValue("words").jsonObject) {
            val words = Json.decodeFromString<PdfWords>(json.jsonPrimitive.content)
            val moved = words.copy(words = words.words.map { it.copy(start = it.start + shift(words.href), end = it.end + shift(words.href)) })
            Files.writeString(pages.resolve("words-$page-2.json"), Json.encodeToString(moved))
        }
        return edition
    }

    private fun Scene.text(edition: String, href: String): String = store.transaction { db ->
        db.prepareStatement("SELECT text FROM reading_resource WHERE edition_id=? AND href=?").use {
            it.setString(1, edition); it.setString(2, href); it.executeQuery().use { r -> check(r.next()); r.getString(1) }
        }
    }

    /** Every note of the reader's: (edition, href, start, end, quote, placement). */
    private fun Scene.notes(): List<List<Any?>> = store.transaction { db ->
        db.prepareStatement("SELECT edition_id, href, start_offset, end_offset, quote, placement FROM reader_note WHERE principal_id=? ORDER BY quote").use {
            it.setString(1, reader)
            it.executeQuery().use { r -> buildList { while (r.next()) add(listOf(r.getString(1), r.getString(2), r.getInt(3), r.getInt(4), r.getString(5), r.getString(6))) } }
        }
    }

    /** The rows and files of [edition] that only the Rust server writes. */
    private fun Scene.rustState(edition: String): List<Any> = store.transaction { db ->
        listOf("reading_resource", "reading_block", "edition_metadata").map { table ->
            db.prepareStatement("SELECT * FROM $table WHERE edition_id=? ORDER BY 2").use {
                it.setString(1, edition)
                it.executeQuery().use { r -> buildList { while (r.next()) add((1..r.metaData.columnCount).map { c -> r.getString(c) }) } }
            }
        }
    } + Files.list(staging.resolve("pages").resolve(sha)).use { s -> s.filter { it.fileName.toString().endsWith("-2.json") }.sorted().toList() }
        .map { it.fileName.toString() to Files.readString(it) }

    private suspend fun Scene.note(edition: String, href: String, quote: String) {
        val start = text(edition, href).indexOf(quote).also { check(it >= 0) }
        store.transaction { db -> ReaderNoteStore.insert(db, reader, book, edition, ReaderNoteInput(href, start, start + quote.length, quote), 1) }
    }

    private suspend fun Scene.place(edition: String, href: String, words: String, expected: Int) {
        val offset = text(edition, href).indexOf(words).also { check(it >= 0) }
        library.writeCheckpoint(token, edition, reader, "op-$edition-$expected", expected, CheckpointRequest(href, offset))
    }

    /** Every note sits on its own quote in the text of [edition], in place, and none is lost. */
    private fun Scene.assertNotesInPlace(edition: String, count: Int) {
        val notes = notes()
        assertEquals(count, notes.size, "no note is lost")
        for (note in notes) {
            val quote = note[4] as String
            assertEquals(edition, note[0], "$quote is on $edition")
            assertNull(note[5], "$quote is in place")
            assertEquals(quote, text(edition, note[1] as String).substring(note[2] as Int, note[3] as Int))
        }
    }

    /**
     * Every version of this server: the reader read here, then on the Rust server's `-2` edition, then here again.
     * Their notes, bookmark and place are on this server's `-1` text again, on the same words; the `-2` edition and its
     * files are as the Rust server left them. The Rust server writes the reader's place on `-2` through to `-1` while
     * a `-1` edition of the file exists (its storage rule for rollbacks), so the place is the newest one.
     */
    @Test fun rollingBackKeepsEveryNoteAndPlaceOnThisServersText() = scenario {
        val first = library.prepare(token, book)
        assertEquals(PDF_TEXT_VERSION, first.textVersion)
        val one = first.editionId
        note(one, shifted, "Mara wound the tide clock")
        note(one, shifted, "the whole town set its day by them.\n\nNobody remembered")
        library.addBookmark(token, book, ReaderBookmarkInput(shifted, text(one, shifted).indexOf("In winter"), "In winter"))
        place(one, shifted, "Nobody remembered", 0)

        val two = rustPrepares()
        assertNotesInPlace(two, 2)
        // Reading on in the Rust server: a note and a newer place, written through to -1 as the Rust server does.
        note(two, shifted, "the silence of the tower")
        val farther = text(two, shifted).indexOf("In winter the clock ran slow")
        place(two, shifted, "In winter the clock ran slow", library.readCheckpoint(token, two)!!.revision)
        val (href, offset) = wordperch.reader.EditionMap.place(text(two, shifted), mapOf(shifted to text(one, shifted)), shifted, farther)!!
        store.transaction { db ->
            db.prepareStatement("""
                UPDATE reading_checkpoint SET href=?, utf16_offset=?, revision=revision+1, saved_at=CAST(strftime('%s','now') AS INTEGER)
                WHERE principal_id=? AND edition_id=?
            """).use {
                it.setString(1, href); it.setInt(2, offset); it.setString(3, reader); it.setString(4, one); it.executeUpdate()
            }
        }
        val untouched = rustState(two)

        // Back to this server: opening the book gives its own edition, with everything on its text.
        val again = library.prepare(token, book)
        assertEquals(one, again.editionId)
        assertEquals(PDF_TEXT_VERSION, again.textVersion)
        assertNotesInPlace(one, 3)
        assertEquals(text(one, shifted).indexOf("In winter the clock ran slow"), library.readCheckpoint(token, one)!!.offset)
        assertEquals(listOf(text(one, shifted).indexOf("In winter")), library.bookmarks(token, book).bookmarks.map { it.offset })
        assertEquals(untouched, rustState(two), "the -2 edition and its files are the Rust server's")
        // This server's pages and words are its own text's.
        val words = library.pdfWords(token, one, 2)
        assertEquals("The Keeper", text(one, shifted).substring(words.words[0].start, words.words[1].end))
        assertEquals(0, library.pdfLayout(token, one).pages[1].offset)
    }

    /** This build refuses its own pages and words for a `-2` edition, and never picks one over its own. */
    @Test fun thisServerNeverPutsItsPagesOnPdfText2() = scenario {
        val one = library.prepare(token, book).editionId
        place(one, shifted, "Nobody remembered", 0)
        val two = rustPrepares()
        place(two, shifted, "In winter", library.readCheckpoint(token, two)!!.revision)
        for (refused in listOf<suspend () -> Unit>(
            { library.pdfLayout(token, two) }, { library.pdfWords(token, two, 2) },
            { library.pdfPage(token, two, 2, 480, null) }, { library.markup(token, two, shifted) },
        )) assertEquals("edition_requires_prepare", assertFailsWith<ReaderFailure> { refused() }.message)
        // A note or bookmark made here goes on this server's edition, and so does the copy kept for reading offline.
        library.addNote(token, book, ReaderNoteInput(shifted, 0, 10, "The Keeper"))
        assertEquals(listOf(one), notes().map { it[0] })
        store.transaction { db ->
            assertEquals(one, wordperch.server.display.loadEditionSummaries(db, reader, listOf(book)).getValue(book).editionId)
            assertEquals(one, OfflineCopies.copy(db, book, staging.resolve("originals"))?.first)
        }
    }

    /**
     * The place the reader reached on the other text version of the same file comes back when it is newer, word for
     * word; and going forward again, the Rust server (which carries as this server does) finds the newer `-1` place.
     */
    @Test fun aNewerPlaceOnTheOtherTextVersionComesBack() = scenario {
        val one = library.prepare(token, book).editionId
        place(one, shifted, "Nobody remembered", 0)
        val two = rustPrepares()
        place(two, shifted, "In winter the clock ran slow", library.readCheckpoint(token, two)!!.revision)
        store.transaction { db ->
            db.prepareStatement("UPDATE reading_checkpoint SET saved_at=saved_at+10 WHERE principal_id=? AND edition_id=?").use {
                it.setString(1, reader); it.setString(2, two); it.executeUpdate()
            }
        }
        val before = library.readCheckpoint(token, one)!!.revision
        library.prepare(token, book)
        val back = library.readCheckpoint(token, one)!!
        assertEquals(text(one, shifted).indexOf("In winter the clock ran slow"), back.offset)
        assertTrue(back.revision > before, "a device holding the old place is told it changed")

        val storm = "pdf-pages-0004-0004"
        place(one, storm, "She stayed with the clock", back.revision)
        store.transaction { db ->
            db.prepareStatement("UPDATE reading_checkpoint SET saved_at=saved_at+20 WHERE principal_id=? AND edition_id=?").use {
                it.setString(1, reader); it.setString(2, one); it.executeUpdate()
            }
            NoteCarryOver.carryPlaces(db, reader, book, two)
        }
        val forward = library.readCheckpoint(token, two)!!
        assertEquals(storm to text(two, storm).indexOf("She stayed with the clock"), forward.href to forward.offset)
        assertContentEquals(pdf, Files.readAllBytes(staging.resolve("originals").resolve("$sha.epub")))
    }

    /**
     * A book the Rust server prepared before this server ever did (a fresh install behind the front door, then a
     * rollback): there is no `-1` edition to write the place through to, so this server makes its own when the book is
     * opened, newer than the Rust one, and carries every note and the place to it on the same words. Its pages and
     * words are its own; the `-2` edition and its files stay as the Rust server left them.
     */
    @Test fun aBookTheRustServerPreparedFirstRollsBackToThisServersText() = scenario {
        Files.createDirectories(staging.resolve("originals"))
        Files.write(staging.resolve("originals").resolve("$sha.epub"), pdf)
        val two = rustPrepares(carry = false)
        note(two, shifted, "Mara wound the tide clock")
        place(two, shifted, "In winter the clock ran slow", 0)
        val untouched = rustState(two)

        val back = library.prepare(token, book)
        assertEquals(PDF_TEXT_VERSION, back.textVersion)
        val one = back.editionId
        assertTrue(one != two)
        assertNotesInPlace(one, 1)
        assertEquals(text(one, shifted).indexOf("In winter the clock ran slow"), library.readCheckpoint(token, one)!!.offset)
        assertEquals(untouched, rustState(two))
        store.transaction { db ->
            // Newest by row, so a build without the guard lists this server's edition too.
            db.prepareStatement("SELECT id FROM reading_edition WHERE series_id=? ORDER BY rowid DESC LIMIT 1").use {
                it.setString(1, book); it.executeQuery().use { r -> r.next(); assertEquals(one, r.getString(1)) }
            }
        }
        assertEquals(0, library.pdfLayout(token, one).pages[1].offset)
    }
}
