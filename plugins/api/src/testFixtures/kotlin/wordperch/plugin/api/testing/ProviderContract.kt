package wordperch.plugin.api.testing

import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.Draft
import wordperch.plugin.api.Execution
import wordperch.plugin.api.Grounding
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.SignInMethod
import wordperch.plugin.api.StudySpec
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.TaskRequest

/**
 * The checks every AI provider passes before core registers it (#96, #71). Extend this class in the provider's own
 * tests and return a fresh [Subject] from [subject]. Use synthetic text and stand-ins for the provider's program or
 * service: never a real account, key or kept lab profile.
 *
 * These checks cover the provider's side of the boundary. Core's own policy (who may ask, from which surface, the
 * fence, consent, one task per reader, receipts) is tested in the server.
 */
abstract class ProviderContract {
    /** One provider under test with its stand-in upstream. */
    interface Subject : AutoCloseable {
        val provider: IntelligenceProvider
        /** Synthetic text the stand-in can explain, with grounded evidence. */
        val passage: String
        /** A code the stand-in's sign-in accepts. Null when readers have no sign-in. */
        val goodCode: String?
        /** A code in the right shape that the stand-in refuses. */
        val refusedCode: String?
        /** Makes the next task wait for cancellation instead of answering. */
        fun stallNextRun()
        /** For a device-code sign-in: makes the provider refuse the next sign-in, as when the reader denies it. */
        fun refuseNextSignIn() {}
        override fun close() {}
    }

    abstract fun subject(): Subject

    private val opened = mutableListOf<Subject>()
    private fun open() = subject().also { opened += it }

    @AfterTest fun closeSubjects() { opened.forEach { it.close() } }

    private val Subject.declaration get() = provider.declaration
    private fun Subject.request(reader: String, task: String = "explain") = TaskRequest(reader, task, listOf(passage))
    private fun Subject.perReader() = declaration.account.perReader
    private fun Subject.deviceCode() = declaration.recipe?.signIn == SignInMethod.DEVICE_CODE

    private fun failure(action: suspend () -> Unit): ProviderFailure =
        assertFailsWith<ProviderFailure> { runBlocking { action() } }

    /** Signs [reader] in with the stand-in's own flow, when readers have accounts. */
    private fun Subject.connect(reader: String) {
        val accounts = provider.accounts ?: return
        runBlocking {
            val signIn = accounts.beginSignIn(reader)
            assertTrue(signIn.authorizeUrl.startsWith("https://"), "sign-in opens the provider's own https page")
            if (deviceCode()) {
                // The reader types the shown code at the provider and pastes nothing back.
                assertTrue(!signIn.userCode.isNullOrBlank(), "a device sign-in shows a code")
                assertEquals(AccountStatus.CONNECTED, signIn.submit(signIn.prepare("")))
            } else {
                assertEquals(null, signIn.userCode)
                assertEquals(AccountStatus.CONNECTED, signIn.submit(signIn.prepare(goodCode!!)))
            }
        }
    }

    @Test fun theDeclarationIsCompleteAndConsistent() = open().run {
        assertEquals(emptyList(), declaration.problems())
        assertEquals(declaration.account.perReader, provider.accounts != null, "reader accounts exactly when each reader has one")
        assertEquals(declaration.execution == Execution.HARNESS, declaration.recipe != null, "a recipe exactly for a harness")
        if (perReader() && !deviceCode()) {
            assertNotNull(goodCode, "a per-reader provider needs a stand-in sign-in")
            assertNotNull(refusedCode)
        }
    }

    @Test fun anUndeclaredTaskIsRefusedBeforeAnythingRuns() = open().run {
        connect("reader-a")
        val undeclared = TaskCapability.TASKS - declaration.tasks.map { it.task }.toSet()
        for (task in undeclared) {
            assertEquals(ProviderProblem.UNSUPPORTED, failure { provider.run(request("reader-a", task)) }.problem, task)
        }
    }

