package wordperch.server

import wordperch.server.content.PDF_PAGES_PER_GROUP
import wordperch.server.content.Pdf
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
    fun aScanHasNoTextToRead() {
        val path = fixtures.resolve("scanned.pdf")
        assertTrue(Pdf.isPdf(path))
        assertEquals("pdf_without_text", assertFailsWith<ReaderFailure> { Pdf.readPublication(path) }.message)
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
