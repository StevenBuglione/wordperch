package wordperch.plugin.api.testing

import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import wordperch.plugin.api.Passage
import wordperch.plugin.api.ReadingAssistant
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The checks every [ReadingAssistant] plugin passes (#110), the same ones the server applies when it runs one: an id
 * and model it accepts, an honest [ReadingAssistant.ready], and a quote copied exactly from the passage for every
 * question and summary. Extend this class in the plugin's own tests and return a fresh [Subject]. Use synthetic text
 * and a stand-in for the model's service: never a real account or key.
 */
abstract class ReadingAssistantContract {
    /** One assistant under test with its stand-in service. */
    interface Subject : AutoCloseable {
        val assistant: ReadingAssistant
        /** Makes the stand-in unreachable, as when the owner's model server is down. */
        fun goOffline()
        /** Makes the next call wait for cancellation instead of answering. */
        fun stallNextCall()
        override fun close() {}
    }

    abstract fun subject(): Subject

    private val opened = mutableListOf<Subject>()
    private fun open() = subject().also { opened += it }

    @AfterTest fun closeSubjects() { opened.forEach { it.close() } }

    private val passage = Passage("chapter-1.xhtml", PASSAGE)

    @Test fun theIdAndModelAreOnesTheServerAccepts() = open().run {
        // The server ignores an assistant whose id or model doesn't match these.
        assertTrue(assistant.id.matches(Regex("[a-z0-9-]{1,40}")), "id '${assistant.id}'")
        assertTrue(assistant.model.matches(Regex("[a-zA-Z0-9_.:-]{1,80}")), "model '${assistant.model}'")
    }

    @Test fun aStudyQuestionQuotesThePassageExactly() = open().run {
        assertTrue(runBlocking { assistant.ready() })
        val question = runBlocking { assistant.studyQuestion(passage) }
        assertTrue(question.question.isNotBlank())
        assertTrue(question.quote.isNotBlank() && question.quote in PASSAGE, "the quote is an exact substring of the passage")
    }

    @Test fun aChapterSummaryQuotesThePassageExactly() = open().run {
        for (language in listOf("en", "es")) {
            val summary = runBlocking { assistant.chapterSummary(passage, language) }
            assertTrue(summary.summary.isNotBlank(), language)
            assertTrue(summary.quote.isNotBlank() && summary.quote in PASSAGE, "$language: the quote is an exact substring")
        }
    }

    @Test fun anUnreachableServiceIsNotReadyAndFailsWithoutThePassage() = open().run {
        goOffline()
        // ready() answers false rather than throwing, so the server can say the assistant is unavailable.
        assertFalse(runBlocking { assistant.ready() })
        val failure = runCatching { runBlocking { assistant.studyQuestion(passage) } }.exceptionOrNull()
        assertTrue(failure != null, "an offline assistant fails rather than inventing an answer")
        assertFalse(PASSAGE in (failure.message ?: ""), "a failure never repeats the passage")
    }

    @Test fun cancellingStopsTheCallAndLeavesTheAssistantUsable() = open().run {
        stallNextCall()
        runBlocking {
            val call = async(Dispatchers.Default, start = CoroutineStart.DEFAULT) { assistant.studyQuestion(passage) }
            delay(300)
            assertFalse(call.isCompleted, "the stalled call is still running")
            withTimeout(10_000) {
                call.cancel()
                call.join()
            }
            assertTrue(call.isCancelled)
        }
        assertNull(runCatching { runBlocking { assistant.studyQuestion(passage) } }.exceptionOrNull())
    }

    @Test fun eachCallIsIndependent() = open().run {
        // The server may call from several readers at once; one passage never leaks into another's answer.
        val other = Passage("chapter-2.xhtml", OTHER)
        val (a, b) = runBlocking {
            val first = async(Dispatchers.Default) { assistant.studyQuestion(passage) }
            val second = async(Dispatchers.Default) { assistant.studyQuestion(other) }
            first.await() to second.await()
        }
        assertTrue(a.quote in PASSAGE && a.quote !in OTHER && b.quote in OTHER && b.quote !in PASSAGE)
    }

    companion object {
        /** Synthetic text for the stand-in. */
        const val PASSAGE = "Mara left the old iron key with Jory beside the river. Then she walked home before the rain."
        const val OTHER = "The ferry crossed at dawn with a missing ledger. Nobody on board admitted to taking it."
    }
}