    @Test fun aSignedOutReaderRunsNothing() = open().run {
        if (!perReader()) return@run
        val refused = failure { provider.run(request("reader-a")) }
        assertEquals(ProviderProblem.SIGNED_OUT, refused.problem)
        assertFalse(passage in (refused.detail ?: "") || passage in (refused.message ?: ""))
        assertEquals(AccountStatus.SIGNED_OUT, runBlocking { provider.accounts!!.status("reader-a") })
    }

    @Test fun eachReaderUsesOnlyTheirOwnAccount() = open().run {
        if (!perReader()) return@run
        val accounts = provider.accounts!!
        connect("reader-a")
        assertEquals(AccountStatus.SIGNED_OUT, runBlocking { accounts.status("reader-b") })
        runBlocking { provider.run(request("reader-a")) }
        assertEquals(ProviderProblem.SIGNED_OUT, failure { provider.run(request("reader-b")) }.problem)
        connect("reader-b")
        // Disconnecting one reader leaves the other connected.
        assertEquals(Disconnection.REMOVED, runBlocking { accounts.disconnect("reader-a") })
        assertEquals(AccountStatus.SIGNED_OUT, runBlocking { accounts.status("reader-a") })
        assertEquals(AccountStatus.CONNECTED, runBlocking { accounts.status("reader-b") })
        assertEquals(ProviderProblem.SIGNED_OUT, failure { provider.run(request("reader-a")) }.problem)
        // Disconnecting a reader who never connected is not an error.
        assertEquals(Disconnection.REMOVED, runBlocking { accounts.disconnect("reader-c") })
    }

    @Test fun aSecondLineOrRefusedCodeNeverConnectsAndIsNeverRepeated() = open().run {
        if (!perReader()) return@run
        val accounts = provider.accounts!!
        if (deviceCode()) {
            // Nothing pasted is ever passed on, and a sign-in the provider refuses never connects.
            val signIn = runBlocking { accounts.beginSignIn("reader-a") }
            val pasted = failure { signIn.prepare("pasted-text\nsecond-line") }
            assertEquals(ProviderProblem.SIGN_IN_CODE_FORMAT, pasted.problem)
            assertFalse("pasted-text" in (pasted.detail ?: ""))
            signIn.cancel()
            refuseNextSignIn()
            val refused = runBlocking { accounts.beginSignIn("reader-a") }
            assertEquals(ProviderProblem.SIGN_IN_FAILED, failure { refused.submit(refused.prepare("")) }.problem)
            assertEquals(AccountStatus.SIGNED_OUT, runBlocking { accounts.status("reader-a") })
            return@run
        }
        val signIn = runBlocking { accounts.beginSignIn("reader-a") }
        val twoLines = failure { signIn.prepare(goodCode + "\nsecond-line") }
        assertEquals(ProviderProblem.SIGN_IN_CODE_FORMAT, twoLines.problem)
        assertFalse(goodCode!! in (twoLines.detail ?: ""), "a refused code is not repeated")
        val refused = failure { signIn.submit(signIn.prepare(refusedCode!!)) }
        assertEquals(ProviderProblem.SIGN_IN_FAILED, refused.problem)
        assertFalse(refusedCode!! in (refused.detail ?: ""))
        assertEquals(AccountStatus.SIGNED_OUT, runBlocking { accounts.status("reader-a") })
    }

    @Test fun anExplanationCitesThePassage() = open().run {
        if (declaration.tasks.none { it.task == "explain" }) return@run
        connect("reader-a")
        val draft = runBlocking { provider.run(request("reader-a")) }.draft
        assertTrue(draft is Draft.Explanation)
        assertTrue(draft.evidence.isNotBlank() && draft.evidence in passage, "evidence is an exact substring of the passage")
        assertTrue(draft.meaning.isNotBlank())
    }

