package wordperch.ui.screens.reader

import wordperch.client.MemoryStore
import wordperch.client.PdfLayout
import wordperch.client.PdfPage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** How a comic's pages make screens, which way they turn, and what a series keeps (#125). */
class ComicTest {
    private fun page(i: Int, wide: Boolean = false) = PdfPage(if (wide) 960f else 480f, 720f, "comic-page-" + (i + 1).toString().padStart(4, '0'), 0)

    @Test fun oneScreenAPageWhenSingle() {
        val pages = List(4) { page(it) }
        assertEquals(listOf(listOf(0), listOf(1), listOf(2), listOf(3)), comicViews(pages, two = false))
    }

    @Test fun twoPagesPairAfterTheCoverAndASpreadIsAlone() {
        // The ten-page fixture: the fifth page is a spread.
        val pages = List(10) { page(it, wide = it == 4) }
        assertEquals(
            listOf(listOf(0), listOf(1, 2), listOf(3), listOf(4), listOf(5, 6), listOf(7, 8), listOf(9)),
            comicViews(pages, two = true),
        )
        // Page 4, left without a partner by the spread after it, stays alone rather than pairing across the spread.
        assertEquals(2, viewOf(comicViews(pages, two = true), 3))
        assertEquals(4, viewOf(comicViews(pages, two = true), 6))
    }

    @Test fun aSpreadIsWiderThanTall() {
        assertTrue(isSpread(page(0, wide = true)))
        assertFalse(isSpread(page(0)))
        assertFalse(isSpread(PdfPage(500f, 480f, "x", 0)))
    }

    @Test fun tapsAndArrowsTurnTheWayTheComicReads() {
        assertEquals(-1, tapSide(10f, 300f))
        assertEquals(0, tapSide(150f, 300f))
        assertEquals(1, tapSide(290f, 300f))
        // Left to right, the right side goes on; right to left, the left side does.
        assertEquals(1, turnFor(1, rtl = false))
        assertEquals(-1, turnFor(-1, rtl = false))
        assertEquals(1, turnFor(-1, rtl = true))
        assertEquals(-1, turnFor(1, rtl = true))
        assertEquals(0, turnFor(0, rtl = true))
    }

    @Test fun aSeriesKeepsItsDirectionAndLayoutOnThisDevice() {
        val store = MemoryStore()
        val layout = PdfLayout(false, listOf(480), List(3) { page(it) }, comic = true, direction = "rtl", series = "Lantern Alley")
        val key = comicKey(layout, "book-1")
        assertEquals("series:lantern alley", key)
        assertEquals("book:book-2", comicKey(layout.copy(series = null), "book-2"))

        val prefs = ComicPrefs(store, key, layout.direction)
        // The file's direction, until the reader picks one.
        assertTrue(prefs.rtl)
        assertEquals("two", prefs.layout(wide = true))
        assertEquals("single", prefs.layout(wide = false))
        prefs.direction("ltr")
        prefs.layout("scroll")
        // Another issue of the same series opens as the reader left it.
        val again = ComicPrefs(store, comicKey(layout.copy(direction = "rtl"), "book-9"), "rtl")
        assertFalse(again.rtl)
        assertEquals("scroll", again.layout(wide = true))
        // Another series keeps its own.
        val other = ComicPrefs(store, "series:sky harbor", "ltr")
        assertEquals("two", other.layout(wide = true))
    }
}
