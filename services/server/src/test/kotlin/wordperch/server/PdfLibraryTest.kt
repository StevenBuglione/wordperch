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
    }

    @Test fun aScannedPdfSaysItHasNoTextToRead() = scenario { library, provider ->
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val book = library.books(token).first()
        val scan = Files.readAllBytes(fixtures.resolve("scanned.pdf"))
        provider.file = scan
        assertEquals("pdf_without_text", assertFailsWith<ReaderFailure> { library.prepare(token, book) }.message)
    }
}
