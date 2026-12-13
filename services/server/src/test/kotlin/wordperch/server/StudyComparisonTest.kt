package wordperch.server

import java.util.UUID
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.library.ReaderFailure
import wordperch.study.*
import kotlin.test.*

class StudyComparisonTest {
    @get:Rule val directory = TemporaryFolder()
    private fun scenario(enabled: Boolean = true, test: suspend IntelligenceFixture.() -> Unit) = runBlocking {
        IntelligenceFixture(directory.root.toPath(), comparisons = enabled).use {
            it.allow(true, it.alternate)
            withTimeout(15_000) { it.test() }
        }
    }
    private fun id() = UUID.randomUUID().toString()
    private fun explain() = StudyRequest("explain", noteId = "none", operationId = id())
    private val IntelligenceFixture.both get() = models + alternate
    private suspend fun IntelligenceFixture.prepare(input: StudyRequest = explain()) =
        library.prepareStudy(reader, false, "book", input, both)
    private suspend fun IntelligenceFixture.finish(plan: PreparedStudy) =
        library.runStudy(reader, false, "book", StudyRun(plan.operationId, plan.preparationId), both).complete()
    private fun IntelligenceFixture.compare(first: PreparedStudy) =
        explain().copy(choice = alternate.choiceId, compareTo = first.operationId)

    @Test fun eachAnswerHasItsOwnOperationAndReceiptsAndNoCrossFeeding() = scenario {
        val first = prepare()
        assertTrue(first.comparisonAllowed)
        val original = finish(first)
        val input = compare(first)
        val second = prepare(input)
        val selected = library.intelligence(reader, false, both).models.single { it.id == alternate.choiceId }
        assertTrue(second.approvedComparison(input, first, original, selected))
        assertFalse(second.automaticFor(input) || second.comparisonAllowed)
        assertEquals(1, calls.size)
        reply = """{"items":[{"source":0,"component":"Meaning","point":"Jory promised to keep the lantern lit until morning."}]}"""
        val answer = finish(second)
        assertTrue(answer.blocks.any { it.ai })
        assertEquals(original.sources, answer.sources)
        assertEquals(answer, finish(second))
        assertEquals(original, library.restoreStudy(reader, false, "book", StudyRun(first.operationId, first.preparationId), both))
        assertEquals(answer, library.restoreStudy(reader, false, "book", StudyRun(second.operationId, second.preparationId), both))
        assertEquals(2, calls.size)
        assertFalse(calls.last().contains(original.blocks.first { it.ai }.text))
        assertFalse(calls.last().contains(first.operationId) || calls.last().contains("secret-notebook"))
        val receipts = library.modelUsage(reader)
        assertEquals(setOf("fixture", "alternate"), receipts.map { it.model }.toSet())
        assertEquals(2, receipts.size)
        assertTrue(receipts.all { it.state == "completed" })
        val replay = prepare(input.copy(operationId = id()))
        assertEquals(second.answerModel(), replay.cachedModel)
        assertTrue(finish(replay).cached)
        assertEquals(2, library.modelUsage(reader).size)
        assertFailsWith<ReaderFailure> { prepare(compare(second).copy(choice = provider.choiceId)) }
        val saved = listOf(first to original, second to answer).map { (plan, page) ->
            val index = page.blocks.indexOfFirst { it.canSave(page.mode) }
            val note = library.saveParagraph(reader, false, "book", StudySave(plan.operationId, index, "note"))
            val entry = library.notebook(reader, false, null, null).notes.single { it.id == note.noteId }
            assertEquals(page.blocks[index].text + "\n\n#explanation", entry.body)
            assertEquals(page.sources[page.blocks[index].sources.single()].quote, entry.quote)
            entry.id
        }
        assertEquals(2, saved.distinct().size)
    }

