package wordperch.server

import wordperch.server.content.PDF_PAGES_PER_GROUP
import wordperch.server.content.Pdf
import wordperch.server.content.PdfWords
import wordperch.server.content.readingBlocks
import wordperch.server.library.ReaderFailure
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.apache.pdfbox.pdmodel.PDDocument
import org.apache.pdfbox.pdmodel.PDPage
import org.apache.pdfbox.pdmodel.PDPageContentStream
import org.apache.pdfbox.pdmodel.encryption.AccessPermission
import org.apache.pdfbox.pdmodel.encryption.StandardProtectionPolicy
import org.apache.pdfbox.pdmodel.font.PDType1Font
import org.apache.pdfbox.pdmodel.font.Standard14Fonts
import org.junit.Rule
import org.junit.rules.TemporaryFolder

/** Text PDFs become WordPerch's reading model; scans are refused as having no text (#124). */
class PdfTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val fixtures = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/pdf")

    @Test
    fun theOutlineGivesChaptersThatBeginWithTheirTitles() {
        val path = fixtures.resolve("text.pdf")
        assertTrue(Pdf.isPdf(path))
        val publication = Pdf.readPublication(path)
        assertEquals(listOf("pdf-pages-0001-0001", "pdf-pages-0002-0003", "pdf-pages-0004-0004"), publication.resources.map { it.href })
        val (front, keeper, storm) = publication.resources.map { it.text.split("\n\n") }
        assertEquals(listOf("The Tide Clock", "A short original story for testing how WordPerch reads a PDF."), front)
        assertEquals("The Keeper", keeper.first())
        assertEquals("The Storm", storm.first())
        // Paragraphs stay apart, lines within one are joined, a hyphenated line break is one word again, and the
        // running page numbers are gone.
        assertTrue(keeper.any { it.startsWith("Mara wound the tide clock") && it.endsWith("set its day by them.") }, "$keeper")
        assertTrue(keeper.any { "built the lighthouse or the clock" in it }, "$keeper")
        assertTrue(keeper.any { it.startsWith("In winter the clock ran slow.") }, "$keeper")
        assertEquals(4, keeper.size, "$keeper")
        assertEquals(3, storm.size, "$storm")
        assertTrue(publication.resources.none { r -> r.text.split("\n\n").any { it.trim() in setOf("2", "3", "4") } })
        // The same normalized text as an EPUB chapter: no doubled spaces, no stray line breaks.
        assertTrue(publication.resources.all { r -> "  " !in r.text && r.text.replace("\n\n", "").none { it == '\n' } })
        assertEquals("The Tide Clock", publication.metadata.title)
        assertEquals(listOf("WordPerch Fixtures"), publication.metadata.creators)
        assertEquals(listOf("en"), publication.metadata.languages)
        assertTrue(readingBlocks(publication.resources).isNotEmpty())
    }

    @Test
    fun eachOutlineChapterIsMarkedWithItsHeadingAndOtherPagesAreNot() {
        val path = fixtures.resolve("text.pdf")
        assertEquals(emptyList(), Pdf.markup(path, "pdf-pages-0001-0001"))
        val heading = Pdf.markup(path, "pdf-pages-0002-0003").single()
        assertEquals("heading" to (0 until "The Keeper".length), heading.kind to (heading.start until heading.end))
        assertEquals(emptyList(), Pdf.markup(path, "pdf-pages-0009-0009"))
    }

    @Test
    fun eachPageKnowsWhereItsTextBegins() {
        val book = Pdf.read(fixtures.resolve("text.pdf"))
        val layout = book.layout
        assertTrue(layout.text)
        assertEquals(4, layout.pages.size)
        // US Letter, as the fixture is written.
        assertTrue(layout.pages.all { it.width == 612f && it.height == 792f })
        val texts = book.publication.resources.associate { it.href to it.text }
        assertEquals(listOf("pdf-pages-0001-0001" to 0, "pdf-pages-0002-0003" to 0), layout.pages.take(2).map { it.href to it.offset })
        // Page 3 continues "The Keeper" with its own paragraph; page 4 starts "The Storm".
        val third = layout.pages[2]
        assertEquals("pdf-pages-0002-0003", third.href)
        assertTrue(texts.getValue(third.href).substring(third.offset).startsWith("In winter the clock ran slow."), texts.getValue(third.href).substring(third.offset))
        assertEquals("pdf-pages-0004-0004" to 0, layout.pages[3].href to layout.pages[3].offset)
    }

    @Test
    fun eachWordOnAPageIsFoundInItsChapterText() {
        val path = fixtures.resolve("text.pdf")
        val book = Pdf.read(path)
        val texts = book.publication.resources.associate { it.href to it.text }
        val chapter = Pdf.words(path, 1)
        // Pages 2 and 3 are one chapter, found together.
        assertEquals(setOf(1, 2), chapter.keys)
        val page = chapter.getValue(1)
        assertEquals("pdf-pages-0002-0003", page.href)
        val text = texts.getValue(page.href)
        val words = page.words.map { text.substring(it.start, it.end) }
        assertEquals(words, page.words.map { it.text })
        assertEquals(listOf("The", "Keeper", "Mara", "wound", "the"), words.take(5))
        // In reading order, each after the last, inside the page.
        assertTrue(page.words.zipWithNext().all { (a, b) -> b.start >= a.end })
        assertTrue(page.words.all { it.x in 0f..1f && it.y in 0f..1f && it.w > 0f && it.h > 0f && it.x + it.w <= 1.0001f })
        // "light-" / "house" is two boxes over one word of the text.
        val light = page.words.indexOfFirst { text.substring(it.start, it.end) == "light" }
        assertTrue(light >= 0, words.toString())
        assertEquals("house", text.substring(page.words[light + 1].start, page.words[light + 1].end))
        assertEquals(page.words[light].end, page.words[light + 1].start)
        assertTrue(page.words[light + 1].y > page.words[light].y)
        // The running page number isn't a word of the text.
        assertTrue(words.none { it.all(Char::isDigit) }, words.toString())
        // The next page's words start where its text does.
        val third = chapter.getValue(2)
        assertEquals(book.layout.pages[2].offset, third.words.first().start)
        // The first words sit near the top of the page, the left margin first.
        val first = page.words.first()
        assertTrue(first.y < 0.2f && first.x < 0.2f, first.toString())
        assertEquals(PdfWords("pdf-pages-0001-0001", Pdf.words(path, 0).getValue(0).words), Pdf.words(path, 0).getValue(0))
        assertEquals("page_not_found", assertFailsWith<ReaderFailure> { Pdf.words(path, 9) }.message)
    }

    @Test
    fun aScanIsReadPageByPageWithoutText() {
        val path = fixtures.resolve("scanned.pdf")
        assertTrue(Pdf.isPdf(path))
        val book = Pdf.read(path)
        assertEquals(listOf("pdf-page-0001", "pdf-page-0002"), book.publication.resources.map { it.href })
        assertTrue(book.publication.resources.all { it.text.isEmpty() })
        assertEquals("Harbor Survey (scanned)", book.publication.metadata.title)
        assertFalse(book.layout.text)
        assertEquals(listOf("pdf-page-0001" to 0, "pdf-page-0002" to 0), book.layout.pages.map { it.href to it.offset })
    }

    @Test
    fun pagesAreDrawnAtTheWidthAskedForAsPngOrJpeg() {
        val text = Pdf.render(fixtures.resolve("text.pdf"), 1, 720, text = true)
        val image = javax.imageio.ImageIO.read(text.inputStream())
        assertEquals(720, image.width)
        assertEquals(931, image.height)
        assertEquals(0x89.toByte(), text[0])
        // The page has dark lettering on white: some pixels are dark.
        assertTrue((0 until image.height step 4).any { y -> (0 until image.width step 4).any { x -> image.getRGB(x, y) and 0xff < 100 } })
        val scan = Pdf.render(fixtures.resolve("scanned.pdf"), 0, 480, text = false)
        assertEquals(listOf(0xff.toByte(), 0xd8.toByte()), scan.take(2))
        assertEquals(480, javax.imageio.ImageIO.read(scan.inputStream()).width)
        assertEquals("page_not_found", assertFailsWith<ReaderFailure> { Pdf.render(fixtures.resolve("scanned.pdf"), 2, 480, text = false) }.message)
    }

    @Test
    fun withoutAnOutlinePagesAreGroupedInOrder() {
        val path = write { doc -> repeat(23) { page(doc, "Page ${it + 1} says something worth reading about the harbor.") } }
        val resources = Pdf.readPublication(path).resources
        assertEquals(listOf("pdf-pages-0001-0010", "pdf-pages-0011-0020", "pdf-pages-0021-0023"), resources.map { it.href })
        assertEquals(PDF_PAGES_PER_GROUP, resources.first().text.split("\n\n").size)
        assertTrue(resources.last().text.endsWith("Page 23 says something worth reading about the harbor."))
        assertEquals(emptyList(), Pdf.markup(path, "pdf-pages-0001-0010"))
    }

    @Test
    fun aPasswordProtectedPdfIsRefusedAndAnOwnerOnlyLockStillReads() {
        val locked = write(password = "synthetic-user") { doc -> page(doc, "A locked page that nobody should read without its password.") }
        assertEquals("unsupported_pdf_encryption", assertFailsWith<ReaderFailure> { Pdf.readPublication(locked) }.message)
        val ownerOnly = write(password = "") { doc -> page(doc, "An owner-locked page that anyone may still open and read aloud.") }
        assertTrue("owner-locked page" in Pdf.readPublication(ownerOnly).resources.single().text)
    }

    @Test
    fun somethingThatIsNotAPdfIsRefused() {
        val fake = directory.newFile("fake.pdf").toPath().also { Files.writeString(it, "%PDF-1.7\nthis is not a PDF") }
        assertEquals("invalid_pdf", assertFailsWith<ReaderFailure> { Pdf.readPublication(fake) }.message)
        val epub = directory.newFile("book.epub").toPath().also { Files.write(it, byteArrayOf(0x50, 0x4b, 3, 4)) }
        assertFalse(Pdf.isPdf(epub))
    }

    private fun page(doc: PDDocument, text: String) {
        val page = PDPage().also(doc::addPage)
        PDPageContentStream(doc, page).use {
            it.beginText()
            it.setFont(PDType1Font(Standard14Fonts.FontName.HELVETICA), 12f)
            it.newLineAtOffset(72f, 700f)
            it.showText(text)
            it.endText()
        }
    }

    private fun write(password: String? = null, build: (PDDocument) -> Unit): Path {
        val path = Files.createTempFile(directory.root.toPath(), "synthetic", ".pdf")
        PDDocument().use { doc ->
            build(doc)
            if (password != null) {
                doc.protect(StandardProtectionPolicy("synthetic-owner", password, AccessPermission()).apply { encryptionKeyLength = 128 })
            }
            doc.save(path.toFile())
        }
        return path
    }
}
