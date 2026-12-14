package wordperch.server.content

import wordperch.server.library.*

import java.nio.file.Files
import java.nio.file.Path
import org.apache.pdfbox.Loader
import org.apache.pdfbox.io.RandomAccessReadBufferedFile
import org.apache.pdfbox.pdmodel.PDDocument
import org.apache.pdfbox.pdmodel.PDPage
import org.apache.pdfbox.rendering.ImageType
import org.apache.pdfbox.rendering.PDFRenderer
import java.io.ByteArrayOutputStream
import javax.imageio.IIOImage
import javax.imageio.ImageIO
import javax.imageio.ImageWriteParam
import kotlinx.serialization.Serializable
import org.apache.pdfbox.pdmodel.encryption.InvalidPasswordException
import org.apache.pdfbox.text.PDFTextStripper

/** The reading text of a whole PDF, at most this many characters, as for an EPUB's chapters together. */
private const val MAX_PDF_TEXT = 8 * 1024 * 1024
private const val MAX_PDF_PAGES = 5000
/** Pages per chapter when the PDF has no outline. */
internal const val PDF_PAGES_PER_GROUP = 10
private const val MAX_TITLE = 200
/** The widths, in pixels, a page is drawn at; a reader takes the smallest that covers its screen. */
internal val PDF_PAGE_WIDTHS = listOf(480, 720, 1080, 1440, 2160)
/** A very tall page is drawn no taller than this, whatever width was asked for. */
private const val MAX_PAGE_PIXELS_HIGH = 6480

/** One page of a PDF as printed: its size in points, and where its text begins in the reading text. */
@Serializable internal data class PdfPage(val width: Float, val height: Float, val href: String, val offset: Int)

/**
 * A PDF's pages for reading in their original layout (#124). [text] is false for a scan: its pages are pictures, and
 * each is a chapter of its own with no text, so a place is a page.
 */
@Serializable internal data class PdfLayout(val text: Boolean, val widths: List<Int>, val pages: List<PdfPage>)

/** The reading text and the pages of one PDF, from one pass over it. */
internal class PdfBook(val publication: EpubPublication, val layout: PdfLayout)

private val pdfWhitespace = Regex("[\\p{Z}\\s]+")
private val pageNumber = Regex("(?i)^(page\\s+)?(\\d{1,5}|[ivxlcdm]{1,7})(\\s+of\\s+\\d{1,5})?$")
/** What separates paragraphs in the stripper's output; it never occurs in a PDF's own text. */
private const val PARAGRAPH = ' '

private val pdfLog = org.slf4j.LoggerFactory.getLogger("wordperch.server.content.Pdf")

/**
 * A text PDF as WordPerch's reading model (#124). The text layer becomes chapters: one per top-level outline entry
 * (with the pages before the first entry as their own chapter), or groups of [PDF_PAGES_PER_GROUP] pages when the
 * PDF has no outline. Each chapter is paragraphs joined by a blank line, with whitespace collapsed, exactly as an
 * EPUB chapter is, so Page, Focus, Listen, notes and progress work unchanged. A chapter from the outline starts
 * with its title, which [markup] marks as its heading.
 *
 * A PDF without a text layer (a scan, or pictures of pages) has one empty chapter per page and is read as its
 * pages in their original layout (#124); there is no OCR. The original stays stored for download.
 */
internal object Pdf {
    init {
        // Pages are drawn off screen: never look for a display, even on a desktop with one.
        System.setProperty("java.awt.headless", "true")
    }

    /** A PDF starts with `%PDF-`, which the format allows anywhere in the first 1024 bytes. */
    fun isPdf(path: Path): Boolean = runCatching {
        Files.newInputStream(path).use { it.readNBytes(1024) }.decodeToString().contains("%PDF-")
    }.getOrDefault(false)

    /** One planned chapter: pages [first, last] (zero-based, inclusive), and the outline's title when it has one. */
    private data class Part(val first: Int, val last: Int, val title: String?) {
        val href get() = "pdf-pages-%04d-%04d".format(first + 1, last + 1)
    }

    private fun load(path: Path): PDDocument = try {
        Loader.loadPDF(RandomAccessReadBufferedFile(path.toFile()))
    } catch (_: InvalidPasswordException) {
        throw ReaderFailure("unsupported_pdf_encryption")
    } catch (error: java.io.IOException) {
        pdfLog.warn("PDF rejected: unreadable ({})", error.javaClass.simpleName)
        throw ReaderFailure("invalid_pdf")
    }

    private fun clean(text: String) = text.replace(pdfWhitespace, " ").trim()

