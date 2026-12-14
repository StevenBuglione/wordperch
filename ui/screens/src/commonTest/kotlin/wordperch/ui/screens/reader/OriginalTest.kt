package wordperch.ui.screens.reader

import kotlin.test.Test
import kotlin.test.assertEquals
import wordperch.client.PdfLayout
import wordperch.client.PdfPage
import wordperch.client.PdfWord
import wordperch.client.PdfWords
import kotlin.test.assertNull

/** How a PDF's original pages are chosen, placed and zoomed (#124). */
class OriginalTest {
    private val widths = listOf(480, 720, 1080, 1440, 2160)

    @Test fun theSmallestDrawingThatCoversTheScreenIsAskedFor() {
        assertEquals(480, pageWidth(widths, 300f))
        assertEquals(1080, pageWidth(widths, 1080f))
        assertEquals(1440, pageWidth(widths, 1081f))
        assertEquals(2160, pageWidth(widths, 5000f))
        assertEquals(720, pageWidth(listOf(1080, 720), 700f))
    }

    @Test fun aPlaceInTheTextFallsOnThePageItIsPrintedOn() {
        val layout = PdfLayout(true, widths, listOf(
            PdfPage(612f, 792f, "pdf-pages-0001-0003", 0),
            PdfPage(612f, 792f, "pdf-pages-0001-0003", 900),
            PdfPage(612f, 792f, "pdf-pages-0001-0003", 1800),
            PdfPage(612f, 792f, "pdf-pages-0004-0004", 0),
        ))
        assertEquals(0, pageOf(layout, "pdf-pages-0001-0003", 0))
        assertEquals(1, pageOf(layout, "pdf-pages-0001-0003", 1200))
        assertEquals(2, pageOf(layout, "pdf-pages-0001-0003", 99999))
        assertEquals(3, pageOf(layout, "pdf-pages-0004-0004", 40))
        assertEquals(0, pageOf(layout, "somewhere-else", 40))
        assertEquals(0, pageOf(layout, null, 0))
    }

    @Test fun selectStepsTheZoomThenReturnsToTheWholePage() {
        assertEquals(listOf(1.5f, 2f, 3f, 1f), generateSequence(1f) { nextZoom(it) }.drop(1).take(4).toList())
    }

    @Test fun aZoomedPageNeverLeavesTheScreen() {
        assertEquals(0f, clampPan(300f, 800f, 1000f))
        assertEquals(500f, clampPan(900f, 2000f, 1000f))
        assertEquals(-500f, clampPan(-900f, 2000f, 1000f))
        assertEquals(120f, clampPan(120f, 2000f, 1000f))
    }

    // "The keeper wound the light-" / "house clock." on two lines; "house" is the second half of "lighthouse".
    private val words = listOf(
        PdfWord(0, 3, 0.10f, 0.10f, 0.05f, 0.02f, "The"),
        PdfWord(4, 10, 0.16f, 0.10f, 0.08f, 0.02f, "keeper"),
        PdfWord(11, 16, 0.25f, 0.10f, 0.07f, 0.02f, "wound"),
        PdfWord(17, 22, 0.33f, 0.10f, 0.06f, 0.02f, "light"),
        PdfWord(22, 27, 0.10f, 0.13f, 0.06f, 0.02f, "house"),
        PdfWord(28, 34, 0.17f, 0.13f, 0.07f, 0.02f, "clock."),
    )
    private val page = PdfWords("pdf-pages-0001-0002", words)

    @Test fun aHighlightIsOneBoxForEachLineItCovers() {
        val boxes = markBoxes(page, "pdf-pages-0001-0002", 4, 27)
        assertEquals(2, boxes.size)
        assertEquals(0.16f, boxes[0].x)
        assertEquals(0.39f, boxes[0].x + boxes[0].w, 0.0001f)
        assertEquals(0.10f, boxes[1].x)
        assertEquals(emptyList(), markBoxes(page, "another-chapter", 4, 27))
        assertEquals(emptyList(), markBoxes(page, "pdf-pages-0001-0002", 40, 50))
    }

    @Test fun theWordUnderTheFingerIsChosenOrTheNearestOne() {
        assertEquals(1, wordAt(words, 0.2f, 0.11f))
        // Past the end of the first line, the last word on it rather than one on the next line.
        assertEquals(3, wordAt(words, 0.6f, 0.11f))
        assertEquals(4, wordAt(words, 0.05f, 0.14f))
        assertNull(wordAt(emptyList(), 0.5f, 0.5f))
    }

    @Test fun chosenWordsAreAPassageOfTheText() {
        assertEquals(PagePassage(11, 34, "wound lighthouse clock."), passage(words, 5, 2))
        assertEquals(PagePassage(0, 3, "The"), passage(words, 0, 0))
    }

    @Test fun aBookmarkSitsOnItsPageAtItsLine() {
        val layout = PdfLayout(true, widths, listOf(PdfPage(612f, 792f, "a", 0), PdfPage(612f, 792f, "a", 28), PdfPage(612f, 792f, "b", 0)))
        assertEquals(0.10f, bookmarkDepth(layout, 0, page.copy(href = "a"), "a", 11))
        assertNull(bookmarkDepth(layout, 0, page.copy(href = "a"), "a", 30))
        assertEquals(0f, bookmarkDepth(layout, 1, null, "a", 30))
        assertNull(bookmarkDepth(layout, 2, null, "a", 30))
        // A scan's bookmark is the page and how far down it.
        val scan = PdfLayout(false, widths, listOf(PdfPage(612f, 792f, "pdf-page-0001", 0), PdfPage(612f, 792f, "pdf-page-0002", 0)))
        assertEquals(0.45f, bookmarkDepth(scan, 1, null, "pdf-page-0002", 4_500))
        assertNull(bookmarkDepth(scan, 0, null, "pdf-page-0002", 4_500))
        assertEquals(("pdf-page-0002" to 2_500) to "Page 2", bookmarkHere(scan, 1, null, 0.25f))
    }

    @Test fun aBookmarkMadeOnAPageStartsAtTheLineAtTheTop() {
        val layout = PdfLayout(true, widths, listOf(PdfPage(612f, 792f, "pdf-pages-0001-0002", 0)))
        assertEquals(("pdf-pages-0001-0002" to 0) to "The keeper wound lighthouse clock.", bookmarkHere(layout, 0, page, 0f))
        assertEquals(("pdf-pages-0001-0002" to 22) to "house clock.", bookmarkHere(layout, 0, page, 0.125f))
        assertEquals(("pdf-pages-0001-0002" to 0) to "Page 1", bookmarkHere(layout, 0, PdfWords("pdf-pages-0001-0002", emptyList()), 0.5f))
    }
}
