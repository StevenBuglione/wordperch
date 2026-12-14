package wordperch.ui.catalog

import java.io.ByteArrayOutputStream
import java.io.File
import javax.imageio.ImageIO
import org.apache.pdfbox.Loader
import org.apache.pdfbox.rendering.ImageType
import org.apache.pdfbox.rendering.PDFRenderer
import org.apache.pdfbox.text.PDFTextStripper
import org.apache.pdfbox.text.TextPosition

/**
 * The synthetic PDF fixtures in tests/fixtures/pdf, drawn as the server draws them, for the original-layout scenes
 * (#124). Places in the layout are each page's own, as for a scan; the scenes only show pages.
 */
internal object FixturePdf {
    private val folder: File by lazy {
        generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, "tests/fixtures/pdf") }.first { it.isDirectory }
    }
    private val drawn = HashMap<Triple<String, Int, Int>, ByteArray>()

    private fun file(kind: String) = File(folder, if (kind == "text") "text.pdf" else "scanned.pdf")

    fun layout(kind: String): String = Loader.loadPDF(file(kind)).use { doc ->
        val pages = doc.pages.mapIndexed { i, page ->
            val box = page.cropBox ?: page.mediaBox
            """{"width":${box.width},"height":${box.height},"href":"pdf-page-%04d","offset":0}""".format(i + 1)
        }
        """{"text":${kind == "text"},"widths":[480,720,1080,1440,2160],"pages":[${pages.joinToString(",")}]}"""
    }

    private class Words : PDFTextStripper() {
        val found = mutableListOf<Pair<String, List<TextPosition>>>()
        override fun writeString(text: String, positions: MutableList<TextPosition>) {
            // A run of text cut at its spaces, each word with its characters' boxes.
            if (text.length != positions.size) { found += text to positions.toList(); return }
            Regex("\\S+").findAll(text).forEach { m -> found += m.value to positions.subList(m.range.first, m.range.last + 1) }
        }
    }

    /** Each word on a page with its box, numbered through the page as if it were the page's own text. */
    private fun wordList(kind: String, page: Int): List<Pair<String, List<Float>>> = Loader.loadPDF(file(kind)).use { doc ->
        if (kind != "text") return emptyList()
        val box = doc.getPage(page - 1).let { it.cropBox ?: it.mediaBox }
        val words = Words().apply { sortByPosition = true; startPage = page; endPage = page }
        words.getText(doc)
        words.found.filter { it.first.isNotBlank() && it.second.isNotEmpty() }.map { (text, at) ->
            val size = at.maxOf { maxOf(it.fontSizeInPt, it.height) }
            val left = at.minOf { it.x }
            val top = at.maxOf { it.y } - size * 0.8f
            text.trim() to listOf(left / box.width, top / box.height, (at.maxOf { it.x + it.width } - left) / box.width, size * 1.02f / box.height)
        }
    }

    fun words(kind: String, page: Int): String {
        var at = 0
        val words = wordList(kind, page).map { (text, b) ->
            """{"start":$at,"end":${at + text.length},"x":${b[0]},"y":${b[1]},"w":${b[2]},"h":${b[3]},"text":"$text"}""".also { at += text.length + 1 }
        }
        return """{"href":"pdf-page-%04d","words":[${words.joinToString(",")}]}""".format(page)
    }

    /** Synthetic marks for the scenes: "short original story" highlighted on page 1, and a bookmark at its second line. */
    fun notes(kind: String): String {
        if (kind != "text") return """{"notes":[]}"""
        val words = wordList(kind, 1).map { it.first }
        fun start(i: Int) = words.take(i).sumOf { it.length + 1 }
        val from = words.indexOf("short")
        val to = words.indexOf("story")
        return """{"notes":[{"id":"pdf-note","bookId":"75","href":"pdf-page-0001","start":${start(from)},"end":${start(to) + words[to].length},""" +
            """"quote":"short original story","body":"","createdAt":1765600000,"updatedAt":1765600000}]}"""
    }

    fun bookmarks(kind: String): String {
        if (kind != "text") return """{"bookmarks":[{"id":"pdf-mark","bookId":"75","href":"pdf-page-0001","offset":3000,"excerpt":"Page 1"}]}"""
        val words = wordList(kind, 1).map { it.first }
        val a = words.indexOf("A")
        return """{"bookmarks":[{"id":"pdf-mark","bookId":"75","href":"pdf-page-0001","offset":${words.take(a).sumOf { it.length + 1 }},"excerpt":"A short original story for testing how WordPerch reads a PDF."}]}"""
    }

    @Synchronized
    fun page(kind: String, page: Int, width: Int): ByteArray = drawn.getOrPut(Triple(kind, page, width)) {
        System.setProperty("java.awt.headless", "true")
        Loader.loadPDF(file(kind)).use { doc ->
            val box = doc.getPage(page - 1).let { it.cropBox ?: it.mediaBox }
            val image = PDFRenderer(doc).renderImage(page - 1, width / box.width, ImageType.RGB)
            ByteArrayOutputStream().also { ImageIO.write(image, "png", it) }.toByteArray()
        }
    }
}