    /**
     * The request a declared task needs, about [passage]: a question for Ask, a subject for X-Ray, a word for Word and
     * a study set for recap, quiz and Explain with a lens. Null for a task with no structured draft to check here.
     */
    private fun Subject.formatRequest(reader: String, task: String): TaskRequest? {
        val subject = Regex("[A-Z][a-z]+").find(passage)?.value ?: "it"
        val word = Regex("[a-z]{4,}").find(passage)?.value ?: passage.trim().substringBefore(' ')
        return when (task) {
            "ask" -> TaskRequest(reader, task, listOf(passage), question = "What happens here?")
            "xray" -> TaskRequest(reader, task, listOf(passage), question = "Who is $subject?", subject = subject)
            "word" -> TaskRequest(reader, task, listOf(passage), word = word)
            "recap" -> TaskRequest(reader, task, listOf(passage), study = StudySpec("recap", 5, depth = "quick"))
            "quiz" -> TaskRequest(reader, task, listOf(passage), study = StudySpec("quiz", 2))
            else -> null
        }
    }

    /**
     * Every format the provider declares comes back as its own draft, cited only to the passage it was given, and
     * passes core's [Grounding] check with nothing removed. A study set comes back as one, or is refused as unsupported.
     */
    @Test fun eachDeclaredFormatIsGroundedInThePassage() = open().run {
        connect("reader-a")
        val requests = declaration.tasks.mapNotNull { formatRequest("reader-a", it.task) } +
            listOfNotNull(TaskRequest("reader-a", "explain", listOf(passage), study = StudySpec("explain", 2, lens = "meaning"))
                .takeIf { declaration.tasks.any { it.task == "explain" } })
        for (request in requests) {
            // Study sets are optional; a provider without them refuses before anything runs.
            val draft = if (request.study == null) runBlocking { provider.run(request) }.draft else {
                val result = runCatching { runBlocking { provider.run(request) } }
                val refused = result.exceptionOrNull()
                if (refused is ProviderFailure && refused.problem == ProviderProblem.UNSUPPORTED) continue
                result.getOrThrow().draft
            }
            val label = request.task + if (request.study != null) " set" else ""
            val grounded = Grounding.check(request, draft)
            when (draft) {
                is Draft.Answer -> {
                    assertEquals("ask", request.task, label)
                    assertTrue(draft.title.isNotBlank() && draft.because.isNotBlank(), label)
                    assertTrue(draft.citations.isNotEmpty(), "$label cites a passage")
                    assertEquals(draft.citations.size, (grounded as Draft.Answer).citations.size, "$label cites only real passages")
                }
                is Draft.Entity -> {
                    assertEquals("xray", request.task, label)
                    assertTrue(draft.name.isNotBlank() && draft.description.isNotBlank(), label)
                    assertTrue(draft.citations.isNotEmpty(), "$label cites a passage")
                    assertEquals(draft.citations.size, (grounded as Draft.Entity).citations.size, "$label cites only real passages")
                }
                is Draft.Definition -> {
                    assertEquals("word", request.task, label)
                    assertTrue(draft.definition.isNotBlank(), label)
                }
                is Draft.StudySet -> {
                    assertTrue(request.study != null, label)
                    assertTrue(draft.items.isNotEmpty() && draft.items.all { it.point.isNotBlank() }, label)
                    val kept = (grounded as Draft.StudySet).items
                    assertEquals(draft.items.size, kept.size, "$label items name real passages")
                    assertEquals(draft.items.map { it.quote.trim() }, kept.map { it.quote }, "$label quotes come from the passage")
                }
                else -> throw AssertionError("$label returned ${draft::class.simpleName}")
            }
        }
    }

    @Test fun cancellingStopsTheTaskAndLeavesTheProviderUsable() = open().run {
        connect("reader-a")
        stallNextRun()
        runBlocking {
            val task = async(Dispatchers.Default, start = CoroutineStart.DEFAULT) { provider.run(request("reader-a")) }
            kotlinx.coroutines.delay(300)
            assertFalse(task.isCompleted, "the stalled task is still running")
            withTimeout(10_000) {
                task.cancel()
                task.join()
            }
            assertTrue(task.isCancelled)
        }
        assertNull(runCatching { runBlocking { provider.run(request("reader-a")) } }.exceptionOrNull())
    }
}
