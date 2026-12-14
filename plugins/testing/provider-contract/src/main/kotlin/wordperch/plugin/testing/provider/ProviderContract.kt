package wordperch.plugin.testing.provider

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
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.Draft
import wordperch.plugin.api.Execution
import wordperch.plugin.api.Grounding
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.ModelSource
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.SignInMethod
import wordperch.plugin.api.StudySpec
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult

/**
 * The checks every AI provider passes before core registers it (#96, #71). Extend this class in the provider's own
 * tests and return a fresh [Subject] from [subject]. Use synthetic text and stand-ins for the provider's program or
 * service: never a real account, key or kept lab profile. docs/v2.0/intelligence/provider-plugins.md lists each rule
 * and the check here that enforces it.
 *
 * These checks cover the provider's side of the boundary. Core's own policy (who may ask, from which surface, the
 * fence, consent, one task per reader, receipts) is tested in the server.
 *
 * Some checks steer the stand-in: count what reached it, make it answer badly, limit it, cut it off or revoke a key.
 * A subject drives each [Steer] its provider applies to, or waives it in [Subject.waived] with the reason its stand-in
 * can't. [everySteeredCheckIsDrivenOrWaived] fails for a subject that does neither, so a new provider can't skip one
 * silently.
 */
abstract class ProviderContract {
    /** The checks that steer the stand-in, each driven by the [Subject] member of the same purpose. */
    enum class Steer {
        /** [Subject.sent]: what reached the stand-in, so a refusal can be shown to send nothing. */
        COUNT,
        /** [Subject.ungroundNextAnswer]: an answer that quotes text not in the passage. */
        UNGROUNDED,
        /** [Subject.limitUpstream]: an upstream that can't write the declared formats. */
        LIMITED,
        /** [Subject.interruptNextAnswer]: a reply cut off after the request was sent. */
        INTERRUPTED,
        /** [Subject.revoke]: a reader's key or sign-in withdrawn at the provider. Only for per-reader accounts. */
        REVOKED,
    }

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

        /** How many task requests reached the stand-in's model since the subject opened. */
        val sent: Int get() = throw UnsupportedOperationException()
        /** Makes the stand-in's next answer quote text that isn't in the passage. */
        fun ungroundNextAnswer(): Unit = throw UnsupportedOperationException()
        /**
         * Makes the stand-in unable to write the declared formats: an endpoint whose output limit is too short or that
         * has no structured output, a model that isn't the pinned one, or one that isn't ready.
         */
        fun limitUpstream(): Unit = throw UnsupportedOperationException()
        /** Makes the stand-in take the next request and then drop the connection before the answer is complete. */
        fun interruptNextAnswer(): Unit = throw UnsupportedOperationException()
        /** Withdraws [reader]'s key or sign-in at the stand-in, without telling the provider. */
        fun revoke(reader: String): Unit = throw UnsupportedOperationException()

        /** Every secret the stand-in uses besides the codes, such as a synthetic key. None may reach a log or a result. */
        val secrets: List<String> get() = emptyList()
        /**
         * The addresses the subject pointed the provider at: a local provider's configured address, or the loopback
         * address of a remote provider's stand-in. A task may report these as destinations besides its declared hosts.
         * The provider's own tests check that its real address is one it declares.
         */
        val configuredHosts: List<String> get() = emptyList()
        /** The steered checks this subject's stand-in can't drive, each with the reason. Keep it empty when you can. */
        val waived: Map<Steer, String> get() = emptyMap()

