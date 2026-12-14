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
import wordperch.server.library.EPUB_TEXT_VERSION
import wordperch.server.content.Ebooks
import wordperch.server.content.Epub
import wordperch.server.content.FB2_TEXT_VERSION
import wordperch.server.content.KEPUB_TEXT_VERSION
import wordperch.server.content.Kepub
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
import java.util.zip.ZipFile
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** KEPUB and FB2 read through the EPUB made from them, and Kindle books refused clearly (#126). */
class EbooksTest {
    @get:Rule val directory = TemporaryFolder()
    private val fixtures = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/ebooks")
    private fun fixture(name: String): Path = fixtures.resolve(name)

    private fun converted(name: String, format: Ebooks.Format): Path =
        directory.root.toPath().resolve("converted-$name.epub").also { Ebooks.convert(fixture(name), format, it) }

    @Test fun eachFormatIsToldByItsBytes() {
        assertNull(Ebooks.format(fixture("orchard.epub")))
        assertEquals(Ebooks.Format.KEPUB, Ebooks.format(fixture("orchard.kepub.epub")))
        assertEquals(Ebooks.Format.FB2, Ebooks.format(fixture("lighthouse.fb2")))
        assertEquals(Ebooks.Format.FB2_ZIP, Ebooks.format(fixture("lighthouse.fb2.zip")))
        assertEquals("unsupported_kindle_book", assertFailsWith<ReaderFailure> { Ebooks.format(fixture("plain.azw3")) }.message)
        assertEquals("unsupported_ebook_drm", assertFailsWith<ReaderFailure> { Ebooks.format(fixture("locked.azw3")) }.message)
        assertEquals("invalid_fb2", assertFailsWith<ReaderFailure> { converted("broken.fb2", Ebooks.Format.FB2) }.message)
    }

    @Test fun aKepubReadsExactlyAsTheSameBooksPlainEpub() {
        val plain = Epub.readPublication(fixture("orchard.epub"))
        val kepub = converted("orchard.kepub.epub", Ebooks.Format.KEPUB)
        val clean = Epub.readPublication(kepub)
        // The same chapters and the same text, so every position in one is the same place in the other.
        assertEquals(plain.resources.map { it.href to it.text }, clean.resources.map { it.href to it.text })
        assertEquals(plain.metadata, clean.metadata)
        for (r in plain.resources) assertEquals(Epub.markup(fixture("orchard.epub"), r.href), Epub.markup(kepub, r.href), r.href)
        assertNotNull(Epub.image(kepub, "OEBPS/images/well.png"))
        // Nothing of the Kobo's is left in the chapters, and the rest of each file is as it was.
        ZipFile(kepub.toFile()).use { zip ->
            val chapter = zip.getInputStream(zip.getEntry("OEBPS/text/chapter-2.xhtml")).readBytes().decodeToString()
            assertTrue("koboSpan" !in chapter && "book-columns" !in chapter && "book-inner" !in chapter, chapter)
            assertTrue("<sup><a epub:type=\"noteref\" href=\"notes.xhtml#n1\">1</a></sup>" in chapter, chapter)
            assertEquals("mimetype", zip.entries().nextElement().name)
        }
    }

    @Test fun unwrappingTakesOnlyTheKobosOwnMarkup() {
        val html = """<div id="book-columns"><div id="book-inner"><p><span class="koboSpan" id="kobo.1.1">One <span class="x">two</span> three.</span></p>""" +
            """<!-- <span class="koboSpan"> --><div class="keep"><span>four</span></div></div></div>"""
        assertEquals("""<p>One <span class="x">two</span> three.</p><!-- <span class="koboSpan"> --><div class="keep"><span>four</span></div>""", Kepub.unwrap(html))
    }

    @Test fun anFb2BecomesChaptersWithHeadingsNotesAndPictures() {
        val epub = converted("lighthouse.fb2", Ebooks.Format.FB2)
        val book = Epub.readPublication(epub)
        assertEquals("The Lighthouse Keeper's Year", book.metadata.title)
        assertEquals(listOf("Ilse K. Varga", "Fixture"), book.metadata.creators)
        assertEquals(listOf("en"), book.metadata.languages)
        assertEquals("WordPerch Fixtures", book.metadata.publisher)
        // One chapter for each top-level section, then the notes.
        assertEquals(listOf("text/chapter-001.xhtml", "text/chapter-002.xhtml", "text/notes.xhtml"), book.resources.map { it.href })
        val winter = book.resources[0].text
        assertTrue(winter.startsWith("The Lighthouse Keeper's Year\n\nEvery light is a promise to someone you will never meet.\n\nA keeper's saying\n\nWinter\n\n"), winter)
        assertTrue("The storm\n\nOn the longest night" in winter, winter)
        val spring = book.resources[1].text
        // The declared encoding is read: the Cyrillic word survives windows-1251.
        assertTrue("«свет»" in spring, spring)
        assertTrue("One for the morning,\n\ntwo for the tide," in spring, spring)
        assertTrue("Month · Ships\n\nMarch · 12" in spring, spring)

        val marks = Epub.markup(epub, "text/chapter-001.xhtml")
        val heading = { text: String -> marks.single { it.kind == "heading" && winter.substring(it.start, it.end) == text }.level }
        assertEquals(1, heading("The Lighthouse Keeper's Year"))
        assertEquals(2, heading("Winter"))
        assertEquals(3, heading("The storm"))
        assertEquals("four", marks.single { it.kind == "em" }.let { winter.substring(it.start, it.end) })
        assertEquals("wet paper", marks.single { it.kind == "strong" }.let { winter.substring(it.start, it.end) })
        assertEquals("1 Oil lamps were replaced by electric ones much later.", marks.single { it.kind == "note" }.note)
        assertTrue(marks.any { it.kind == "epigraph" })
        val lamp = marks.single { it.kind == "figure" }.image!!
        val (bytes, type) = Epub.image(epub, lamp)!!
        assertEquals("image/png", type)
        assertContentEquals(byteArrayOf(0x89.toByte(), 'P'.code.toByte(), 'N'.code.toByte(), 'G'.code.toByte()), bytes.copyOf(4))
        // The cover is kept as the book's cover image.
        ZipFile(epub.toFile()).use { zip ->
            val opf = zip.getInputStream(zip.getEntry("OEBPS/content.opf")).readBytes().decodeToString()
            assertTrue(Regex("""href="images/image-\d+-coverpng\.png" media-type="image/png" properties="cover-image"""").containsMatchIn(opf), opf)
        }
    }

    @Test fun smartShelvesCountKepubAndFb2AsEpub() {
        // Smart shelves (#135) filter by format: a KEPUB or FB2 reads as an EPUB, and isn't a comic.
        assertEquals("epub", wordperch.server.library.formatOf(listOf(".kepub")))
        assertEquals("epub", wordperch.server.library.formatOf(listOf(".FB2")))
        assertEquals("comic", wordperch.server.library.formatOf(listOf(".cbz")))
        assertEquals(null, wordperch.server.library.formatOf(listOf(".azw3")))
    }

    @Test fun conversionGivesTheSameBytesEveryTime() {
        for ((name, format) in listOf("orchard.kepub.epub" to Ebooks.Format.KEPUB, "lighthouse.fb2" to Ebooks.Format.FB2)) {
            val a = Files.readAllBytes(converted(name, format))
            val b = Files.readAllBytes(directory.root.toPath().resolve("again.epub").also { Ebooks.convert(fixture(name), format, it) })
            assertContentEquals(a, b, name)
        }
        // An FB2 in a zip makes the same book as the FB2 itself.
        assertContentEquals(Files.readAllBytes(converted("lighthouse.fb2", Ebooks.Format.FB2)),
            Files.readAllBytes(converted("lighthouse.fb2.zip", Ebooks.Format.FB2_ZIP)))
    }

    /** The synthetic library, with each book's file chosen by the test. */
    private class Books(private val inner: LibraryProvider, val files: MutableMap<String, ByteArray> = mutableMapOf()) : LibraryProvider by inner {
        override suspend fun content(link: ReaderLink, book: String, limit: Long, sink: ContentSink): ContentReceipt {
            val bytes = files.values.firstOrNull() ?: return inner.content(link, book, limit, sink)
            sink.write(bytes, 0, bytes.size)
            return ContentReceipt(bytes.size.toLong(), MessageDigest.getInstance("SHA-256").digest(bytes).toHexString(), bytes.size.toLong())
        }
    }

    private fun scenario(test: suspend (Library, Books, Path, Store) -> Unit) = runBlocking {
        val root = directory.root.toPath()
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val origin = "http://127.0.0.1:9"
        val source = store.transaction { installSource(it, 1, origin, ContractLibrary.INSTALL_ID) }
        val key = root.resolve("fixture.tink")
        initializeKey(key)
        val provider = Books(InMemoryLibraryProvider(ids = ContractIds.NUMBERS))
        val staging = Files.createDirectories(root.resolve("staging"))
        Library(store, source, URI(origin), readKey(key), true, staging, provider = provider).use { test(it, provider, staging, store) }
    }

    private suspend fun Library.firstBook(token: String): String {
        repeat(200) {
            val shelf = shelf(token, ShelfAsk(), null)
            if (shelf.syncing == null && shelf.books.size == 3 && shelf.nextCursor?.startsWith("live.") != true) return shelf.books.first().id
            delay(50)
        }
        error("The catalog didn't finish reading the library.")
    }

    @Test fun eachFormatIsPreparedThroughItsEpubAndDownloadsAsItCame() = scenario { library, provider, staging, store ->
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val book = library.firstBook(token)
        var revisions = 0
        suspend fun prepare(name: String) = run {
            provider.files.clear(); provider.files["only"] = Files.readAllBytes(fixture(name))
            // Each file is a new one in the library, as when Kavita finds it: the copy prepared before isn't reused (#77).
            store.transaction { db -> db.prepareStatement("UPDATE catalog_series SET changed_at=?").use { it.setString(1, "2027-01-01T00:00:${++revisions}"); it.executeUpdate() } }
            library.prepare(token, book)
        }
        suspend fun texts(edition: String) = library.manifest(token, edition).blocks.map { library.block(token, edition, it.id).text }

        val plain = prepare("orchard.epub")
        val kepub = prepare("orchard.kepub.epub")
        assertEquals(KEPUB_TEXT_VERSION, kepub.textVersion)
        // Opened again within the hour, the same copy is the book, read as a KEPUB still (#77).
        library.prepare(token, book).let { assertEquals(kepub.editionId, it.editionId); assertEquals(KEPUB_TEXT_VERSION, it.textVersion) }
        // The KEPUB's reading text is the plain EPUB's, block for block.
        assertEquals(texts(plain.editionId), texts(kepub.editionId))
        assertEquals(library.markup(token, plain.editionId, "text/chapter-2.xhtml"), library.markup(token, kepub.editionId, "text/chapter-2.xhtml"))
        assertEquals("image/png", library.image(token, kepub.editionId, "OEBPS/images/well.png").second)
        library.original(token, kepub.editionId).let { assertTrue(it.fileName.endsWith(".kepub.epub"), it.fileName); assertEquals(Ebooks.Format.KEPUB, it.ebook) }

        val fb2 = prepare("lighthouse.fb2")
        assertEquals(FB2_TEXT_VERSION, fb2.textVersion)
        val before = texts(fb2.editionId)
        assertTrue(before.any { "four hours" in it })
        val original = library.original(token, fb2.editionId)
        assertTrue(original.fileName.endsWith(".fb2"), original.fileName)
        assertEquals("application/x-fictionbook+xml", original.contentType)
        // The original kept is the FB2 itself, byte for byte.
        assertContentEquals(Files.readAllBytes(fixture("lighthouse.fb2")), Files.readAllBytes(original.path))

        // The converted copy is a cache: gone, it is made again the same, and notes and pictures still come from it.
        val copy = staging.resolve("converted").resolve("${fb2.sourceSha256}.epub")
        val made = Files.readAllBytes(copy)
        Files.delete(copy)
        val notes = library.markup(token, fb2.editionId, "text/chapter-001.xhtml").marks
        assertTrue(notes.any { it.kind == "note" && it.note?.contains("Oil lamps") == true })
        assertContentEquals(made, Files.readAllBytes(copy))
        assertEquals(before, texts(prepare("lighthouse.fb2").editionId))

        assertEquals(FB2_TEXT_VERSION, prepare("lighthouse.fb2.zip").textVersion)
        for ((name, code) in listOf("plain.azw3" to "unsupported_kindle_book", "locked.azw3" to "unsupported_ebook_drm", "broken.fb2" to "invalid_fb2")) {
            assertEquals(code, assertFailsWith<ReaderFailure>(name) { prepare(name) }.message, name)
        }
        assertEquals(EPUB_TEXT_VERSION, plain.textVersion)
    }
}
