package wordperch.ui.catalog

import com.github.junrar.Archive
import java.awt.RenderingHints
import java.awt.image.BufferedImage
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.zip.ZipFile
import javax.imageio.ImageIO

/**
 * The synthetic comic fixtures in tests/fixtures/comics (#125), for the comic scenes: "sky", Sky Harbor #1, a CBZ
 * read left to right with a spread on page 5; and "lantern", Lantern Alley #1, a CBR manga read right to left with
 * a spread on page 3. Pages come in natural order and are drawn at the asked width, as the server draws them.
 */
internal object FixtureComic {
    private val folder: File by lazy {
        generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, "tests/fixtures/comics") }.first { it.isDirectory }
    }
    private val cache = HashMap<String, List<BufferedImage>>()
    private val drawn = HashMap<Triple<String, Int, Int>, ByteArray>()

    private fun natural(a: String, b: String): Int {
        val x = Regex("\\d+|\\D+").findAll(a).map { it.value }.toList()
        val y = Regex("\\d+|\\D+").findAll(b).map { it.value }.toList()
        for (i in 0 until minOf(x.size, y.size)) {
            val c = if (x[i][0].isDigit() && y[i][0].isDigit()) x[i].toInt().compareTo(y[i].toInt()) else x[i].compareTo(y[i])
            if (c != 0) return c
        }
        return x.size - y.size
    }

    private fun pages(kind: String): List<BufferedImage> = cache.getOrPut(kind) {
        System.setProperty("java.awt.headless", "true")
        val found = LinkedHashMap<String, ByteArray>()
        if (kind == "lantern") Archive(File(folder, "lantern-alley-1.cbr")).use { rar ->
            for (h in rar.fileHeaders) if (h.fileName.endsWith(".png")) found[h.fileName.replace('\\', '/')] = ByteArrayOutputStream().also { rar.extractFile(h, it) }.toByteArray()
        } else ZipFile(File(folder, "sky-harbor-1.cbz")).use { zip ->
            for (e in zip.entries()) if (e.name.endsWith(".png") && !e.name.startsWith("__MACOSX")) found[e.name] = zip.getInputStream(e).readBytes()
        }
        found.keys.sortedWith(::natural).map { ImageIO.read(ByteArrayInputStream(found.getValue(it))) }
    }

    fun title(kind: String) = if (kind == "lantern") "Lantern Alley #1" else "Sky Harbor #1"

    fun layout(kind: String): String {
        val pages = pages(kind).mapIndexed { i, image -> """{"width":${image.width},"height":${image.height},"href":"comic-page-%04d","offset":0}""".format(i + 1) }
        val series = if (kind == "lantern") "Lantern Alley" else "Sky Harbor"
        return """{"text":false,"widths":[480,720,1080,1440,2160],"pages":[${pages.joinToString(",")}],"comic":true,""" +
            """"direction":"${if (kind == "lantern") "rtl" else "ltr"}","series":"$series","number":"1"}"""
    }

    fun count(kind: String) = pages(kind).size

    /** The issue after this one: Sky Harbor has a second; Lantern Alley has none yet. */
    fun next(kind: String): String =
        if (kind == "lantern") """{"book":null}""" else """{"book":{"id":"76","title":"Sky Harbor #2","library":"Comics","series":"Sky Harbor","number":2.0}}"""

    /** Sky Harbor's next issue the library has is #4: reading on skips #2 and #3 (#136). */
    fun nextPastGap(): String = """{"book":{"id":"76","title":"Sky Harbor #4","library":"Comics","series":"Sky Harbor","number":4.0},"skipped":[2,3]}"""

    fun page(kind: String, page: Int, width: Int): ByteArray = drawn.getOrPut(Triple(kind, page, width)) {
        val source = pages(kind)[page - 1]
        val w = minOf(width, source.width)
        val h = source.height * w / source.width
        val out = BufferedImage(w, h, BufferedImage.TYPE_INT_RGB)
        out.createGraphics().apply {
            setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR)
            drawImage(source, 0, 0, w, h, null)
            dispose()
        }
        ByteArrayOutputStream().also { ImageIO.write(out, "png", it) }.toByteArray()
    }
}
