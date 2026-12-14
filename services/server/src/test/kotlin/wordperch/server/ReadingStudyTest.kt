package wordperch.server

import wordperch.server.providers.completedItems
import kotlin.test.*
import wordperch.server.assistant.*
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ReaderNote
import wordperch.study.*

class ReadingStudyTest {
    private val passages = listOf(
        "Mara left the old iron key with Jory by the river.",
        "Jory promised Mara he would keep the lantern lit until morning.",
        "The river flooded the first floor of the wooden house.",
        "Mara climbed the stairs to save the small lantern.",
        "Jory saw the lantern and brought his boat to the steps.",
        "The secret ending no one should see.",
    ).mapIndexed { i, line -> AskPassage(1 + i / 2, "book.xhtml", i * 100, i * 100 + line.length, line) }
    private val scope = AskScope(3, passages.take(5), emptyList())
    private val req = StudyRequest("quiz")
    private val source = studySources(scope, req)
    private val page = buildStudyPage(req, 3, source, null, StudyRecord()).copy(session = "here")

    @Test fun chapterAndPartialReadingStayBounded() {
        val ch = studySources(scope, StudyRequest(chapter = 2))
        assertEquals(listOf(2, 2), ch.map { it.chapter })
        assertTrue(studySources(scope, StudyRequest(chapter = 4)).isEmpty())
        assertFalse(source.any { "ending" in it.quote })
        assertFalse(page.authorized(AskScope(1, passages.take(2), emptyList())))
        assertTrue(page.authorized(scope))
        assertFalse(page.copy(blocks = listOf(StudyBlock("OpenUrl", listOf(0)))).valid())
        assertFailsWith<IllegalArgumentException> { ReadingUi.compose(listOf(StudyBlock("OpenUrl", listOf(0))), emptyList()) }
    }

    @Test fun neverSendNoteTextOrUnplacedHighlights() {
        val p = passages[3]
        val note = ReaderNote("n", "book", p.href, p.start, p.end, p.text, "private body", 2, 10, 10)
        val explain = StudyRequest("explain", noteId = "n")
        val safe = studySources(AskScope(3, passages, listOf(note)), explain)
        assertEquals(note.quote, safe.last().quote)
        assertFalse(safe.any { "private" in it.quote || it.chapter > 2 })
        assertTrue(studySources(AskScope(3, passages, listOf(note.copy(placement = "review"))), explain).isEmpty())
    }

    @Test fun rejectUnsupportedClaimsAndUnknownSources() {
        val result = buildStudyPage(StudyRequest(), 3, source, StudyDraft(listOf(
            StudyLine(44, "Recap", "Mara left the old iron key."),
            StudyLine(0, "Recap", "Zane invents a starship."),
            StudyLine(0, "Recap", "Mara left the iron key with Jory."),
        )), StudyRecord())
        assertEquals(1, result.blocks.count { it.ai })
        assertTrue(result.valid())
        assertEquals(0, result.blocks.first().sources.single())
    }

    @Test fun explanationKeepsOnlyVerbatimDetailWhenTheInterpretationIsUnsupported() {
        val request = StudyRequest("explain", noteId = "n")
        val line = StudyLine(0, "Meaning", "The unknown captain flew into space.", answer = "old iron key")
        val page = buildStudyPage(request, 1, source.take(1), StudyDraft(listOf(line)), StudyRecord())
        assertEquals("Detail", page.blocks.first().kind)
        assertEquals("old iron key", page.blocks.first().text)
        assertFalse(page.copy(blocks = listOf(page.blocks.first().copy(text = "wrong citation"))).valid())
        assertTrue(page.blocks.none { "captain" in it.text })
    }

    @Test fun streamPublishesOnlyCompleteItems() {
        val start = """{"items":[{"component":"Recap","source":0,"point":"A closing }"""
        assertNull(completedItems(start))
        val whole = start + """ brace."},"""
        assertEquals("A closing } brace.", completedItems(whole)?.items?.single()?.point)
        assertNull(completedItems("""{"items":[{"source":0},"""))
    }

    @Test fun quizRequiresAnExactAnswerAndDoesNotInventReasons() {
        val s = listOf(StudySource(1, "a", 0, 49, "At noon the wind changed and the market emptied."))
        val cause = StudyLine(0, "Motivation", "The wind changed.", "Why did the wind change at noon?", "market emptied")
        val invented = cause.copy(prompt = "When did the wind change?", answer = "midnight")
        val good = invented.copy(answer = "At noon")
        val all = challenges(s, listOf(cause, invented, good), 10, StudyRecord(), 0)
        assertEquals(listOf("At noon"), all.single { it.ai }.options)
        assertEquals("Recall", all.single { it.ai }.kind)
    }

    @Test fun missingWordsAreAnsweredFromAWordBankWhenThePassagesAllowIt() {
        val gaps = challenges(source, emptyList(), 12, StudyRecord(), 0).filter { it.kind in setOf("Choice", "Cloze") }
        assertTrue(gaps.isNotEmpty())
        assertTrue(gaps.all { it.kind == "Choice" && it.options.size >= 3 && "_____" in it.prompt }, gaps.toString())
        val quote = "Wren rang the harbour bell before dawn."
        val lone = listOf(StudySource(1, "one.xhtml", 0, quote.length, quote))
        assertEquals(listOf("Cloze"), challenges(lone, emptyList(), 12, StudyRecord(), 0)
            .filter { it.kind in setOf("Choice", "Cloze") }.map { it.kind })
    }

    @Test fun fiveVariedQuestionsAndAnIdempotentHandoff() {
        assertEquals(5, page.questions.size)
        assertTrue(page.questions.map { it.kind }.distinct().size >= 3)
        val initial = StudyHistory(active = page)
        val q = page.questions.first()
        val input = StudyRequest("grade", session = page.session, picks = q.correct)
        val (next, graded) = initial.answer(input)
        assertEquals(listOf(true), graded.results)
        assertEquals(next, next.answer(input).first)
        assertFailsWith<ReaderFailure> { initial.answer(input.copy(index = 1)) }
        assertFailsWith<ReaderFailure> { initial.answer(input.copy(session = "someone-else")) }
        var history = next
        page.questions.drop(1).forEachIndexed { i, item ->
            history = history.answer(input.copy(index = i + 1, picks = item.correct)).first
        }
        assertNull(history.active)
        assertEquals(listOf("5/5"), history.record.recent)
    }
}
