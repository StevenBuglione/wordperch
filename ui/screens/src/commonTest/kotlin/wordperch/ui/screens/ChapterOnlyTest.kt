package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.client.BlockDescriptor
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.reader.bookLine
import wordperch.ui.screens.reader.chapterEndLabel
import wordperch.ui.screens.reader.chapterFraction
import wordperch.ui.screens.reader.chapterBrief
import wordperch.ui.screens.reader.chapterLine
import wordperch.ui.screens.reader.chapterRange
import wordperch.ui.screens.reader.seekInChapter
import kotlin.test.Test
import kotlin.test.assertEquals

/** Each reading mode keeps to one chapter (#181): its bar and scrubber cover only the chapter on screen. */
class ChapterOnlyTest {
    private fun block(id: String, href: String, start: Int, end: Int) = BlockDescriptor(id, href, 0, start, end, "")
    private val blocks = listOf(
        block("a1", "c6.xhtml", 0, 3_000),
        block("b1", "c7.xhtml", 0, 1_000), block("b2", "c7.xhtml", 1_000, 3_000), block("b3", "c7.xhtml", 3_000, 4_000),
        block("c1", "c8.xhtml", 0, 5_000),
    )

    @Test
    fun aChapterIsItsRunOfBlocks() {
        assertEquals(1..3, chapterRange(blocks, 2))
        assertEquals(0..0, chapterRange(blocks, 0))
        assertEquals(4..4, chapterRange(blocks, 4))
    }

    @Test
    fun theBarCoversTheChapterOnly() {
        val ch7 = chapterRange(blocks, 1)
        assertEquals(0f, chapterFraction(blocks, ch7, 0))
        assertEquals(0.5f, chapterFraction(blocks, ch7, 2_000))
        assertEquals(1f, chapterFraction(blocks, ch7, 4_000))
    }

    @Test
    fun aScrubNeverLeavesTheChapter() {
        val ch7 = chapterRange(blocks, 2)
        assertEquals(1 to 0, seekInChapter(blocks, ch7, 0f))
        assertEquals(2 to 2_000, seekInChapter(blocks, ch7, 0.5f))
        // The far end, and past it, land on the chapter's last character, never the next chapter.
        for (f in listOf(1f, 1.4f)) {
            val (i, offset) = seekInChapter(blocks, ch7, f)!!
            assertEquals("c7.xhtml", blocks[i].href)
            assertEquals(3 to 3_999, i to offset)
        }
        val (before, _) = seekInChapter(blocks, ch7, -0.3f)!!
        assertEquals("c7.xhtml", blocks[before].href)
    }

    @Test
    fun theProgressLineReadsTheSameInEveryMode() = runTest {
        Words.load(UiLocale("en"))
        // The popover and Contents name the chapter; the bar's optional label keeps to "34% · 12 min" (#73).
        assertEquals("Chapter 34% · 12 min left", chapterLine(0.345f, 12))
        assertEquals("Chapter 98% · Under a minute left", chapterLine(0.98f, 0))
        assertEquals("Chapter 34%", chapterLine(0.345f, null))
        assertEquals("34% · 12 min", chapterBrief(0.345f, 12))
        assertEquals("98% · <1 min", chapterBrief(0.98f, 0))
        assertEquals("Book 21% · 6 h 40 m", bookLine(0.215f, 400))
        assertEquals("Book 21% · 45 min", bookLine(0.215f, 45))
        assertEquals("End of Chapter 7 · The Banquet", chapterEndLabel(7, "The Banquet"))
        assertEquals("End of Chapter 7", chapterEndLabel(7, null))
    }
}
