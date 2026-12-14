package wordperch.ui.screens.reader

import kotlin.test.Test
import kotlin.test.assertEquals
import wordperch.client.PdfLayout
import wordperch.client.PdfPage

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
}
