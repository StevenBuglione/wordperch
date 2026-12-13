package wordperch.ui.screens

import wordperch.ui.screens.reader.FocusLine
import wordperch.ui.screens.reader.ReadingAxis
import wordperch.ui.screens.reader.SeekTarget
import wordperch.ui.screens.reader.pageAnchor
import wordperch.ui.screens.reader.percent
import wordperch.ui.screens.setup.ReadingWay
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class PlayerGesturesTest {
    @Test
    fun pageIsTheDefaultAndExplicitPerBookChoicesWin() {
        assertEquals("read", ReadingWay.resolve(null))
        assertEquals("read", ReadingWay.resolve("missing", "invalid"))
        assertEquals("focus", ReadingWay.resolve("focus", "invalid"))
        assertEquals("listen", ReadingWay.resolve("read", "listen"))
        assertEquals("read", ReadingWay.resolve("focus", "read"))
    }

    @Test
    fun endOfBookCanClampACitationBelowTheFirstVisibleParagraph() {
        val citation = 3 to 94
        assertEquals(citation, pageAnchor(3, 0, 48, citation, lastBlockAtScrollLimit = 3))
        assertEquals(citation, pageAnchor(2, 120, 170, citation, lastBlockAtScrollLimit = 4))
        // Scrolling back up, moving past the word or missing its block saves the new location.
        assertEquals(3 to 0, pageAnchor(3, 0, 48, citation))
        assertEquals(3 to 100, pageAnchor(3, 100, 147, citation, lastBlockAtScrollLimit = 4))
        assertEquals(2 to 1, pageAnchor(2, 1, 48, citation, lastBlockAtScrollLimit = 2))
        assertEquals(4 to 0, pageAnchor(4, 0, 99, citation, lastBlockAtScrollLimit = 4))
        assertEquals(3 to 0, pageAnchor(3, 0, 48, 3 to -1, lastBlockAtScrollLimit = 3))
    }

    @Test
    fun returningFromPageKeepsTheExactWordUntilTheReaderMovesOn() {
        val word = 3 to 94
        assertEquals(word, pageAnchor(3, 11, 116, word))
        assertEquals(word, pageAnchor(3, 94, 141, word))
        assertEquals(3 to 116, pageAnchor(3, 116, 172, word))
        assertEquals(3 to 0, pageAnchor(3, 0, 94, word))
        assertEquals(4 to 11, pageAnchor(4, 11, 116, word))
    }

    @Test
    fun longParagraphsGetTheirShareOfTheTimeline() {
        val axis = ReadingAxis(listOf(10, 80, 10))
        assertEquals(100, axis.total)
        assertEquals(0.10f, axis.fraction(1, 0))
        assertEquals(0.50f, axis.fraction(1, 40))
        assertEquals(1 to 40, axis.locate(0.50f))
        assertEquals(2 to 0, axis.locate(0.90f))
        assertEquals(2 to 9, axis.locate(1f))
    }

    @Test
    fun sectionBoundariesAndOutOfBoundsIgnoreEmptyParagraphs() {
        val axis = ReadingAxis(listOf(0, 5, 0, 0, 5, 0))
        assertEquals(1 to 0, axis.locate(-1f))
        assertEquals(4 to 0, axis.locate(0.5f))
        assertEquals(4 to 4, axis.locate(1.1f))
        assertEquals(1f, axis.fraction(52, 0))
        assertEquals(0.5f, axis.fraction(1, 15))
        assertNull(ReadingAxis(emptyList()).locate(0f))
        assertNull(ReadingAxis(listOf(0, 0)).locate(1f))
    }

    @Test
    fun aRemotePreviewOnlyCommitsOnSelect() {
        var committed: Float? = null
        val target = SeekTarget(::percent, { committed = it }, step = 0.1f)
        val point = target.advance(0.5f, 1)
        assertEquals("60%", target.label(point))
        assertEquals(0f, target.advance(0.01f, -1))
        assertEquals(1f, target.advance(0.99f, 1))
        assertNull(committed)
        target.move(point)
        assertEquals(0.6f, committed)
    }

    @Test
    fun narrationWordIndexMapsToTheSourceIncludingUnicodeAndWhitespace() {
        val line = FocusLine("  Two  🌊\n\nmore words")
        val axis = ReadingAxis(listOf(0, 4, line.words.size))
        val (paragraph, word) = requireNotNull(axis.locate(0.75f))
        assertEquals(2, paragraph)
        assertEquals(2, word)
        assertEquals("more", line.text.substring(line.start(word), line.end(word)))
    }
}
