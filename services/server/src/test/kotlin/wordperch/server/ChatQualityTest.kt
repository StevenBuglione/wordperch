package wordperch.server

import kotlinx.coroutines.runBlocking
import wordperch.server.assistant.AskAnswer
import wordperch.server.assistant.AskBrief
import wordperch.server.assistant.ReadingIntent
import wordperch.server.assistant.answerInProse
import wordperch.server.assistant.answerQuestion
import wordperch.server.assistant.askParts
import wordperch.server.assistant.builtParts
import wordperch.server.assistant.planReading
import wordperch.server.providers.ContractTasks
import wordperch.study.AiPart
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The planned fallback (#215) against every chat quality case, two ways: with no model at all, where the answer is the
 * passages' own sentences, and with a scripted model that writes in prose from exactly what it was sent, citing each
 * excerpt as [n]. Retrieval decides both, so a case fails here when the planner reads the wrong chapters.
 */
class ChatQualityTest {
    private val pack = ChatQuality.pack
    private val scope = ChatQuality.scope
    private val chapterOf = Regex("""^From Chapter (\d+):""")

    /** What the reader sees in the thread for [answer]: its words, its citations, and the chapter of each quiz question. */
    private fun shown(question: String, answer: AskAnswer): ChatQuality.Answer {
        val parts = builtParts(question, scope)
        val thread = askParts(answer.copy(parts = parts))
        val text = thread.parts.filterIsInstance<AiPart.Text>().joinToString("\n") { it.text }
        val quiz = parts.filter { it.kind == "quiz" }.flatMap { it.quiz }.map { q ->
            chapterOf.find(q.explain)?.groupValues?.get(1)?.toInt() ?: -1
        }
        return ChatQuality.Answer(text, answer.moments.map { it.chapter }, quiz)
    }

    private fun failures(path: String, answer: (ChatQuality.Case) -> ChatQuality.Answer) = pack.cases.flatMap { case ->
        ChatQuality.check(case, answer(case)).map { "$path ${case.id}: $it" }
    }

    @Test fun thePackIsTheChatQualityPack() {
        assertEquals("chat-quality-v1", pack.pack)
        assertEquals(setOf("summary", "person", "why", "quiz"), pack.cases.map { it.intent }.toSet())
    }

    @Test fun thePlannerReadsEachCaseAsItsIntent() {
        for (case in pack.cases) {
            val plan = planReading(scope, case.question)!!
            assertEquals(ReadingIntent.valueOf(case.intent.uppercase()), plan.intent, case.id)
            assertEquals(case.ahead, plan.ahead, case.id)
        }
    }

    @Test fun everyCasePassesWithNoModel() = runBlocking {
        val failed = failures("no model") { case -> shown(case.question, runBlocking { answerQuestion(scope, case.question, null, null) }) }
        assertTrue(failed.isEmpty(), failed.joinToString("\n"))
    }

    @Test fun everyCasePassesWithAModelThatWritesProse() = runBlocking {
        val briefs = HashMap<String, AskBrief>()
        val failed = failures("prose") { case ->
            val answer = runBlocking {
                answerInProse(scope, case.question, null) { brief ->
                    briefs[case.id] = brief
                    // A faithful model: one sentence from each excerpt it was sent, each cited.
                    ContractTasks.Prose(brief.excerpts.mapIndexed { i, e -> e.substringBefore(". ").trimEnd('.') + ". [${i + 1}]" }.joinToString(" "), "")
                }
            }
            shown(case.question, answer)
        }
        assertTrue(failed.isEmpty(), failed.joinToString("\n"))
        // The model only sees excerpts, so it is told which chapters "the last chapter" means.
        for (id in listOf("last-chapter", "last-chapter-as-typed")) assertTrue("Chapters 15–16" in briefs.getValue(id).question, id)
        // Nothing is sent for a quiz, a chapter still ahead or someone not met yet.
        for (id in listOf("quiz-chapter", "quiz-latest", "quiz-ahead", "who-is-unmet")) assertTrue(id !in briefs, "$id sent a brief")
    }
}
