package wordperch.server

import org.apache.fontbox.ttf.TTFParser
import org.apache.pdfbox.io.RandomAccessReadBuffer
import wordperch.server.fonts.FontFiles
import wordperch.server.fonts.Sfnt
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** The server's font check (#144), on an open-licence subset of Inter and synthetic fonts from tests/fixtures/fonts.py. */
class FontFilesTest {
    private val fonts = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/fonts")
    private fun font(name: String) = Files.readAllBytes(fonts.resolve(name))

    /** Every glyph outline, advance and side bearing, so two files can be compared as fonts rather than as bytes. */
    private fun outlines(sfnt: ByteArray): List<String> = TTFParser().parse(RandomAccessReadBuffer(sfnt)).use { f ->
        (0 until f.numberOfGlyphs).map { i ->
            val g = f.glyph.getGlyph(i)
            val path = g?.getPath()?.let { p -> val it = p.getPathIterator(null); val c = DoubleArray(6); buildList { while (!it.isDone) { val t = it.currentSegment(c); add("$t:" + c.take(6).joinToString(",") { "%.1f".format(it) }); it.next() } } }
            "$i ${f.horizontalMetrics.getAdvanceWidth(i)} ${f.horizontalMetrics.getLeftSideBearing(i)} ${g?.boundingBox} $path"
        }
    }

    @Test fun `reads TrueType, CFF and variable fonts with their names and writing systems`() {
        val inter = FontFiles.check(font("inter-latin.ttf"))
        assertEquals("Inter Variable", inter.family)
        assertEquals("ttf", inter.format)
        assertTrue(inter.variable)
        assertEquals(setOf(), inter.scripts) // the subset has no Z
        val han = FontFiles.check(font("test-han.ttf"))
        assertEquals("WordPerch Test Han", han.family)
        assertEquals(setOf("Han"), han.scripts)
        assertEquals(400 to false, han.weight to han.italic)
        val cff = FontFiles.check(font("test-cff.otf"))
        assertEquals("otf", cff.format)
        assertEquals(700 to true, cff.weight to cff.italic)
        val cff2 = FontFiles.check(font("test-cff2.otf"))
        assertTrue(cff2.variable)
    }

    @Test fun `unpacks WOFF and WOFF2 into the same font`() {
        val plain = outlines(font("inter-latin.ttf"))
        for (name in listOf("inter-latin.woff", "inter-latin.woff2", "inter-latin-hmtx.woff2")) {
            val checked = FontFiles.check(font(name))
            assertEquals(name.substringAfter('.'), checked.format)
            assertEquals("Inter Variable", checked.family)
            assertEquals(plain, outlines(checked.sfnt), name)
        }
        assertEquals(outlines(font("test-han.ttf")), outlines(FontFiles.check(font("test-han.woff2")).sfnt))
        // The rebuilt font's tables are all there and its checksums hold.
        val rebuilt = FontFiles.check(font("inter-latin.woff2")).sfnt
        assertEquals(Sfnt.tables(font("inter-latin.ttf")).keys, Sfnt.tables(rebuilt).keys)
    }

    @Test fun `refuses what isn't one well-formed font`() {
        fun refused(bytes: ByteArray) = assertFailsWith<FontFiles.Refused> { FontFiles.check(bytes) }.code
        assertEquals("font_too_large", refused(ByteArray(FontFiles.MAX_UPLOAD + 1)))
        assertEquals("font_unreadable", refused("Not a font at all, only words.".toByteArray()))
        assertEquals("font_unreadable", refused(ByteArray(4)))
        assertEquals("font_collection", refused("ttcf".toByteArray() + ByteArray(40)))
        for (name in listOf("inter-latin.ttf", "inter-latin.woff", "inter-latin.woff2", "test-han.woff2", "test-cff.otf")) {
            val good = font(name)
            assertEquals("font_unreadable", refused(good.copyOf(good.size / 2)), "$name cut in half")
            assertEquals("font_unreadable", refused(good.copyOf(40)), "$name cut to its header")
        }
        // A damaged table list, and WOFF2 data that unpacks to garbage.
        val ttf = font("test-han.ttf").also { it[4] = 0x7F }
        assertEquals("font_unreadable", refused(ttf))
        val woff2 = font("test-han.woff2").also { for (i in it.size - 40 until it.size) it[i] = (it[i].toInt() xor 0x5A).toByte() }
        assertEquals("font_unreadable", refused(woff2))
    }

    @Test fun `random damage never escapes as anything but a refusal`() {
        val random = java.util.Random(144)
        for (name in listOf("inter-latin.ttf", "inter-latin.woff", "inter-latin.woff2", "inter-latin-hmtx.woff2", "test-han.woff2", "test-cff.otf", "test-cff2.otf")) {
            repeat(60) {
                val bytes = font(name)
                repeat(1 + random.nextInt(8)) { bytes[random.nextInt(bytes.size)] = random.nextInt(256).toByte() }
                try { FontFiles.check(bytes) } catch (_: FontFiles.Refused) {}
            }
        }
    }
}
