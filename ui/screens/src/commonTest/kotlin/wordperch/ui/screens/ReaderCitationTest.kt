package wordperch.ui.screens

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import wordperch.ui.screens.tv.onLine

class ReaderCitationTest {
    @Test fun onlyMarksTheExactWordsInTheSelectedChapterOfTheSameBook() {
        val quote = "by the river"
        val text = "🌙 $quote. Again $quote."
        val start = text.lastIndexOf(quote)
        val href = "a.xhtml#$start"
        val mark = ReaderCitation("book", href, quote, null)
        assertEquals(start until start + quote.length, mark.match("book", "a.xhtml", start, text))
        assertNull(mark.match("other", "a.xhtml", start, text))
        assertNull(mark.match("book", "b.xhtml", start, text))
        assertNull(mark.match("book", "a.xhtml", text.indexOf(quote), text))
        assertNull(mark.match("book", "a.xhtml", start, text.take(start) + "by the ocean"))
        assertFalse(Route.Reader("book", "Title", href, citation = mark).toString().contains(quote))
    }

    @Test fun missingOrInconsistentBoundsNeverHighlightDifferentText() {
        for (href in listOf("a", "a#", "a#bad", "a#-1")) {
            assertNull(ReaderCitation("b", href, "moon", null).match("b", "a", 0, "moon"))
        }
        assertNull(ReaderCitation("b", "a#0", " ", 1).match("b", "a", 0, " moon"))
        assertNull(ReaderCitation("b", "a#0", "moon", 3).match("b", "a", 0, "moon"))
        assertNull(ReaderCitation("b", "a#0", "🌙".take(1), 1).match("b", "a", 0, "🌙"))
        assertNull(ReaderCitation("b", "a#1", "🌙".takeLast(1), 2).match("b", "a", 1, "🌙"))
        assertNull(ReaderCitation("b", "a#2147483647", "moon", null).match("b", "a", Int.MAX_VALUE, "moon"))
    }

    @Test fun multiParagraphMarkUsesLocalRangesAndLeavesSurroundingLinesAlone() {
        val text = "   One two\n\n  three four"
        val mark = ReaderCitation("b", "a#7", "two\n\n  three", 19).match("b", "a", 7, text)!!
        assertEquals(4..6, mark.onLine(3, 7))
        assertEquals(0..4, mark.onLine(14, 10))
        assertNull(mark.onLine(0, 7))
        assertNull(mark.onLine(19, 5))
        assertNull(mark.onLine(12, 0))
    }
}
