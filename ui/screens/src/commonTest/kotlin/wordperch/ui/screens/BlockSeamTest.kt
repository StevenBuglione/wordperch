package wordperch.ui.screens

import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import wordperch.client.BlockDescriptor
import wordperch.ui.screens.reader.Passage
import wordperch.ui.screens.reader.blockParagraphs
import wordperch.ui.screens.reader.paragraphs

/** The server cuts a section into blocks by length; paragraphs still read whole across the cuts. */
class BlockSeamTest {
    private fun cut(text: String, vararg at: Int): List<BlockDescriptor> {
        val edges = listOf(0) + at.toList() + text.length
        return edges.zipWithNext().mapIndexed { i, (a, b) -> BlockDescriptor("b$i", "ch1.xhtml", 0, a, b, "") }
    }
    private fun texts(text: String, blocks: List<BlockDescriptor>) = blocks.associate { it.id to text.substring(it.start, it.end) }
    private fun List<Passage>.shape() = map { Triple(it.start, it.end, it.text) }
    private fun whole(text: String) = paragraphs(BlockDescriptor("all", "ch1.xhtml", 0, 0, text.length, ""), text).shape()
    private fun joined(blocks: List<BlockDescriptor>, texts: Map<String, String>) =
        blocks.indices.flatMap { blockParagraphs(blocks, it, texts).orEmpty() }.shape()

    @Test fun aCutInsideAWordLeavesTheParagraphWhole() {
        val text = "By noon the ferry had gone.\n\nHe found a dry seat inside the empty ferry office.\n\nThe rain stopped."
        val blocks = cut(text, text.indexOf("empty") + 1)
        val shown = texts(text, blocks)
        assertEquals(listOf("By noon the ferry had gone.", "He found a dry seat inside the empty ferry office."),
            blockParagraphs(blocks, 0, shown)!!.map { it.text })
        assertEquals(listOf("The rain stopped."), blockParagraphs(blocks, 1, shown)!!.map { it.text })
        assertEquals(whole(text), joined(blocks, shown))
    }

    @Test fun aCutBetweenTheTwoLinesOfABreakStartsTheNextParagraph() {
        val text = "First.\n\nSecond."
        val blocks = cut(text, text.indexOf('\n') + 1)
        val shown = texts(text, blocks)
        assertEquals(listOf("First."), blockParagraphs(blocks, 0, shown)!!.map { it.text })
        assertEquals(listOf("Second."), blockParagraphs(blocks, 1, shown)!!.map { it.text })
    }

    @Test fun aParagraphLongerThanABlockBelongsToTheBlockItBeganIn() {
        val text = "Short.\n\n" + "word ".repeat(40).trim() + "\n\nEnd."
        val blocks = cut(text, 20, 60, 100)
        val shown = texts(text, blocks)
        assertTrue(blockParagraphs(blocks, 1, shown)!!.isEmpty())
        assertTrue(blockParagraphs(blocks, 2, shown)!!.isEmpty())
        assertEquals(whole(text), joined(blocks, shown))
    }

    @Test fun beforeTheNextBlockArrivesTheParagraphEndsWhereTheBlockDoes() {
        val text = "One two three.\n\nFour five six."
        val blocks = cut(text, text.indexOf("five"))
        val partial = texts(text, blocks) - "b1"
        assertEquals("Four ", text.substring(blockParagraphs(blocks, 0, partial)!!.last().start, blocks[0].end))
        assertEquals("Four", blockParagraphs(blocks, 0, partial)!!.last().text)
    }

    @Test fun anyCutsGiveTheSameParagraphsAsTheWholeSection() {
        val random = Random(121)
        val words = listOf("ferry", "reeds", "lantern", "map", "the", "a", "island", "quiet", "\n", " ")
        repeat(300) {
            val text = buildString {
                repeat(random.nextInt(3, 12)) {
                    if (random.nextInt(5) == 0) append("  ")
                    repeat(random.nextInt(1, 30)) { append(words.random(random)); append(' ') }
                    append(listOf("\n\n", "\n \n", "\n\n\n", "\n").random(random))
                }
            }
            val at = (1 until text.length).shuffled(random).take(random.nextInt(1, 6)).sorted().toIntArray()
            val blocks = cut(text, *at)
            assertEquals(whole(text), joined(blocks, texts(text, blocks)), "cuts ${at.toList()} in ${text.replace("\n", "⏎")}")
        }
    }
}
