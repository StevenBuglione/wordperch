package wordperch.server.content

import wordperch.server.library.*

import java.nio.file.Files
import java.nio.file.Path
import org.apache.pdfbox.Loader
import org.apache.pdfbox.io.RandomAccessReadBufferedFile
import org.apache.pdfbox.pdmodel.PDDocument
import org.apache.pdfbox.pdmodel.encryption.InvalidPasswordException
import org.apache.pdfbox.text.PDFTextStripper

/** The reading text of a whole PDF, at most this many characters, as for an EPUB's chapters together. */
private const val MAX_PDF_TEXT = 8 * 1024 * 1024
private const val MAX_PDF_PAGES = 5000
/** Pages per chapter when the PDF has no outline. */
internal const val PDF_PAGES_PER_GROUP = 10
private const val MAX_TITLE = 200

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
 * A PDF without a text layer (a scan, or pictures of pages) is refused with `pdf_without_text`: this slice does no
 * OCR. The original stays stored for download.
 */
internal object Pdf {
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

    /** The chapter's paragraphs with its outline title as the first, unless the page already begins with it. */
    private fun withTitle(blocks: List<String>, title: String?): List<String> {
        if (title == null) return blocks
        val first = blocks.firstOrNull() ?: return listOf(title)
        return when {
            first.equals(title, ignoreCase = true) -> blocks
            first.startsWith("$title ", ignoreCase = true) -> listOf(first.take(title.length), first.drop(title.length + 1)) + blocks.drop(1)
            else -> listOf(title) + blocks
        }
    }

    private fun stripper() = PDFTextStripper().apply {
        sortByPosition = true
        lineSeparator = "\n"
        paragraphStart = ""
        paragraphEnd = PARAGRAPH.toString()
        pageEnd = "\n"
        // PDFBox's own thresholds decide where a paragraph ends: a larger gap than between lines, or an indent.
    }

    fun readPublication(path: Path): EpubPublication = try {
        load(path).use { doc ->
            if (doc.numberOfPages !in 1..MAX_PDF_PAGES) throw ReaderFailure(if (doc.numberOfPages == 0) "invalid_pdf" else "pdf_text_limit")
            val stripper = stripper()
            var total = 0
            var letters = 0
            val resources = plan(doc).map { part ->
                val blocks = withTitle((part.first..part.last).flatMap { paragraphs(stripper, doc, it) }, part.title)
                val text = blocks.joinToString("\n\n")
                total += text.length
                if (total > MAX_PDF_TEXT) throw ReaderFailure("pdf_text_limit")
                letters += text.count(Char::isLetter) - (part.title?.count(Char::isLetter) ?: 0)
                ReadingResource(part.href, text, text.length, sha256(text.encodeToByteArray()))
            }
            // Outline titles alone are not text to read: a scan with bookmarks still has nothing on its pages.
            if (letters < maxOf(32, 4 * doc.numberOfPages)) throw ReaderFailure("pdf_without_text")
            EpubPublication(resources, metadata(doc))
        }
    } catch (error: ReaderFailure) {
        throw error
    } catch (error: Exception) {
        pdfLog.warn("PDF rejected: {}", error.javaClass.simpleName)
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
