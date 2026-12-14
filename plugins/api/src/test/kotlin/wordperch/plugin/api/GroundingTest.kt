package wordperch.plugin.api

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** Prose answers (#215) pass the same one grounding check as every other draft. */
class GroundingTest {
    private val ask = TaskRequest("reader", "ask", listOf("Mara left the key with Jory.", "Then she walked home."),
        question = "Who has the key?", prose = true)

    private fun check(text: String) = (Grounding.check(ask, Draft.Prose(text, " thought ")) as Draft.Prose)

    @Test fun proseKeepsItsWordsAndOnlyMarkersForPassagesItWasGiven() {
        assertEquals("Jory has it [1], and Mara walked home [2].", check("Jory has it [1], and Mara walked home [2].").text)
        assertEquals("Jory has it [1].", check("Jory has it [1] [9].").text)
        assertEquals("thought", check("Jory [1]").reasoning)
        // No markers at all stands: "the passages don't say" cites nothing.
        assertEquals("The passages don't say.", check("The passages don't say.").text)
    }

    @Test fun proseThatSaysNothingOrCitesOnlyWhatItWasNotGivenFails() {
        for (text in listOf("", "   ", "Jory has it [7], by the river [12].")) {
            assertEquals(ProviderProblem.FAILED, assertFailsWith<ProviderFailure>(text) { check(text) }.problem)
        }
    }

    @Test fun onlyAskAnswersInProse() {
        assertFailsWith<IllegalArgumentException> { TaskRequest("reader", "word", listOf("x"), word = "x", prose = true) }
        assertEquals(listOf("only Ask answers in prose, not 'word'"), TaskCapability("word", prose = true).problems())
    }
}