    @Test fun recapRejectsChangedEvidenceAndHonorsCancellationBeforeAnySecondDispatch() = scenario {
        val request = StudyRequest("recap", operationId = id())
        val first = prepare(request)
        assertTrue(finish(first).blocks.any { it.ai })
        val next = request.copy(operationId = id(), compareTo = first.operationId, choice = alternate.choiceId)
        val cancelled = prepare(next)
        library.studyOperation(reader, false, cancelled.operationId, true)
        assertFailsWith<ReaderFailure> { finish(cancelled) }
        val second = prepare(next.copy(operationId = id()))
        store.transaction { db ->
            db.createStatement().use { it.execute("DELETE FROM confirmed_reading_range WHERE principal_id='one'") }
        }
        assertFailsWith<ReaderFailure> { finish(second) }
        assertFailsWith<ReaderFailure> { prepare(next.copy(operationId = id())) }
        assertEquals(1, calls.size)
    }

    @Test fun legacyOrDisabledComparisonCannotDispatch() = scenario(false) {
        val first = prepare()
        finish(first)
        assertFalse(first.comparisonAllowed)
        assertFailsWith<ReaderFailure> { prepare(compare(first)) }
        assertEquals(1, calls.size)
    }

    @Test fun requiresCompletedSameSessionExactRecipeAndDifferentExplicitModel() = scenario {
        val plan = prepare()
        val next = compare(plan)
        assertFailsWith<ReaderFailure> { prepare(next) }
        finish(plan)
        for (bad in listOf(next.copy(compareTo = id()), next.copy(choice = "auto"), next.copy(choice = null),
            next.copy(choice = "source"), next.copy(choice = provider.choiceId), next.copy(mode = "quiz"),
            next.copy(depth = "deep"), next.copy(chapter = 1), next.copy(lens = "context"), next.copy(noteId = "ntwo"))) {
            assertFailsWith<ReaderFailure> { prepare(bad) }
        }
        assertFailsWith<ReaderFailure> { library.study(reader, false, "book", next, both) }
        assertFailsWith<ReaderFailure> { library.prepareStudy(tv, true, "book", next, both) }
        assertFailsWith<ReaderFailure> { library.prepareStudy(other, false, "book", next, both) }
        assertEquals(1, calls.size)
    }

    @Test fun revokeOriginalAtDispatchAndRespectBookPrivacy() = scenario {
        val first = prepare()
        finish(first)
        val second = prepare(compare(first))
        onPin = { allow(false) }
        assertFailsWith<ReaderFailure> { finish(second) }
        assertEquals(1, calls.size)
        onPin = {}
        allow(true)
        library.bookPrivacy(reader, "book", BookPrivacy(0, true))
        val private = prepare()
        assertFalse(private.comparisonAllowed)
        finish(private)
        assertFailsWith<ReaderFailure> { prepare(compare(private)) }
    }

    @Test fun latePrivacyChangeAndUnusableFirstAnswerKeepComparisonClosed() = scenario {
        reply = "unusable"
        val failed = prepare()
        assertTrue(finish(failed).blocks.none { it.ai })
        assertFailsWith<ReaderFailure> { prepare(compare(failed)) }
        reply = null
        val first = prepare()
        finish(first)
        val second = prepare(compare(first))
        onChat = { store.transaction { db ->
            wordperch.server.providers.Intelligence.setPrivacy(db, "one", "book", BookPrivacy(0, true))
        } }
        assertFailsWith<ReaderFailure> { finish(second) }
        assertEquals(1, library.modelUsage(reader).count { it.state == "completed" })
    }

    @Test fun rankingIsOptInAndDoesNotOverrideExplicitChoicesOrDisplayPrivacy() = scenario {
        val prefs = IntelligencePreferences(favorites = listOf(alternate.choiceId, provider.choiceId))
        library.intelligence(reader, false, both, change = IntelligenceChange(0, prefs))
        assertEquals(provider.choiceId, prepare().modelId)
        library.intelligence(reader, false, both, change = IntelligenceChange(1, prefs.copy(rankFavorites = true)))
        assertEquals(alternate.choiceId, prepare().modelId)
        assertEquals(provider.choiceId, prepare(explain().copy(choice = provider.choiceId)).modelId)
        val display = library.intelligence(tv, true, both)
        assertEquals(alternate.choiceId, display.automaticModelId)
        assertTrue(display.settings.favorites.isEmpty())
        allow(false, alternate)
        assertEquals(provider.choiceId, prepare().modelId)
        assertFailsWith<ReaderFailure> { prepare(explain().copy(choice = alternate.choiceId)) }
        assertTrue(calls.isEmpty())
    }
}
