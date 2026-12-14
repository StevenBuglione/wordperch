package wordperch.server

import kotlinx.serialization.json.*
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.*
import wordperch.server.assistant.*
import wordperch.server.library.recapScope
import wordperch.study.*

/** The personal recap's scope (#61) over tests/fixtures/recap-timeline.json: repeated names, a gap, out-of-order events. */
class RecapTimelineTest {
    private val fixture = Json.parseToJsonElement(Files.readString(
        Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/recap-timeline.json"))).jsonObject
    private val upTo = fixture.getValue("upTo").jsonPrimitive.int
    private val expect = fixture.getValue("expect").jsonObject

    /** Every chapter, chapter 6 included, so the checks below prove nothing past the reader's place is used. */
    private val passages = fixture.getValue("chapters").jsonArray.flatMapIndexed { i, chapter ->
        val href = chapter.jsonObject.getValue("href").jsonPrimitive.content
        var at = 0
        chapter.jsonObject.getValue("paragraphs").jsonArray.map { it.jsonPrimitive.content }.map { text ->
            AskPassage(i + 1, href, at, at + text.length, text).also { at += text.length + 1 }
        }
    }
    private val scope = AskScope(upTo, passages, emptyList())
    private val completions = fixture.getValue("completions").jsonArray.map {
        it.jsonObject.getValue("href").jsonPrimitive.content to it.jsonObject.getValue("at").jsonPrimitive.long
    }

    private fun boundary(name: String) = expect.getValue(name).jsonObject.let {
        RecapBoundary(it.getValue("from").jsonPrimitive.int, it.getValue("to").jsonPrimitive.int, it.getValue("title").jsonPrimitive.content)
    }

    @Test fun theLatestSittingStartsAtItsLowestChapterAndIgnoresAnythingAhead() {
        val scopes = recapScopes(scope, completions)
        assertEquals(boundary("since"), scopes.since)
        assertEquals(boundary("current"), scopes.current)
        assertEquals(upTo, scopes.upTo)
        assertEquals(expect.getValue("people").jsonArray.map { it.jsonPrimitive.content }, scopes.people.take(2))
        assertFalse("Maran" in scopes.people, "a name seen once is not offered as a perspective")
    }

    @Test fun aSittingNeedsTimesAndEndsAtAGap() {
        assertNull(latestSitting(listOf(1 to 0L, 2 to 0L), 5), "coverage without a time is no sitting")
        assertEquals(2, latestSitting(listOf(1 to 0L, 2 to 50_000L, 3 to 50_000L + SITTING_GAP_SECONDS), 5))
        assertEquals(4, latestSitting(listOf(2 to 0L, 4 to 50_000L + SITTING_GAP_SECONDS + 1), 5))
        assertEquals(3, latestSitting(listOf(3 to 10L, 6 to 20L), 5), "a chapter past the place is ignored")
        assertNull(recapScopes(AskScope(null, emptyList(), emptyList()), completions).since)
    }

    @Test fun chapterTitlesComeFromTheOpeningLineOnly() {
        assertEquals("The Crossing", chapterTitle(scope, 5))
        assertEquals("Maran's Debt", chapterTitle(scope, 2))
        val prose = AskScope(1, listOf(AskPassage(1, "p.xhtml", 0, 40, "Mild rain fell on the quay all morning.")), emptyList())
        assertNull(chapterTitle(prose, 1), "a chapter that opens with prose has no title")
        val bare = AskScope(1, listOf(AskPassage(1, "p.xhtml", 0, 3, "XII")), emptyList())
        assertNull(chapterTitle(bare, 1))
        val plain = AskScope(1, listOf(AskPassage(1, "p.xhtml", 0, 11, "Mild Winter")), emptyList())
        assertEquals("Mild Winter", chapterTitle(plain, 1))
    }

    @Test fun sinceLastReadCoversOnlyThatStretchAndNeverPastThePlace() {
        val from = recapScopes(scope, completions).since!!.from
        for (depth in listOf("quick", "standard", "deep")) {
            val sources = studySources(scope, StudyRequest("recap", depth = depth, from = from))
            assertTrue(sources.isNotEmpty())
            assertTrue(sources.all { it.chapter in from..upTo }, "$depth: ${sources.map { it.chapter }}")
            assertFalse(sources.any { "secret ending" in it.quote })
            // In the book's own order, whatever order the chapters were finished in.
            assertEquals(sources.sortedWith(compareBy({ it.chapter }, { it.start })), sources)
        }
        assertTrue(studySources(scope, StudyRequest("recap", from = upTo + 1)).isEmpty())
        assertTrue(studySources(scope, StudyRequest("recap", from = 0)).isEmpty())
    }

    @Test fun onePersonsSideFollowsOnlyTheirOwnName() {
        val sources = studySources(scope, StudyRequest("recap", depth = "deep", person = "Mara"))
        assertEquals(expect.getValue("maraChapters").jsonArray.map { it.jsonPrimitive.int }, sources.map { it.chapter }.distinct())
        assertTrue(sources.all { Regex("\\bMara\\b").containsMatchIn(it.quote) })
        assertFalse(sources.any { "Maran owed" in it.quote }, "Maran is someone else")
        val page = buildStudyPage(StudyRequest("recap", person = "Mara"), upTo, sources, null, StudyRecord())
        assertEquals("Mara", page.person)
        assertTrue(page.valid())
        assertTrue(page.blocks.any { it.kind == "Timeline" })
        val nobody = buildStudyPage(StudyRequest("recap", person = "Quill"), upTo,
            studySources(scope, StudyRequest("recap", person = "Quill")), null, StudyRecord())
        assertEquals("Nothing you’ve read so far names Quill. Try the book’s own order.", nobody.message)
    }

    @Test fun unsupportedLinesAreCountedAsNotShownAndNeverRendered() {
        val from = recapScopes(scope, completions).since!!.from
        val request = StudyRequest("recap", from = from)
        val sources = studySources(scope, request)
        val ledger = sources.indexOfFirst { "ledger open" in it.quote }
        assertTrue(ledger >= 0)
        val page = buildStudyPage(request, upTo, sources, StudyDraft(listOf(
            StudyLine(ledger, "Recap", "Mara found the ledger open where the salt was written."),
            StudyLine(ledger, "Recap", "Mara burns the ledger and marries Maran."),
            StudyLine(40, "Recap", "Tamsin was a smuggler all along."),
        )), StudyRecord())
        assertEquals(2, page.withheld)
        assertEquals(from, page.from)
        assertTrue(page.valid())
        assertFalse(page.blocks.any { "marries" in it.text || "smuggler" in it.text })
        assertFalse(page.copy(withheld = -1).valid())
        assertFalse(page.copy(from = upTo).valid(), "every source must lie inside the recap's own stretch")
    }

    @Test fun aSavedMomentKeepsItsScope() {
        val page = StudyPage("recap", upTo, from = 3, person = "Mara")
        assertEquals("Recap of chapters 3–5, following Mara", page.recapScope())
        assertEquals("Recap of chapter 5", page.copy(from = 5, person = null).recapScope())
        assertEquals("Recap of chapters 1–5, following Mara", page.copy(from = null).recapScope())
        assertNull(StudyPage("recap", upTo).recapScope(), "a recap of everything read needs no note")
        assertNull(StudyPage("explain", upTo, from = 3).recapScope())
    }
}
