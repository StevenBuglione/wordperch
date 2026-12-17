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
import wordperch.server.content.COMIC_TEXT_VERSION
import wordperch.server.content.Comic
import wordperch.server.content.comicPage
import wordperch.server.install.Store
import wordperch.server.library.CatalogBook
import wordperch.server.library.Library
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ShelfAsk
import wordperch.server.library.comicIssueNumber
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.issueNumber
import wordperch.server.library.readKey
import wordperch.server.reading.ChapterCompleteInput
import wordperch.server.reading.CheckpointRequest
import java.io.ByteArrayInputStream
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import javax.imageio.ImageIO
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Comics and manga (#125): CBZ, CB7 and CBR archives are read page by page, in natural order, with their ComicInfo. */
class ComicTest {
    @get:Rule val directory = TemporaryFolder()

    private val fixtures = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/comics")
    private fun fixture(name: String) = fixtures.resolve(name)

    @Test fun eachArchiveIsKnownByItsBytesAndAnEpubIsNotAComic() {
        assertEquals(Comic.Kind.ZIP, Comic.kind(fixture("sky-harbor-1.cbz")))
        assertEquals(Comic.Kind.SEVEN_ZIP, Comic.kind(fixture("sky-harbor-2.cb7")))
        assertEquals(Comic.Kind.RAR, Comic.kind(fixture("lantern-alley-1.cbr")))
        val epub = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures")
        Files.walk(epub).use { files -> files.filter { it.toString().endsWith(".epub") }.findFirst().orElse(null) }?.let { assertNull(Comic.kind(it)) }
        assertNull(Comic.kind(Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/pdf/text.pdf")))
    }

    @Test fun aCbzIsReadInNaturalOrderWithItsComicInfoAndItsSpread() {
        val book = Comic.read(fixture("sky-harbor-1.cbz"))
        // Ten pictures; the __MACOSX copy and the text file are not pages.
        assertEquals(10, book.layout.pages.size)
        assertEquals((0 until 10).map(::comicPage), book.layout.pages.map { it.href })
        assertEquals(book.layout.pages.map { it.href }, book.publication.resources.map { it.href })
        assertTrue(book.publication.resources.all { it.text.isEmpty() })
        // page5.png is the spread: twice as wide as it is tall's half. It is fifth, not after page10.
        assertEquals(listOf(4), book.layout.pages.withIndex().filter { it.value.width > it.value.height }.map { it.index })
        assertTrue(book.layout.comic)
        assertEquals("ltr", book.layout.direction)
        assertEquals("Sky Harbor", book.layout.series)
        assertEquals("1", book.layout.number)
        assertEquals("Sky Harbor #1", book.publication.metadata.title)
        assertEquals(listOf("WordPerch Fixtures"), book.publication.metadata.creators)
    }

    @Test fun aCb7AndARightToLeftCbrAreRead() {
        val seven = Comic.read(fixture("sky-harbor-2.cb7"))
        assertEquals(4, seven.layout.pages.size)
        assertEquals("ltr", seven.layout.direction)
        assertEquals("2", seven.layout.number)
        assertEquals("Sky Harbor #2", seven.publication.metadata.title)

        val manga = Comic.read(fixture("lantern-alley-1.cbr"))
        assertEquals(5, manga.layout.pages.size)
        assertEquals("rtl", manga.layout.direction)
        assertEquals("Lantern Alley", manga.layout.series)
        assertEquals(listOf(2), manga.layout.pages.withIndex().filter { it.value.width > it.value.height }.map { it.index })
    }

    @Test fun pagesAreDrawnNoWiderThanAskedAndNeverLarger() {
        for (name in listOf("sky-harbor-1.cbz", "sky-harbor-2.cb7", "lantern-alley-1.cbr")) {
            val extracted = Files.createDirectories(directory.root.toPath().resolve(name))
            val book = Comic.read(fixture(name), extracted)
            val small = ImageIO.read(ByteArrayInputStream(Comic.render(fixture(name), 1, 240, extracted)))
            assertEquals(240, small.width, name)
            assertEquals((240 * book.layout.pages[1].height / book.layout.pages[1].width).toInt(), small.height, name)
            // The pictures are 480 wide: a wider screen gets them at their own size.
            assertEquals(480, ImageIO.read(ByteArrayInputStream(Comic.render(fixture(name), 1, 1080, extracted))).width, name)
        }
        assertEquals("page_not_found", assertFailsWith<ReaderFailure> { Comic.render(fixture("sky-harbor-1.cbz"), 10, 480) }.message)
    }

    @Test fun eachPageIsTheOneItsNameSays() {
        // Page 10 has one panel and page 2 three: drawn at the same size, they differ, and the order is natural.
        val second = Comic.render(fixture("sky-harbor-1.cbz"), 1, 480)
        val tenth = Comic.render(fixture("sky-harbor-1.cbz"), 9, 480)
        assertFalse(second.contentEquals(tenth))
        val spread = ImageIO.read(ByteArrayInputStream(Comic.render(fixture("sky-harbor-1.cbz"), 4, 1080)))
        assertEquals(960, spread.width)
    }

    @Test fun eachPageDrawnIsThePictureItsLayoutSizes() {
        // The first "a.png" and the last "c.png" can't be read; the readable "a.png" is the last of three. Once, the
        // pages drawn counted the unreadable pictures too, so page 1 drew the first "a.png" and failed (#266).
        val corpus = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/formats/corpus/comics")
        val book = Comic.read(corpus.resolve("duplicates.cbz"))
        assertEquals(listOf(14f to 16f, 10f to 20f, 18f to 22f), book.layout.pages.map { it.width to it.height })
        for ((i, page) in book.layout.pages.withIndex()) {
            val drawn = ImageIO.read(ByteArrayInputStream(Comic.render(corpus.resolve("duplicates.cbz"), i, 1080)))
            assertEquals(page.width to page.height, drawn.width.toFloat() to drawn.height.toFloat(), "page ${i + 1}")
        }
        assertEquals("page_not_found", assertFailsWith<ReaderFailure> { Comic.render(corpus.resolve("duplicates.cbz"), 3, 480) }.message)
        // A 7z or RAR page comes from the picture [Comic.read] kept, or from the archive when it isn't there.
        for (name in listOf("solid.cb7", "nested.cbr")) {
            val extracted = Files.createDirectories(directory.root.toPath().resolve(name))
            val pages = Comic.read(corpus.resolve(name), extracted).layout.pages
            for (from in listOf(extracted, null)) for ((i, page) in pages.withIndex()) {
                val drawn = ImageIO.read(ByteArrayInputStream(Comic.render(corpus.resolve(name), i, 1080, from)))
                assertEquals(page.width to page.height, drawn.width.toFloat() to drawn.height.toFloat(), "$name page ${i + 1}")
            }
        }
    }

    @Test fun comicInfoIsReadSafely() {
        val info = Comic.comicInfo("""<?xml version="1.0"?><ComicInfo><Series> Tide  Runners </Series><Number>007</Number><Manga>YesAndRightToLeft</Manga></ComicInfo>""".encodeToByteArray())
        assertEquals("Tide Runners", info.series)
        assertEquals("007", info.number)
        assertTrue(info.rightToLeft)
        assertFalse(Comic.comicInfo("<ComicInfo><Manga>Yes</Manga></ComicInfo>".encodeToByteArray()).rightToLeft)
        // A document type, and so any outside entity, is refused: nothing is read from it.
        val hostile = """<?xml version="1.0"?><!DOCTYPE x [<!ENTITY e SYSTEM "file:///etc/hostname">]><ComicInfo><Series>&e;</Series></ComicInfo>"""
        assertNull(Comic.comicInfo(hostile.encodeToByteArray()).series)
    }

    @Test fun pageNamesSortNaturally() {
        val names = listOf("page10.png", "page2.png", "Page1.png", "page02b.png", "cover.jpg")
        assertEquals(listOf("cover.jpg", "Page1.png", "page2.png", "page02b.png", "page10.png"), names.sortedWith(Comic.naturalOrder))
    }

    @Test fun issueNumbersComeFromTheLibraryOrTheTitle() {
        fun book(title: String, series: String? = null, number: Double? = null) = CatalogBook(
            "b", title, "1", "1", number, 0, null, emptyList(), null, null, null, 0, 0, true, "", series, 1, "1", emptyList())
        assertEquals(2.0, issueNumber("002"))
        assertEquals(2.5, issueNumber("#2.5"))
        assertNull(issueNumber("Annual"))
        assertEquals(2.0, comicIssueNumber(book("Sky Harbor #2"), "Sky Harbor"))
        assertEquals(3.0, comicIssueNumber(book("Sky Harbor 003 (2021)"), "sky harbor"))
        assertEquals(4.0, comicIssueNumber(book("Arrival", series = "Sky Harbor", number = 4.0), "Sky Harbor"))
        assertNull(comicIssueNumber(book("Lantern Alley 2"), "Sky Harbor"))
    }

    /** The synthetic library, with each book's file chosen by the test. */
    private class Comics(private val inner: LibraryProvider, val files: MutableMap<String, ByteArray> = mutableMapOf()) : LibraryProvider by inner {
        override suspend fun content(link: ReaderLink, book: String, limit: Long, sink: ContentSink): ContentReceipt {
            val bytes = files[book] ?: files.values.firstOrNull() ?: return inner.content(link, book, limit, sink)
            sink.write(bytes, 0, bytes.size)
            return ContentReceipt(bytes.size.toLong(), MessageDigest.getInstance("SHA-256").digest(bytes).toHexString(), bytes.size.toLong())
        }
    }

    private fun scenario(test: suspend (Library, Comics) -> Unit) = runBlocking {
        val root = directory.root.toPath()
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val origin = "http://127.0.0.1:9"
        val source = store.transaction { installSource(it, 1, origin, ContractLibrary.INSTALL_ID) }
        val key = root.resolve("fixture.tink")
        initializeKey(key)
        val provider = Comics(InMemoryLibraryProvider(ids = ContractIds.NUMBERS))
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

    @Test fun aComicIsPreparedPageByPageAndCompletesAsOneChapterAtItsLastPage() = scenario { library, provider ->
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val book = library.books(token).first()
        for (name in listOf("sky-harbor-2.cb7", "lantern-alley-1.cbr", "sky-harbor-1.cbz")) {
            provider.files.clear()
            provider.files[book.substringAfterLast(':')] = Files.readAllBytes(fixture(name))
            val copy = library.prepare(token, book)
            assertEquals(COMIC_TEXT_VERSION, copy.textVersion, name)
            assertEquals("comic", copy.layout, name)
            val layout = library.pdfLayout(token, copy.editionId)
            assertTrue(layout.comic, name)
            val page = library.pdfPage(token, copy.editionId, 2, 480, null)
            assertEquals("image/jpeg", page.type, name)
            assertEquals(null, library.pdfPage(token, copy.editionId, 2, 480, page.tag).bytes, name)
            assertEquals(0, library.pdfWords(token, copy.editionId, 1).words.size, name)
        }
        // The last one prepared is the CBZ: ten pages.
        val copy = library.prepare(token, book)
        val reader = library.readerId(token)
        fun save(page: Int, expected: Int) = runBlocking {
            library.writeCheckpoint(token, copy.editionId, reader, "op-$page-$expected", expected, CheckpointRequest(comicPage(page), 0))
        }
        save(4, 0)
        // Opened at the last page without reading to it, the issue isn't complete.
        assertEquals("chapter_not_read", assertFailsWith<ReaderFailure> {
            library.completeChapter(token, false, copy.editionId, ChapterCompleteInput(comicPage(9), "page"))
        }.message)
        save(9, 1)
        assertEquals("chapter_not_read", assertFailsWith<ReaderFailure> {
            library.completeChapter(token, false, copy.editionId, ChapterCompleteInput(comicPage(4), "page"))
        }.message)
        val done = library.completeChapter(token, false, copy.editionId, ChapterCompleteInput(comicPage(9), "page"))
        assertEquals(listOf(comicPage(9)), done.chapters.map { it.href })
        // A bookmark on a page, as on a scan's page.
        val mark = library.addBookmark(token, book, wordperch.server.library.ReaderBookmarkInput(comicPage(3), 0, "Page 4"))
        assertEquals(comicPage(3), mark.href)
        // The original downloads as the comic it is.
        val original = library.original(token, copy.editionId)
        assertEquals(Comic.Kind.ZIP, original.comic)
        assertTrue(original.fileName.endsWith(".cbz"))
    }

    @Test fun onlyAComicMayBeLargerThanAnEpub() = scenario { library, provider ->
        val token = library.signIn(ContractLibrary.reader.secret, null)
        val book = library.books(token).first()
        // 33 MiB that isn't a comic is refused by its size before anything tries to read it.
        provider.files["only"] = ByteArray(33 * 1024 * 1024)
        assertEquals("epub_size_limit", assertFailsWith<ReaderFailure> { library.prepare(token, book) }.message)
    }

    @Test fun theNextIssueFollowsTheLibrarysSeriesThenComicInfo() = scenario { library, provider ->
        val token = library.signIn(ContractLibrary.reader.secret, null)
        library.books(token)
        val byTitle = library.shelf(token, ShelfAsk(), null).books.associate { it.title to it.id }
        // The library keeps The Lantern and The Iron Key as one series, in that order.
        assertEquals("The Iron Key", library.nextIssue(token, byTitle.getValue("The Lantern")).book?.title)
        assertNull(library.nextIssue(token, byTitle.getValue("The Iron Key")).book)
        // Riverside Tales is on its own in the library. Unopened, nothing says what follows it.
        val alone = byTitle.getValue("Riverside Tales")
        assertNull(library.nextIssue(token, alone).book)
        // Its file says it is issue 1 of The Lantern, so issue 2 of that series follows it.
        val info = "<ComicInfo><Series>The Lantern</Series><Number>1</Number></ComicInfo>".encodeToByteArray()
        provider.files["only"] = cbz(Files.readAllBytes(fixture("sky-harbor-1.cbz")), info)
        library.prepare(token, alone)
        assertEquals("The Iron Key", library.nextIssue(token, alone).book?.title)
    }

    /** [original] with its ComicInfo.xml replaced by [info]. */
    private fun cbz(original: ByteArray, info: ByteArray): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        java.util.zip.ZipOutputStream(out).use { zip ->
            java.util.zip.ZipInputStream(ByteArrayInputStream(original)).use { input ->
                while (true) {
                    val e = input.nextEntry ?: break
                    zip.putNextEntry(java.util.zip.ZipEntry(e.name))
                    zip.write(if (e.name == "ComicInfo.xml") info else input.readBytes())
                    zip.closeEntry()
                }
            }
        }
        return out.toByteArray()
    }
}