    /** Top-level outline entries that lead to a page, by page; or page groups when there are none. */
    private fun plan(doc: PDDocument): List<Part> {
        val pages = doc.numberOfPages
        val starts = sortedMapOf<Int, String?>()
        runCatching {
            doc.documentCatalog.documentOutline?.children()?.take(2048)?.forEach { item ->
                val page = runCatching { item.findDestinationPage(doc) }.getOrNull() ?: return@forEach
                val index = doc.pages.indexOf(page)
                val title = item.title?.let(::clean)?.filterNot(Char::isISOControl)?.take(MAX_TITLE)?.takeIf { it.isNotEmpty() }
                if (index in 0 until pages && index !in starts) starts[index] = title
            }
        }
        if (starts.isEmpty()) {
            return (0 until pages step PDF_PAGES_PER_GROUP).map { Part(it, minOf(it + PDF_PAGES_PER_GROUP, pages) - 1, null) }
        }
        val parts = mutableListOf<Part>()
        if (starts.firstKey() > 0) parts.add(Part(0, starts.firstKey() - 1, null))
        val keys = starts.keys.toList()
        keys.forEachIndexed { i, start -> parts.add(Part(start, (keys.getOrNull(i + 1) ?: pages) - 1, starts[start])) }
        return parts
    }

    /** One page's paragraphs: lines joined, a word broken at a line's end hyphen rejoined, a lone page number dropped. */
    private fun paragraphs(stripper: PDFTextStripper, doc: PDDocument, page: Int): List<String> {
        stripper.startPage = page + 1
        stripper.endPage = page + 1
        val lines = stripper.getText(doc).split('\n').map { it.trimEnd('\r') }
        // Running page numbers sit alone on the first or last line of a page.
        val kept = lines.toMutableList()
        fun lone(i: Int) = kept.getOrNull(i)?.let { pageNumber.matches(it.replace(PARAGRAPH, ' ').trim()) } == true
        while (kept.isNotEmpty() && kept.last().replace(PARAGRAPH, ' ').isBlank()) kept.removeAt(kept.size - 1)
        if (lone(kept.size - 1)) kept.removeAt(kept.size - 1)
        while (kept.isNotEmpty() && kept.first().replace(PARAGRAPH, ' ').isBlank()) kept.removeAt(0)
        if (lone(0)) kept.removeAt(0)
        val out = mutableListOf<String>()
        val current = StringBuilder()
        fun flush() { clean(current.toString()).takeIf { it.isNotEmpty() }?.let(out::add); current.clear() }
        for (raw in kept) {
            val pieces = raw.split(PARAGRAPH)
            pieces.forEachIndexed { i, piece ->
                if (i > 0) flush()
                val line = piece.trim()
                if (line.isEmpty()) return@forEachIndexed
                val text = current.toString()
                when {
                    text.isEmpty() -> current.append(line)
                    // "light-" then "house": one word broken across lines.
                    text.endsWith('-') && text.length > 1 && text[text.length - 2].isLetter() && line.first().isLowerCase() ->
                        current.setLength(current.length - 1).also { current.append(line) }
                    else -> current.append(' ').append(line)
                }
            }
        }
        flush()
        return out
    }

    /**
     * The chapter's paragraphs with its outline title as the first, unless the page already begins with it, and how
     * many paragraphs that added in front of the rest.
     */
    private fun withTitle(blocks: List<String>, title: String?): Pair<List<String>, Int> {
        if (title == null) return blocks to 0
        val first = blocks.firstOrNull() ?: return listOf(title) to 1
        return when {
            first.equals(title, ignoreCase = true) -> blocks to 0
            first.startsWith("$title ", ignoreCase = true) -> listOf(first.take(title.length), first.drop(title.length + 1)) + blocks.drop(1) to 1
            else -> listOf(title) + blocks to 1
        }
    }

    /** The page's size as it is shown: its crop box, turned when the page is rotated. */
    private fun size(page: PDPage): Pair<Float, Float> {
        val box = page.cropBox ?: page.mediaBox
        return if (page.rotation % 180 != 0) box.height to box.width else box.width to box.height
    }

    private fun stripper() = PDFTextStripper().apply {
        sortByPosition = true
        lineSeparator = "\n"
        paragraphStart = ""
        paragraphEnd = PARAGRAPH.toString()
        pageEnd = "\n"
        // PDFBox's own thresholds decide where a paragraph ends: a larger gap than between lines, or an indent.
    }

    fun readPublication(path: Path): EpubPublication = read(path).publication

    fun read(path: Path): PdfBook = try {
        load(path).use(::extract)
    } catch (error: ReaderFailure) {
        throw error
    } catch (error: Exception) {
        pdfLog.warn("PDF rejected: {}", error.javaClass.simpleName)
        throw ReaderFailure("invalid_pdf")
    }

