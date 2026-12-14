package wordperch.ui.catalog

import java.io.ByteArrayOutputStream
import java.io.File
import javax.imageio.ImageIO
import org.apache.pdfbox.Loader
import org.apache.pdfbox.rendering.ImageType
import org.apache.pdfbox.rendering.PDFRenderer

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