        override fun close() {}
    }

    abstract fun subject(): Subject

    private val opened = mutableListOf<Subject>()
    private val watch = SecretWatch()
    private fun open() = subject().also { opened += it }

    @AfterTest fun closeSubjects() {
        try {
            watch.check(opened.flatMap { listOfNotNull(it.goodCode, it.refusedCode) + it.secrets })
        } finally {
            watch.close()
            opened.forEach { it.close() }
        }
    }

    private val Subject.declaration get() = provider.declaration
    private fun Subject.request(reader: String, task: String = "explain") = TaskRequest(reader, task, listOf(passage))
    private fun Subject.perReader() = declaration.account.perReader
    private fun Subject.deviceCode() = declaration.recipe?.signIn == SignInMethod.DEVICE_CODE
    private fun Subject.steers(steer: Steer) = steer !in waived && (steer != Steer.REVOKED || perReader())
    private fun Subject.countedSent(): Int? = if (steers(Steer.COUNT)) sent else null

    /** The first single-draft task the provider declares, as the request it needs. */
    private fun Subject.firstTask(reader: String) = declaration.tasks.firstNotNullOf { formatRequest(reader, it.task, single = true) }

    private fun failure(action: suspend () -> Unit): ProviderFailure =
        assertFailsWith<ProviderFailure> { runBlocking { action() } }.also { watch.saw(it) }

    private fun Subject.runTask(request: TaskRequest): TaskResult = runBlocking { provider.run(request) }.also { seen(it) }

    /** Records a result's text for the secrets check. */
    private fun seen(result: TaskResult) {
        val usage = result.usage
        watch.saw(fields(result.draft), usage.model, usage.reference, usage.currency, usage.destinations)
    }

    /** The text a draft carries, field by field. */
    private fun fields(value: Any): String = value.javaClass.declaredFields.filterNot { java.lang.reflect.Modifier.isStatic(it.modifiers) }
        .joinToString(" ") { field ->
            field.isAccessible = true
            when (val v = field.get(value)) {
                is List<*> -> v.joinToString(" ") { item -> if (item is String) item else item?.let(::fields).orEmpty() }
                null -> ""
                else -> v.toString()
            }
        }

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

    @Test fun theDeclarationIsCompleteAndConsistent(): Unit = open().run {
        assertEquals(emptyList(), declaration.problems())
        assertEquals(declaration.account.perReader, provider.accounts != null, "reader accounts exactly when each reader has one")
        assertEquals(declaration.execution == Execution.HARNESS, declaration.recipe != null, "a recipe exactly for a harness")
        assertTrue(declaration.tasks.all { it.task in TaskCapability.TASKS }, "a text provider declares reading tasks only")
        if (perReader() && !deviceCode()) {
            assertNotNull(goodCode, "a per-reader provider needs a stand-in sign-in")
            assertNotNull(refusedCode)
        }
    }

    @Test fun everySteeredCheckIsDrivenOrWaived(): Unit = open().run {
        for ((steer, reason) in waived) assertTrue(reason.length >= 12, "waiving $steer needs a reason")
        for (steer in Steer.entries.filter { steers(it) }) {
            val driven = open()
            val result = runCatching {
                when (steer) {
                    Steer.COUNT -> driven.sent
                    Steer.UNGROUNDED -> driven.ungroundNextAnswer()
                    Steer.LIMITED -> driven.limitUpstream()
                    Steer.INTERRUPTED -> driven.interruptNextAnswer()
                    Steer.REVOKED -> driven.revoke("reader-a")
                }
            }
            assertFalse(result.exceptionOrNull() is UnsupportedOperationException,
                "the subject neither drives $steer nor waives it with a reason")
        }
    }

    @Test fun anUndeclaredTaskIsRefusedBeforeAnythingRuns(): Unit = open().run {
        connect("reader-a")
        val before = countedSent()
        // A text provider refuses the modality tasks too, the live conversation included.
        val undeclared = TaskCapability.TASKS + TaskCapability.MODALITY_TASKS.keys - declaration.tasks.map { it.task }.toSet()
        for (task in undeclared) {
            assertEquals(ProviderProblem.UNSUPPORTED, failure { provider.run(request("reader-a", task)) }.problem, task)
        }
        assertEquals(before, countedSent(), "nothing was sent")
    }

    /** Core draws every provider's badge and name itself, from what the declaration registers (#202). */
    @Test fun theProviderIsBrandedForCoreToDraw(): Unit = open().run {
        val branding = assertNotNull(declaration.branding, "declare the provider's branding")
        // Its problems include: a monogram core can draw, a site the provider declares, and a carrying program only
        // for a harness.
        assertEquals(emptyList(), branding.problems(declaration))
        assertTrue(branding.name(declaration.label).startsWith(declaration.label), "the provider's own name comes first")
    }

    /**
     * The models it lists are ones it serves (#202): where they come from is declared, listing sends nothing, each one runs
     * when named for a task it runs, and refuses the tasks it doesn't, before anything is sent.
     */
    @Test fun theModelsItListsAreOnesItServes(): Unit = open().run {
        val discovery = assertNotNull(declaration.models, "declare where the models come from")
        connect("reader-a")
        val declared = declaration.tasks.map { it.task }
        val before = countedSent()
        val listed = runBlocking { provider.models("reader-a") }
        assertEquals(before, countedSent(), "listing models sends nothing")
        watch.saw(listed.map { it.id }, listed.map { it.label })
        for (model in listed) assertEquals(emptyList(), model.problems(declared), model.id)
        assertEquals(listed.size, listed.map { it.id }.toSet().size, "each model is listed once")
        when (discovery.source) {
            ModelSource.DEFAULT -> assertTrue(listed.isEmpty(), "a provider's own default lists no models")
            ModelSource.DECLARED -> assertEquals(discovery.models, listed, "exactly the declared models")
            ModelSource.CONFIGURED -> assertEquals(1, listed.size, "exactly the model this server names")
            ModelSource.ACCOUNT -> assertTrue(listed.isNotEmpty(), "a connected account lists its models")
        }
        for (model in listed.take(3)) {
            val runs = model.tasks.ifEmpty { declared }
            val request = runs.firstNotNullOfOrNull { formatRequest("reader-a", it, single = true) } ?: continue
            runTask(named(request, model.id))
            val other = (declared - runs.toSet()).firstNotNullOfOrNull { formatRequest("reader-a", it, single = true) } ?: continue
            val sent = countedSent()
            assertEquals(ProviderProblem.UNSUPPORTED, failure { provider.run(named(other, model.id)) }.problem, "${model.id} ${other.task}")
            assertEquals(sent, countedSent(), "a task the model doesn't run sends nothing")
        }
    }

    /** An account's own model list needs that reader's sign-in or key, and listing it for a signed-out reader sends nothing. */
    @Test fun aSignedOutReaderListsNoAccountModels(): Unit = open().run {
        if (declaration.models?.source != ModelSource.ACCOUNT) return@run
        val before = countedSent()
        assertEquals(ProviderProblem.SIGNED_OUT, failure { provider.models("reader-a") }.problem)
        assertEquals(before, countedSent())
    }

    private fun named(request: TaskRequest, model: String) = TaskRequest(request.reader, request.task, request.passages,
        model = model, question = request.question, subject = request.subject, word = request.word)

    @Test fun aModelTheProviderDoesNotServeIsRefusedBeforeAnythingRuns(): Unit = open().run {
        connect("reader-a")
        val before = countedSent()
        val request = firstTask("reader-a")
        val other = TaskRequest(request.reader, request.task, request.passages, model = "unknown/model-0",
            question = request.question, subject = request.subject, word = request.word)
        assertEquals(ProviderProblem.UNSUPPORTED, failure { provider.run(other) }.problem)
        assertEquals(before, countedSent(), "nothing was sent")
    }

    @Test fun aSignedOutReaderRunsNothing(): Unit = open().run {
        if (!perReader()) return@run
        val before = countedSent()
        val refused = failure { provider.run(request("reader-a")) }
        assertEquals(ProviderProblem.SIGNED_OUT, refused.problem)
        assertFalse(passage in (refused.detail ?: "") || passage in (refused.message ?: ""))
        assertEquals(AccountStatus.SIGNED_OUT, runBlocking { provider.accounts!!.status("reader-a") })
        assertEquals(before, countedSent(), "nothing was sent")
    }

    @Test fun eachReaderUsesOnlyTheirOwnAccount(): Unit = open().run {
        if (!perReader()) return@run
        val accounts = provider.accounts!!
        connect("reader-a")
        assertEquals(AccountStatus.SIGNED_OUT, runBlocking { accounts.status("reader-b") })
        runTask(request("reader-a"))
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

    /**
     * A key or sign-in withdrawn at the provider ends that reader's tasks as signed out, for every task, with no draft.
     * A stand-in may share one synthetic key among readers, so other readers are covered by [eachReaderUsesOnlyTheirOwnAccount].
     */
    @Test fun aRevokedAccountRunsNoTask(): Unit = open().run {
        if (!steers(Steer.REVOKED)) return@run
        connect("reader-a")
        revoke("reader-a")
        for (task in declaration.tasks.mapNotNull { formatRequest("reader-a", it.task, single = true) }) {
            assertEquals(ProviderProblem.SIGNED_OUT, failure { provider.run(task) }.problem, task.task)
        }
    }

    @Test fun aSecondLineOrRefusedCodeNeverConnectsAndIsNeverRepeated(): Unit = open().run {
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
        val refused = failure { signIn.submit(signIn.prepare(refusedCode!!)) }
        assertEquals(ProviderProblem.SIGN_IN_FAILED, refused.problem)
        assertEquals(AccountStatus.SIGNED_OUT, runBlocking { accounts.status("reader-a") })
    }

    @Test fun anExplanationCitesThePassage(): Unit = open().run {
        if (declaration.tasks.none { it.task == "explain" }) return@run
        connect("reader-a")
        val draft = runTask(request("reader-a")).draft
        assertTrue(draft is Draft.Explanation)
        assertTrue(draft.evidence.isNotBlank() && draft.evidence in passage, "evidence is an exact substring of the passage")
        assertTrue(draft.meaning.isNotBlank())
    }

    /**
     * The request a declared task needs, about [passage]: a question for Ask, a subject for X-Ray, a word for Word and
     * a study set for recap and quiz, or with [single] their one-draft form. Null for a task with no draft to check here.
     */
    private fun Subject.formatRequest(reader: String, task: String, single: Boolean = false): TaskRequest? {
        val subject = Regex("[A-Z][a-z]+").find(passage)?.value ?: "it"
        val word = Regex("[a-z]{4,}").find(passage)?.value ?: passage.trim().substringBefore(' ')
        return when (task) {
            "explain" -> if (single) TaskRequest(reader, task, listOf(passage)) else null
            "ask" -> TaskRequest(reader, task, listOf(passage), question = "What happens here?")
            "xray" -> TaskRequest(reader, task, listOf(passage), question = "Who is $subject?", subject = subject)
            "word" -> TaskRequest(reader, task, listOf(passage), word = word)
            "recap" -> if (single) TaskRequest(reader, task, listOf(passage)) else
                TaskRequest(reader, task, listOf(passage), study = StudySpec("recap", 5, depth = "quick"))
            "quiz" -> if (single) TaskRequest(reader, task, listOf(passage)) else
                TaskRequest(reader, task, listOf(passage), study = StudySpec("quiz", 2))
            "study_prompt", "chapter_summary" -> if (single) TaskRequest(reader, task, listOf(passage)) else null
            else -> null
        }
    }

    /**
     * Every format the provider declares comes back as its own draft, cited only to the passage it was given, and
     * passes core's [Grounding] check with nothing removed. A study set comes back as one, or is refused as unsupported.
     */
    @Test fun eachDeclaredFormatIsGroundedInThePassage(): Unit = open().run {
        connect("reader-a")
        val requests = declaration.tasks.mapNotNull { formatRequest("reader-a", it.task) } +
            listOfNotNull(TaskRequest("reader-a", "explain", listOf(passage), study = StudySpec("explain", 2, lens = "meaning"))
                .takeIf { declaration.tasks.any { it.task == "explain" } },
                // Ask in prose, where the provider offers it (#215).
                TaskRequest("reader-a", "ask", listOf(passage), question = "What happens here?", prose = true)
                    .takeIf { declaration.tasks.any { it.task == "ask" && it.prose } })
        for (request in requests) {
            // Study sets are optional; a provider without them refuses before anything runs.
            val draft = if (request.study == null) runTask(request).draft else {
                val before = countedSent()
                val result = runCatching { runTask(request) }
                val refused = result.exceptionOrNull()
                if (refused is ProviderFailure && refused.problem == ProviderProblem.UNSUPPORTED) {
                    watch.saw(refused)
                    assertEquals(before, countedSent(), "an unsupported study set sends nothing")
                    continue
                }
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
                is Draft.Prose -> {
                    assertTrue(request.prose, "$label answers in prose only when asked")
                    assertTrue(draft.text.isNotBlank(), label)
                    assertEquals(draft.text.trim(), (grounded as Draft.Prose).text, "$label cites only real passages")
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

    /** An answer that quotes text not in the passage never reaches a reader as grounded. */
    @Test fun anUngroundedAnswerFails(): Unit = open().run {
        if (!steers(Steer.UNGROUNDED)) return@run
        connect("reader-a")
        val request = firstTask("reader-a")
        ungroundNextAnswer()
        val result = runCatching { runTask(request) }
        val failed = result.exceptionOrNull() ?: runCatching { Grounding.check(request, result.getOrThrow().draft) }.exceptionOrNull()
        watch.saw(failed)
        assertEquals(ProviderProblem.FAILED, (failed as? ProviderFailure)?.problem,
            "the provider refuses an ungrounded draft, or returns one core's grounding check refuses")
    }

    /** An upstream that can't write the declared formats is refused before anything is sent. */
    @Test fun anUpstreamThatCannotWriteTheFormatSendsNothing(): Unit = open().run {
        if (!steers(Steer.LIMITED)) return@run
        connect("reader-a")
        limitUpstream()
        val before = countedSent()
        val refused = failure { provider.run(firstTask("reader-a")) }
        assertTrue(refused.problem in setOf(ProviderProblem.UNSUPPORTED, ProviderProblem.UNAVAILABLE), refused.problem.name)
        assertEquals(before, countedSent(), "nothing was sent")
    }

    /** A reply cut off after sending ends the task without a draft, and is never sent again. */
    @Test fun anInterruptedReplyIsNeverRetried(): Unit = open().run {
        if (!steers(Steer.INTERRUPTED)) return@run
        connect("reader-a")
        val request = firstTask("reader-a")
        interruptNextAnswer()
        val before = countedSent()
        val failed = failure { provider.run(request) }
        assertTrue(failed.problem in setOf(ProviderProblem.OUTCOME_UNKNOWN, ProviderProblem.UNAVAILABLE, ProviderProblem.FAILED),
            failed.problem.name)
        before?.let { assertEquals(it + 1, countedSent(), "sent exactly once") }
        // The provider is usable again.
        runTask(request)
    }

    /**
     * The receipt's facts: the provider's reference reaches core at most once and matches the result, a cost comes with
     * its currency, every destination is one the provider declared, and the provider's own record of the request,
     * when it keeps one, is for that request.
     */
    @Test fun usageIsReportedForTheReceipt(): Unit = open().run {
        connect("reader-a")
        val references = mutableListOf<String>()
        val first = firstTask("reader-a")
        val request = TaskRequest(first.reader, first.task, first.passages, question = first.question, subject = first.subject,
            word = first.word, onReference = { references += it })
        val usage = runTask(request).usage
        assertTrue(references.size <= 1, "a reference is reported at most once")
        references.singleOrNull()?.let { reference ->
            assertEquals(reference, usage.reference ?: reference, "the result names the reference core was given")
            val recorded = runBlocking { provider.usage("reader-a", reference) }
            recorded?.let { assertEquals(reference, it.reference ?: reference, "the record is for that request") }
        }
        if ((usage.cost ?: 0) > 0) assertNotNull(usage.currency, "a cost has a currency")
        assertTrue(listOfNotNull(usage.inputUnits, usage.outputUnits, usage.cost).all { it >= 0 })
        for (host in usage.destinations) {
            assertTrue(declaration.declares(host) || host in configuredHosts, "$host is a declared host")
        }
        if (declaration.destination == Destination.REMOTE && declaration.execution == Execution.IN_PROCESS)
            assertTrue(usage.destinations.isNotEmpty(), "a remote task names where it went")
    }

    /** A request over the reader's spend bound (#17) is refused with nothing sent, or costs no more than the bound. */
    @Test fun theReadersSpendBoundHolds(): Unit = open().run {
        connect("reader-a")
        val first = firstTask("reader-a")
        val bounded = first.bounded(maxCost = 1) {}
        val before = countedSent()
        val result = runCatching { runTask(bounded) }
        when (val refused = result.exceptionOrNull()) {
            null -> assertTrue((result.getOrThrow().usage.cost ?: 0) <= 1, "the task cost no more than the bound")
            is ProviderFailure -> {
                watch.saw(refused)
                assertEquals(ProviderProblem.QUOTA, refused.problem)
                assertEquals(before, countedSent(), "nothing was sent")
            }
            else -> throw refused
        }
    }

    @Test fun cancellingStopsTheTaskAndLeavesTheProviderUsable(): Unit = open().run {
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
        assertNull(runCatching { runTask(request("reader-a")) }.exceptionOrNull())
    }

    /** Failures name a category only: never the passage, the model's output, a code or a key. */
    @Test fun failuresCarryNoTextOrSecret(): Unit = open().run {
        val failures = mutableListOf<ProviderFailure>()
        if (perReader()) failures += failure { provider.run(request("reader-a")) }
        connect("reader-a")
        (TaskCapability.TASKS - declaration.tasks.map { it.task }.toSet()).firstOrNull()?.let { task ->
            failures += failure { provider.run(request("reader-a", task)) }
        }
        if (steers(Steer.UNGROUNDED)) {
            ungroundNextAnswer()
            runCatching { runTask(firstTask("reader-a")) }.exceptionOrNull()?.let { failures += it as ProviderFailure; watch.saw(it) }
        }
        for (failure in failures) {
            val text = generateSequence<Throwable>(failure) { it.cause }
                .joinToString(" ") { listOfNotNull(it.message, (it as? ProviderFailure)?.detail).joinToString(" ") }
            assertFalse(passage in text, "a failure repeats no passage")
        }
    }
}
