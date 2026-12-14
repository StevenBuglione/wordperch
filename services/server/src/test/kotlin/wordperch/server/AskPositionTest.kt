package wordperch.server

import kotlinx.coroutines.runBlocking
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.server.assistant.AskBrief
import wordperch.server.assistant.AskPassage
import wordperch.server.assistant.AskScope
import wordperch.server.assistant.answerQuestion
import wordperch.server.assistant.askPassages
import wordperch.server.assistant.askPosition
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Questions that point at the reader's place ("what was the last chapter about") resolve to chapters before any word
 * match, and words match whole. Replays tests/fixtures/ask-position.json, an original book where "last" and "Blast"
 * turn up in chapters that have nothing to do with the latest one.
 */
class AskPositionTest {
    @Serializable private data class Chapter(val chapter: Int, val text: List<String>)
    @Serializable private data class Case(
        val question: String, val chapters: List<Int>, val ahead: Int? = null, val title: String? = null, val note: String? = null,
    )
    @Serializable private data class Pack(val pack: String, val about: String, val upTo: Int, val chapters: List<Chapter>, val cases: List<Case>)

    private val pack: Pack = Json.decodeFromString(
        generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, "tests/fixtures/ask-position.json") }.first { it.isFile }.readText(),
    )

    /** As askScope builds it: only what the reader has reached. Chapter 17 never enters the scope. */
    private val scope = AskScope(pack.upTo, pack.chapters.filter { it.chapter <= pack.upTo }.flatMap { c ->
        var at = 0
        c.text.map { line -> AskPassage(c.chapter, "c${c.chapter}.xhtml", at, at + line.length, line).also { at += line.length + 1 } }
    }, emptyList())

    @Test fun everyCaseLooksOnlyWhereTheQuestionPoints() = runBlocking {
        assertEquals("ask-position-v1", pack.pack)
        for (case in pack.cases) {
            val answer = answerQuestion(scope, case.question, null, null)
            assertEquals(case.chapters, answer.chapters, case.question)
            assertTrue(answer.chapters.all { it <= pack.upTo }, "${case.question}: never past the reader")
            if (case.chapters.isEmpty()) assertNotNull(answer.empty, case.question) else assertNull(answer.empty, case.question)
            case.ahead?.let { assertEquals("Chapter $it", answer.title, case.question) }
            case.title?.let { assertEquals(it, answer.title, case.question) }
        }
    }

    @Test fun theOwnersQuestionGetsTheLatestChaptersAndNothingElse() = runBlocking {
        val answer = answerQuestion(scope, "what the last chapter about", null, null)
        assertEquals(listOf(15, 16), answer.chapters)
        assertEquals("Chapters 15–16", answer.title)
        // Before the fix: "at last", "last night", "last minute", "put it off to last" and "Blast shutters".
        assertTrue(answer.moments.none { it.chapter in listOf(2, 3, 4, 10, 11) })
    }

    @Test fun theModelIsToldWhichChaptersThePassagesAreFrom() = runBlocking {
        var brief: AskBrief? = null
        answerQuestion(scope, "What was the last chapter about?", null) { brief = it; null }
        val sent = assertNotNull(brief)
        assertTrue("Chapters 15–16" in sent.question, sent.question)
        assertTrue(sent.excerpts.isNotEmpty())
        val latest = scope.passages.filter { it.chapter in 15..16 }.map { it.text }
        assertTrue(sent.excerpts.all { it in latest }, "only chapters 15 and 16 are sent")
    }

    @Test fun positionsResolveAgainstTheReadersPlace() {
        fun at(q: String, upTo: Int = 16) = askPosition(q, upTo)?.chapters
        assertEquals(listOf(15, 16), at("what was the last chapter about"))
        assertEquals(listOf(1), at("what was the last chapter about", upTo = 1))
        assertEquals(listOf(15), at("what happened in the previous chapter"))
        assertEquals(listOf(1), at("the chapter before this one", upTo = 1))
        assertEquals(listOf(16), at("what's this chapter about"))
        assertEquals(listOf(16), at("what's happening in the chapter I'm reading"))
        assertEquals((1..16).toList(), at("what has happened so far"))
        assertEquals(listOf(12), at("what happened in ch. 12"))
        assertEquals(listOf(12, 13, 14), at("chapters 12-14"))
        assertEquals(listOf(14, 15, 16), at("chapters 14 to 20"), "a range is cut at the reader's place")
        assertEquals(listOf(15, 16), at("the past couple of chapters"))
        assertEquals(listOf(15, 16), at("the chapter I just finished"))
        assertEquals(20, askPosition("what happens in chapter twenty", 16)?.ahead)
        assertNull(at("what happened last night"), "no chapter named")
        assertNull(at("who is Wren"))
    }

    @Test fun wordsMatchWholeAndWeakWordsNeverMatchAlone() {
        assertEquals(emptyList(), askPassages(scope, "last"))
        assertEquals(emptyList(), askPassages(scope, "What happened last?"))
        assertEquals(listOf(11), askPassages(scope, "the blast").map { it.chapter }.distinct())
        // A plural still finds its singular, and a weak word adds only beside a real match.
        assertEquals(listOf(11), askPassages(scope, "shutter").map { it.chapter }.distinct())
        assertEquals(listOf(4), askPassages(scope, "the courier who arrived last").map { it.chapter }.distinct())
    }
}
