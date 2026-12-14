package wordperch.server

import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.library.ContentReceipt
import wordperch.plugin.api.library.ContentSink
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.testing.library.ContractIds
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugin.testing.library.InMemoryLibraryProvider
import wordperch.server.library.PDF_TEXT_VERSION
import wordperch.server.install.Store
import wordperch.server.library.Library
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ShelfAsk
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** A PDF from the library is prepared into the same reading model as an EPUB, and its original stays for download (#124). */
class PdfLibraryTest {
    @get:Rule val directory = TemporaryFolder()

    private val fixtures = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/pdf")

    /** The synthetic library, except that every book's file is [file] once it is set. */
    private class PdfBooks(private val inner: LibraryProvider, var file: ByteArray? = null) : LibraryProvider by inner {
        override suspend fun content(link: ReaderLink, book: String, limit: Long, sink: ContentSink): ContentReceipt {
            val bytes = file ?: return inner.content(link, book, limit, sink)
            sink.write(bytes, 0, bytes.size)
            return ContentReceipt(bytes.size.toLong(), MessageDigest.getInstance("SHA-256").digest(bytes).toHexString(), bytes.size.toLong())
        }
    }

    private fun scenario(test: suspend (Library, PdfBooks) -> Unit) = runBlocking {
        val root = directory.root.toPath()
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val origin = "http://127.0.0.1:9"
        val source = store.transaction { installSource(it, 1, origin, ContractLibrary.INSTALL_ID) }
        val key = root.resolve("fixture.tink")
        initializeKey(key)
        val provider = PdfBooks(InMemoryLibraryProvider(ids = ContractIds.NUMBERS))
        Library(store, source, URI(origin), readKey(key), true, Files.createDirectories(root.resolve("staging")), provider = provider)
            .use { test(it, provider) }
    }

    private suspend fun Library.books(token: String): List<String> {
        repeat(200) {
            val shelf = shelf(token, ShelfAsk(), null)
            if (shelf.syncing == null && shelf.books.size == 3 && shelf.nextCursor?.startsWith("live.") != true) return shelf.books.map { it.id }
            delay(50)
        }
        error("The catalog didn't finish reading the library.")
    }

    @Test fun aTextPdfIsPreparedIntoChaptersWithHeadingsAndItsOriginalStaysAPdf() = scenario { library, provider ->
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val book = library.books(token).first()
        val pdf = Files.readAllBytes(fixtures.resolve("text.pdf"))
        provider.file = pdf

        val copy = library.prepare(token, book)
        assertEquals(PDF_TEXT_VERSION, copy.textVersion)
        assertEquals(MessageDigest.getInstance("SHA-256").digest(pdf).toHexString(), copy.sourceSha256)

        val manifest = library.manifest(token, copy.editionId)
        assertEquals(listOf("pdf-pages-0001-0001", "pdf-pages-0002-0003", "pdf-pages-0004-0004"), manifest.blocks.map { it.href }.distinct())
        val heading = library.markup(token, copy.editionId, "pdf-pages-0002-0003").marks.single()
        assertEquals("heading", heading.kind)

        val original = library.original(token, copy.editionId)
        assertTrue(original.pdf)
        assertContentEquals(pdf, Files.readAllBytes(original.path))
        assertEquals("The Tide Clock.pdf", original.fileName)
        // A phone's browser downloads it once with a ticket instead of the app's sign-in.
        val ticket = library.originalTicket(token, copy.editionId)
        assertEquals("sign_in_required", assertFailsWith<ReaderFailure> { library.originalByTicket(ticket, "another") }.message)
        val again = library.originalTicket(token, copy.editionId)
        assertContentEquals(pdf, Files.readAllBytes(library.originalByTicket(again, copy.editionId).path))
        assertEquals("sign_in_required", assertFailsWith<ReaderFailure> { library.originalByTicket(again, copy.editionId) }.message)
        assertEquals("sign_in_required", assertFailsWith<ReaderFailure> { library.originalTicket("nobody", copy.editionId) }.message)

        // The same book in its original layout: a text PDF offers both.
        assertEquals("pdf", copy.layout)
        val layout = library.pdfLayout(token, copy.editionId)
        assertEquals(4, layout.pages.size)
        val page = library.pdfPage(token, copy.editionId, 2, 1080, null)
        assertEquals("image/png", page.type)
        assertEquals(1080, javax.imageio.ImageIO.read(page.bytes!!.inputStream()).width)
        // Drawn once and kept: the second time is the same bytes, and a reader holding the tag gets none.
        assertContentEquals(page.bytes, library.pdfPage(token, copy.editionId, 2, 1080, null).bytes)
        assertEquals(null, library.pdfPage(token, copy.editionId, 2, 1080, page.tag).bytes)
        assertTrue(page.tag != library.pdfPage(token, copy.editionId, 2, 720, page.tag).tag)
        assertEquals("invalid_page_request", assertFailsWith<ReaderFailure> { library.pdfPage(token, copy.editionId, 2, 1000, null) }.message)
        assertEquals("page_not_found", assertFailsWith<ReaderFailure> { library.pdfPage(token, copy.editionId, 5, 1080, null) }.message)
        assertEquals("sign_in_required", assertFailsWith<ReaderFailure> { library.pdfPage("nobody", copy.editionId, 1, 1080, null) }.message)
        // Words on a page are found in the chapter's own text, so a highlight made on the page is a text highlight.
        val words = library.pdfWords(token, copy.editionId, 2)
        val chapter = wordperch.server.content.Pdf.read(fixtures.resolve("text.pdf")).publication.resources.first { it.href == words.href }.text
        assertEquals("The Keeper", chapter.substring(words.words[0].start, words.words[1].end))
        // The chapter's other page was found with it and kept, and reads back the same.
        assertEquals(library.pdfWords(token, copy.editionId, 3), library.pdfWords(token, copy.editionId, 3))
        assertEquals(layout.pages[2].offset, library.pdfWords(token, copy.editionId, 3).words.first().start)
        assertEquals("page_not_found", assertFailsWith<ReaderFailure> { library.pdfWords(token, copy.editionId, 5) }.message)
        // A bookmark on a text PDF still marks a place in its text.
        assertEquals("invalid_bookmark", assertFailsWith<ReaderFailure> {
            library.addBookmark(token, book, wordperch.server.library.ReaderBookmarkInput(words.href, chapter.length + 1, "Past the end"))
        }.message)
    }

    @Test fun aScannedPdfOpensPageByPageInItsOriginalLayout() = scenario { library, provider ->
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val book = library.books(token).first()
        provider.file = Files.readAllBytes(fixtures.resolve("scanned.pdf"))
        val copy = library.prepare(token, book)
        assertEquals("pdf-scan", copy.layout)
        assertEquals(listOf("pdf-page-0001", "pdf-page-0002"), library.manifest(token, copy.editionId).blocks.map { it.href }.distinct())
        val layout = library.pdfLayout(token, copy.editionId)
        assertEquals(false, layout.text)
        assertEquals("image/jpeg", library.pdfPage(token, copy.editionId, 1, 480, null).type)
        // A scan has no words to choose; its bookmarks are a page and how far down it.
        assertEquals(wordperch.server.content.PdfWords("pdf-page-0002", emptyList()), library.pdfWords(token, copy.editionId, 2))
        val mark = library.addBookmark(token, book, wordperch.server.library.ReaderBookmarkInput("pdf-page-0002", 4_500, "Page 2"))
        assertEquals("pdf-page-0002" to 4_500, mark.href to mark.offset)
        assertEquals(listOf(mark.id), library.bookmarks(token, book).bookmarks.map { it.id })
        assertEquals("invalid_bookmark", assertFailsWith<ReaderFailure> {
            library.addBookmark(token, book, wordperch.server.library.ReaderBookmarkInput("pdf-page-0002", 10_001, "Page 2"))
        }.message)
    }

    @Test fun anEpubHasNoPages() = scenario { library, _ ->
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val copy = library.prepare(token, library.books(token).first())
        assertEquals(null, copy.layout)
        assertEquals("not_a_pdf", assertFailsWith<ReaderFailure> { library.pdfLayout(token, copy.editionId) }.message)
    }
}