    private fun extract(doc: PDDocument): PdfBook {
        val count = doc.numberOfPages
        if (count !in 1..MAX_PDF_PAGES) throw ReaderFailure(if (count == 0) "invalid_pdf" else "pdf_text_limit")
        val sizes = doc.pages.map(::size)
        val stripper = stripper()
        var total = 0
        var letters = 0
        val resources = mutableListOf<ReadingResource>()
        val pages = mutableListOf<PdfPage>()
        for (part in plan(doc)) {
            val raw = mutableListOf<String>()
            val firstBlock = (part.first..part.last).map { page -> raw.size.also { raw += paragraphs(stripper, doc, page) } }
            val (blocks, added) = withTitle(raw, part.title)
            val text = blocks.joinToString("\n\n")
            total += text.length
            if (total > MAX_PDF_TEXT) throw ReaderFailure("pdf_text_limit")
            letters += text.count(Char::isLetter) - (part.title?.count(Char::isLetter) ?: 0)
            resources += ReadingResource(part.href, text, text.length, sha256(text.encodeToByteArray()))
            // Each page starts where its first paragraph does; a page without text, where the next text begins.
            val starts = blocks.runningFold(0) { at, block -> at + block.length + 2 }
            firstBlock.forEachIndexed { i, block ->
                val index = if (i == 0) 0 else block + added
                val (width, height) = sizes[part.first + i]
                pages += PdfPage(width, height, part.href, if (index < blocks.size) starts[index] else text.length)
            }
        }
        // Outline titles alone are not text to read: a scan with bookmarks still has nothing on its pages. A scan is
        // read page by page in its original layout, so each page is a chapter with no text, and a place is a page.
        if (letters < maxOf(32, 4 * count)) {
            val empty = sha256(ByteArray(0))
            val hrefs = (1..count).map { "pdf-page-%04d".format(it) }
            return PdfBook(EpubPublication(hrefs.map { ReadingResource(it, "", 0, empty) }, metadata(doc)),
                PdfLayout(false, PDF_PAGE_WIDTHS, sizes.mapIndexed { i, (w, h) -> PdfPage(w, h, hrefs[i], 0) }))
        }
        return PdfBook(EpubPublication(resources, metadata(doc)), PdfLayout(true, PDF_PAGE_WIDTHS, pages))
    }

    /**
     * Page [page] (from 0) drawn [width] pixels wide: a PNG for a text PDF, whose lettering must stay sharp, or a JPEG
     * for a scan, whose pages are photographs. A very tall page is drawn narrower so it stays a sensible size.
     */
    fun render(path: Path, page: Int, width: Int, text: Boolean): ByteArray = try {
        load(path).use { doc ->
            if (page !in 0 until doc.numberOfPages) throw ReaderFailure("page_not_found")
            val (w, h) = size(doc.getPage(page))
            if (w <= 0f || h <= 0f) throw ReaderFailure("invalid_pdf")
            val scale = minOf(width / w, MAX_PAGE_PIXELS_HIGH / h)
            val image = PDFRenderer(doc).renderImage(page, scale, ImageType.RGB)
            val out = ByteArrayOutputStream()
            if (text) {
                ImageIO.write(image, "png", out)
            } else {
                val writer = ImageIO.getImageWritersByFormatName("jpeg").next()
                try {
                    ImageIO.createImageOutputStream(out).use { stream ->
                        writer.output = stream
                        val options = writer.defaultWriteParam.apply { compressionMode = ImageWriteParam.MODE_EXPLICIT; compressionQuality = 0.85f }
                        writer.write(null, IIOImage(image, null, null), options)
                    }
                } finally {
                    writer.dispose()
                }
            }
            out.toByteArray()
        }
    } catch (error: ReaderFailure) {
        throw error
    } catch (error: Exception) {
        pdfLog.warn("PDF page not drawn: {}", error.javaClass.simpleName)
        throw ReaderFailure("invalid_pdf")
    }

    private fun metadata(doc: PDDocument): PublicationMetadata {
        fun field(value: String?) = value?.let(::clean)?.takeIf { it.length in 1..256 && it.none(Char::isISOControl) }
        val info = doc.documentInformation
        return PublicationMetadata(field(info?.title), listOfNotNull(field(info?.author)),
            listOfNotNull(field(doc.documentCatalog.language)), null)
    }

    /** The chapter's heading: its outline title, which its text begins with. Other chapters have no markup. */
    fun markup(path: Path, href: String): List<Markup> = try {
        load(path).use { doc ->
            val title = plan(doc).firstOrNull { it.href == href }?.title ?: return emptyList()
            listOf(Markup(0, title.length, "heading", level = 1))
        }
    } catch (_: Exception) {
        emptyList()
    }
}
