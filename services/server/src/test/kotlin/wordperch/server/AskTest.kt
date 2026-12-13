package wordperch.server

import kotlinx.coroutines.runBlocking
import wordperch.server.assistant.AskDraft
import wordperch.server.assistant.AskDraftMoment
import wordperch.server.assistant.AskPassage
import wordperch.server.assistant.AskScope
import wordperch.server.assistant.answerQuestion
import wordperch.server.assistant.askSubjects
import wordperch.server.assistant.echoesInstructions
import wordperch.server.assistant.endsInFragment
import wordperch.server.assistant.grounded
import wordperch.server.assistant.shortLabel
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AskTest {
    private val passages = listOf(
        AskPassage(2, "c2.xhtml", 0, 90, "Duncan Idaho, the swordmaster of House Atreides, had taught Paul to fight since he was a child."),
        AskPassage(4, "c4.xhtml", 0, 70, "The Duke sent Duncan Idaho ahead to Arrakis to win over the Fremen."),
        AskPassage(6, "c6.xhtml", 0, 60, "Duncan came back from the desert with word of the Fremen."),
        AskPassage(7, "c7.xhtml", 0, 50, "Behind him the door opened. Duncan Idaho came in."),
        AskPassage(7, "c7.xhtml", 51, 90, "Paul laughed for the first time since they landed."),
    )
    private val scope = AskScope(7, passages, emptyList())

    @Test fun findsTheNamesInAQuestion() {
        assertEquals(listOf("Duncan Idaho", "Paul"), askSubjects("Who is Duncan Idaho again, and why does Paul trust him?"))
        assertEquals(listOf("Leto"), askSubjects("Who else is loyal to Leto?"))
        assertEquals(emptyList(), askSubjects("why did that happen?"))
    }

    @Test fun answersFromThePassagesWithoutAModel() { runBlocking {
        val answer = answerQuestion(scope, "Who is Duncan Idaho again?", null, null)
        assertEquals("Duncan Idaho", answer.title)
        assertFalse(answer.written)
        assertEquals(listOf(2, 4, 6, 7), answer.moments.map { it.chapter })
        assertEquals(7, answer.upTo)
        assertTrue(answer.moments.all { m -> passages.any { it.href == m.href && m.start >= it.start && m.end <= it.end } })
    } }

    @Test fun dropsWrittenLinesThePassagesDoNotHold() { runBlocking {
        // The second fact is a spoiler the model knows from elsewhere; the passages don't hold it.
        val answer = answerQuestion(scope, "Who is Duncan Idaho again?", null) {
            AskDraft(
                title = "Duncan Idaho", subtitle = "Swordmaster of House Atreides",
                facts = listOf("Taught Paul to fight since childhood", "Dies defending Paul in the Sardaukar attack"),
                because = "Duncan taught Paul to fight.",
                moments = listOf(AskDraftMoment(0, "Teaches Paul to fight"), AskDraftMoment(2, "Returns with word of Fremen"),
                    AskDraftMoment(9, "Out of range")),
            )
        }
        assertTrue(answer.written)
        assertEquals(listOf("Taught Paul to fight since childhood"), answer.facts)
        assertEquals(listOf(2, 6), answer.moments.map { it.chapter })
    } }

    @Test fun layoutIsBoundToGroundedContentAndCannotAddActions() { runBlocking {
        val layout = "root = Stack([Trail(), Summary()])"
        suspend fun ask(lang: String, text: String) = answerQuestion(scope, "Who is Duncan Idaho again?", null) {
            AskDraft(title = "Duncan Idaho", facts = listOf(text), openUi = lang)
        }
        assertEquals(layout, ask(layout, "Taught Paul to fight since childhood").openUi)
        assertEquals(null, ask("root = Stack([Mutation()])", "Taught Paul to fight since childhood").openUi)
        assertEquals(null, ask(layout, "Unknown details from unwritten chapters").openUi)
        assertEquals(emptyList<String>(), askSubjects("Review the chapter"))
    } }

    @Test fun dropsLinesThatEchoThePromptOrEndInABrokenWord() { runBlocking {
        val answer = answerQuestion(scope, "Who is Duncan Idaho again?", null) {
            AskDraft(
                title = "Duncan Idaho", subtitle = "the thing that is being asked about",
                facts = listOf("Taught Paul to fight since childhood", "Taught Paul to fight with the wj"),
                because = "Duncan taught Paul to fight.",
                moments = emptyList(),
            )
        }
        assertTrue(answer.written)
        assertNull(answer.subtitle)
        assertEquals(listOf("Taught Paul to fight since childhood"), answer.facts)
        assertTrue(echoesInstructions("The name or thing asked about"))
        assertFalse(echoesInstructions("Swordmaster of House Atreides"))
        assertFalse(endsInFragment("Taught Paul to fight", "Duncan taught Paul to fight."))
        assertTrue(endsInFragment("sealed with old brick-colored wj", "sealed with wax the colour of old brick"))
    } }

    @Test fun saysSoWhenTheSubjectHasNotComeUpYet() { runBlocking {
        val answer = answerQuestion(scope, "Who is Chani?", null, null)
        assertNotNull(answer.empty)
        assertTrue(answer.moments.isEmpty())
    } }

    @Test fun waitsUntilTheBookIsStarted() { runBlocking {
        val answer = answerQuestion(AskScope(null, emptyList(), emptyList()), "Who is Duncan Idaho?", null, null)
        assertNull(answer.upTo)
        assertNotNull(answer.empty)
    } }

    @Test fun groundingNeedsMostContentWords() {
        val source = passages.joinToString(" ") { it.text }
        assertTrue(grounded("Sent ahead to Arrakis by the Duke", source))
        assertFalse(grounded("Betrayed by Doctor Yueh at the palace", source))
    }

    @Test fun `a long moment label ends on a whole word`() {
        assertEquals("Simon Kress lives alone in a manor house", shortLabel("Simon Kress lives alone in a manor house in the sprawling hills"))
        assertEquals("Sandkings installation", shortLabel("Sandkings installation."))
    }
}
