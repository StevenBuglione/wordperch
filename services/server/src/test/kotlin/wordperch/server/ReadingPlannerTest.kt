package wordperch.server

import wordperch.server.assistant.chapterPassages
import wordperch.server.assistant.readChapters
import wordperch.server.assistant.searchRead
import wordperch.server.assistant.wholeWord
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The planner's building blocks, which the agent's book tools share (#215), on the chat quality book. */
class ReadingPlannerTest {
    private val scope = ChatQuality.scope

    @Test fun wordsMatchInTheirCommonFormsButNeverInsideAnother() {
        val vote = wholeWord("vote")
        for (form in listOf("vote", "votes", "voted", "voting")) assertTrue(vote.containsMatchIn("they $form now"), form)
        assertTrue(wholeWord("voted").containsMatchIn("a vote to sell"))
        assertTrue(wholeWord("close").containsMatchIn("closed the shutters"))
        assertTrue(wholeWord("shutter").containsMatchIn("Blast shutters"))
        assertFalse(wholeWord("last").containsMatchIn("the Blast shutters"))
        assertFalse(wholeWord("Imre", ignoreCase = false).containsMatchIn("imre"))
    }

    @Test fun theChapterToolsStopAtTheReadersPlace() {
        assertEquals((1..16).toList(), readChapters(scope).map { it.chapter })
        assertTrue(readChapters(scope).single { it.current }.chapter == 16)
        assertTrue(chapterPassages(scope, 16).isNotEmpty())
        assertEquals(emptyList(), chapterPassages(scope, 17))
        assertEquals(emptyList(), chapterPassages(scope, 0))
    }

    @Test fun searchReadsOnlyWhatWasRead() {
        assertEquals(emptyList(), searchRead(scope, "Harlan"))
        assertEquals(listOf(8, 9), searchRead(scope, "voting").map { it.chapter }.distinct())
        assertEquals(listOf(15), searchRead(scope, "rope", within = setOf(15, 16)).map { it.chapter }.distinct())
    }
}
