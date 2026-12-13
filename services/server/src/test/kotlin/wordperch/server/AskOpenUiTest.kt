package wordperch.server

import kotlinx.coroutines.runBlocking
import kotlin.test.*
import wordperch.server.assistant.*
import wordperch.server.library.ReaderNote

class AskOpenUiTest {
    @Test fun realParserResolvesFieldsAndSafeAnswerComposition() {
        assertEquals(listOf("Thought", "Tags"), ReadingUi.forms["note"])
        assertEquals(listOf("Question", "Answer", "Tags"), ReadingUi.forms["card"])
        assertEquals(listOf("Idea", "Reason", "Tags"), ReadingUi.forms["reflection"])
        for (lang in answerLayouts) assertTrue(ReadingUi.answer(lang).isNotEmpty(), lang)
        assertEquals(listOf("Compare", "Summary"), ReadingUi.answer("root=Stack([Compare(), Summary()])"))
        for (s in listOf("Mutation()", "Recall()", "Sources(), Sources()", "Link(\"http://test\")", "NewField()"))
            assertTrue(ReadingUi.answer("root = Stack([Summary(), $s])").isEmpty())
        assertTrue(ReadingUi.answer("root = Stack([Summary(), Sources()])\nextra = Mutation()").isEmpty())
    }

    @Test fun neitherQuestionsNorPrivateAnnotationsCanSubstantiateAClaim(): Unit = runBlocking {
        val quote = "The lighthouse stood empty."
        val body = "The lighthouse keeper sailed toward distant islands."
        val n = ReaderNote("n", "book", "c2", 0, quote.length, quote, body, 2, 0, 0)
        val scope = AskScope(2, listOf(AskPassage(2, "c2", 0, quote.length, quote)), listOf(n))
        val premise = "The lighthouse burned during a winter snowstorm."
        val prior = "The lighthouse collapsed after severe flooding."
        var called = false
        val result = answerQuestion(scope, "Did this happen? $premise", prior) {
            called = true
            assertEquals(listOf(quote), it.excerpts)
            AskDraft("The lighthouse", facts = listOf(body, premise, prior))
        }
        assertTrue(called)
        assertFalse(result.written)
        assertTrue(result.facts.isEmpty())
    }

    @Test fun onlyTheReadersInScopeTextIsSentForExplanation(): Unit = runBlocking {
        val quote = "The lighthouse stood empty."
        val n = ReaderNote("n", "book", "c2", 0, quote.length, quote, "Private journal.", 2, 0, 0)
        val earlier = AskPassage(1, "c1", 0, 34, "A lighthouse stood above the sea.")
        val saved = AskPassage(2, "c2", 0, quote.length, quote)
        val future = AskPassage(3, "c3", 0, 20, "A spoiler.")
        val scope = AskScope(3, listOf(earlier, saved, future), listOf(n))
        var sent = emptyList<String>()
        val a = explainNote(scope, "n", "Explain this passage") {
            assertTrue(it.excerpts.none { text -> n.body in text })
            sent = it.excerpts
            AskDraft("The lighthouse", facts = listOf(quote), openUi = "root = Stack([Summary(), Compare()])")
        }
        assertEquals(listOf(quote, earlier.text), sent)
        assertEquals(listOf("Summary", "Compare"), a.components)
        assertEquals("c2", a.moments.last().href)
        assertEquals(listOf(1, 2), a.chapters)
        assertNotNull(explainNote(scope, "other", "Explain", null).empty)
        assertNotNull(explainNote(AskScope(1, listOf(earlier), listOf(n)), n.id, "Explain", null).empty)
        assertNotNull(explainNote(AskScope(2, listOf(saved), listOf(n.copy(quote = "A forgery"))), n.id, "Explain", null).empty)
    }
}
