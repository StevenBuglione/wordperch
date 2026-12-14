package wordperch.ui.screens

import wordperch.ui.screens.reader.FocusLine
import kotlin.test.Test
import kotlin.test.assertEquals

/** A word too long for a phone even at its smallest size goes in two steps, hyphenated, keeping its offsets (#181). */
class FocusSplitTest {
    @Test
    fun aWordThatFitsStaysWhole() {
        val line = FocusLine("Notwithstanding the responsibilities.") { it.length <= 18 }
        assertEquals(listOf("Notwithstanding", "the", "responsibilities."), line.words)
    }

    @Test
    fun aLongerWordSplitsIntoHyphenatedStepsThatKeepItsOffsets() {
        val text = "the antidisestablishmentarianism of it"
        val line = FocusLine(text) { it.length <= 16 }
        // The fewest even pieces that fit with their hyphens: two of 14.
        assertEquals(listOf("the", "antidisestabli-", "shmentarianism", "of", "it"), line.words)
        // Each step's offsets are the word's own, so a place saved mid-word lands on its step.
        assertEquals(4, line.start(1))
        assertEquals(text.indexOf(" of"), line.end(2))
        assertEquals(2, line.wordAt(text.indexOf("shment")))
        assertEquals("antidisestablishmentarianism", (1..2).joinToString("") { text.substring(line.start(it), line.end(it)) })
    }

    @Test
    fun withoutALimitNothingIsSplit() {
        assertEquals(listOf("antidisestablishmentarianism"), FocusLine("antidisestablishmentarianism").words)
    }
}
