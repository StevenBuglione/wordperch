package wordperch.server

import java.nio.file.Files
import java.nio.file.Path
import java.time.Duration
import java.util.concurrent.TimeUnit
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.plugin.api.StudySpec
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.Draft
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.plugin.testing.provider.ProviderContract
import wordperch.server.http.readerFailureStatus
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.providers.OpenRouterProvider
import wordperch.server.providers.ReaderProviders
import wordperch.server.providers.Reconciliation
import wordperch.server.providers.VaultKeys
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot
import wordperch.study.providers.Provider
import wordperch.study.providers.SignInSurface

/**
 * The server with a stand-in OpenRouter: a real vault in a temporary database, the provider and the stand-in API.
 * Readers `reader-a` to `reader-c` exist so the vault can hold their keys.
 */
internal class RouterBench : AutoCloseable {
    val root: Path = Files.createTempDirectory("openrouter-")
    val router = StandInRouter()
    private val store = Store(root.resolve("db"), root.resolve("assets"))
    private val sealing = root.resolve("vault.tink").also(::initializeKey).let(::readKey)
    val vault = CredentialVault(store, { sealing })
    val provider = OpenRouterProvider(VaultKeys(vault), StandInRouter.ROUTE, router.base, Reconciliation(4, Duration.ofMillis(20)))

    init {
        store.transaction { db ->
            val source = installSource(db, 1, "http://127.0.0.1:1", null)
            for ((index, reader) in listOf("reader-a", "reader-b", "reader-c").withIndex())
                db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,?,'Reader',?,1)").use {
                    it.setString(1, reader); it.setString(2, source.id); it.setInt(3, index + 1); it.setBytes(4, ByteArray(16)); it.executeUpdate()
                }
        }
    }

    fun state(reader: String) = vault.statuses(reader).singleOrNull { it.provider == VaultSlot.OPENROUTER.provider }?.state

    override fun close() {
        router.close()
        root.toFile().deleteRecursively()
    }
}

/** The provider contract (#96) against the stand-in OpenRouter. */
class OpenRouterProviderContractTest : ProviderContract() {
    override fun subject(): Subject = object : Subject {
        private val bench = RouterBench()
        override val provider = bench.provider
        override val passage = StandInRouter.PASSAGE
        override val goodCode = bench.router.good
        override val refusedCode = bench.router.refused
        override fun stallNextRun() = bench.router.stallNextCompletion()
        override val sent get() = bench.router.sent.size
        override fun ungroundNextAnswer() = bench.router.nextCompletion(StandInRouter.Completion.UNGROUNDED)
        // An endpoint without structured outputs can't write any format, so nothing is sent.
        override fun limitUpstream() {
            bench.router.listing = StandInRouter.listing(StandInRouter.endpoint(parameters = """"max_tokens","temperature","response_format""""))
        }
        override fun interruptNextAnswer() = bench.router.nextCompletion(StandInRouter.Completion.DROP_MID_STREAM)
        // The stand-in gives every reader the same synthetic key, so revoking it at "OpenRouter" revokes it for all.
        override fun revoke(reader: String) { bench.router.expired += bench.router.good }
        override val configuredHosts = listOf("127.0.0.1")
        override fun close() = bench.close()
    }
}

/**
 * #172's own checks, with #68's guarantees: the named route only, a receipt that matches OpenRouter's generation
 * record, cancellation that closes the upstream request, and the expired key, low credit, unknown price and unclear
 * outcome cases. Each failure is checked for the key and the passage.
 */
class OpenRouterProviderTest {
    private val bench = RouterBench()
    private val router = bench.router
    private val provider = bench.provider

    @AfterTest fun close() = bench.close()

    private val references = java.util.concurrent.CopyOnWriteArrayList<String>()

    private fun request(task: String = "explain", model: String? = null, reader: String = "reader-a") =
        TaskRequest(reader, task, listOf(StandInRouter.PASSAGE), model = model, onReference = { references += it })

    private fun connect(reader: String = "reader-a", key: String = router.good) = runBlocking {
        val signIn = provider.beginSignIn(reader)
        assertEquals(AccountStatus.CONNECTED, signIn.submit(signIn.prepare(key)))
    }

    private fun run(request: TaskRequest = request()): TaskResult = runBlocking { provider.run(request) }

    /** The failure, after checking that nothing in it repeats a key or the passage. */
    private fun failure(request: TaskRequest = request()): ProviderFailure {
        val failure = assertFailsWith<ProviderFailure> { run(request) }
        val text = generateSequence<Throwable>(failure) { it.cause }.joinToString("\n") { "$it ${it.message} ${(it as? ProviderFailure)?.detail}" }
        for (secret in listOf(router.good, router.other, router.refused, StandInRouter.PASSAGE, StandInRouter.EVIDENCE))
            assertFalse(secret in text, "a failure repeats a key or the passage")
        return failure
    }

    @Test fun eachTaskNamesOneEndpointAndItsReceiptMatchesOpenRoutersRecord() {
        connect()
        router.requests.clear()
        val result = run()
        val draft = result.draft as Draft.Explanation
        assertEquals(StandInRouter.EVIDENCE, draft.evidence)
        val usage = result.usage
        assertEquals(StandInRouter.MODEL, usage.model)
        assertEquals(StandInRouter.INPUT, usage.inputUnits)
        assertEquals(StandInRouter.OUTPUT, usage.outputUnits)
        // 120 tokens at $0.10 and 30 at $0.40 per million: $0.000024, in millionths.
        assertEquals(24L, usage.cost)
        assertEquals("USD", usage.currency)
        assertEquals("gen-standin-1", usage.reference)
        assertEquals(listOf("127.0.0.1"), usage.destinations)
        assertFalse(router.good in "$result ${usage.reference} ${usage.destinations}")

        // The routing lock: one endpoint, no fallback, no data collection, a price cap, and exactly one request.
        val packet = router.sent.single()
        assertEquals(JsonPrimitive(StandInRouter.MODEL), packet["model"])
        assertNull(packet["models"], "no fallback models")
        assertNull(packet["tools"], "no tools")
        // Streamed, so the generation id is known before the answer and a cancelled task can still be billed.
        assertEquals(JsonPrimitive(true), packet["stream"])
        assertEquals(listOf("gen-standin-1"), references)
        assertNull(packet["reasoning"], "only an endpoint that lists reasoning gets reasoning settings")
        val routing = packet.getValue("provider").jsonObject
        assertEquals(JsonArray(listOf(JsonPrimitive(StandInRouter.TAG))), routing["only"])
        assertEquals(JsonPrimitive(false), routing["allow_fallbacks"])
        assertEquals(JsonPrimitive(true), routing["require_parameters"])
        assertEquals(JsonPrimitive("deny"), routing["data_collection"])
        assertEquals(JsonPrimitive(true), routing["zdr"])
        val cap = routing.getValue("max_price").jsonObject
        assertEquals(listOf("0.1", "0.4", "0"), listOf("prompt", "completion", "request").map { (cap[it] as JsonPrimitive).content })
        assertEquals(1, router.posts())
        assertTrue("GET /api/v1/generation" in router.requests)
        // Before sending: the key, the account's privacy filter and the endpoint's prices, in that order.
        assertEquals(listOf("GET /api/v1/key", "GET /api/v1/models/user", "GET /api/v1/models/${StandInRouter.MODEL}/endpoints",
            "POST /api/v1/chat/completions"), router.requests.take(4))
    }

    /** #68's live run: records name the dated slug and report `streamed: true` and the default tier. */
    @Test fun theRecordsDatedSlugAndStreamedFlagStillMatch() {
        connect()
        router.completion = StandInRouter.Completion.DATED_MODEL
        assertEquals(24L, run().usage.cost)
        assertTrue(StandInRouter.ROUTE.names("synthetic/reader-1-20261208"))
        for (slug in listOf("synthetic/reader-1-2026120", "synthetic/reader-12-20261208", "synthetic/reader-1-20261208:free", "synthetic/reader"))
            assertFalse(StandInRouter.ROUTE.names(slug), slug)
    }

    /** #17: only the reader's own key pays, and only while the account's privacy settings still allow the route. */
    @Test fun anotherPayerOrAPrivacyMismatchSendsNothing() {
        connect()
        router.organizationKey = true
        assertEquals(ProviderProblem.ACCOUNT, failure().problem)
        router.organizationKey = false
        router.permitted = false
        assertEquals(ProviderProblem.ACCOUNT, failure().problem)
        assertEquals(0, router.posts())
        // An organization's key is never kept.
        router.permitted = true
        router.organizationKey = true
        val signIn = runBlocking { provider.beginSignIn("reader-b") }
        assertEquals(ProviderProblem.ACCOUNT, assertFailsWith<ProviderFailure> { runBlocking { signIn.submit(router.good) } }.problem)
        assertNull(bench.state("reader-b"))
    }

    @Test fun quizAndRecapQuoteThePassage() {
        connect()
        val question = run(request("quiz")).draft as Draft.Question
        assertEquals(StandInRouter.EVIDENCE, question.quote)
        val summary = run(request("recap")).draft as Draft.Summary
        assertEquals(StandInRouter.EVIDENCE, summary.quote)
        assertEquals(listOf("explain", "ask", "recap", "quiz", "xray", "word"), provider.declaration.tasks.map { it.task })
        assertTrue(provider.declaration.tasks.all { it.input == listOf(wordperch.plugin.api.Modality.TEXT) &&
            it.output == listOf(wordperch.plugin.api.Modality.TEXT) && !it.live })
    }

    /**
     * #172 with #183's drafts: Ask, X-Ray, Word and study sets each ask for their own strict schema under the same
     * routing lock, are grounded in the passages and keep their receipt.
     */
    @Test fun eachFormatAsksForItsOwnSchemaUnderTheSameLock() {
        connect()
        val passages = listOf("Jory waited at the bridge.", StandInRouter.PASSAGE)
        val ask = run(TaskRequest("reader-a", "ask", passages, question = "Where is the key?", previous = "Who is Jory?")).draft as Draft.Answer
        assertEquals(listOf(0), ask.citations.map { it.passage }, "passage numbers start at 1 in the prompt and 0 in a draft")
        assertEquals("Mara left it with Jory beside the river.", ask.because)
        val entity = run(TaskRequest("reader-a", "xray", passages, question = "Who is Mara?", subject = "Mara")).draft as Draft.Entity
        assertEquals("Mara", entity.name)
        val defined = run(TaskRequest("reader-a", "word", listOf(StandInRouter.PASSAGE), word = "left")).draft as Draft.Definition
        assertEquals("" to "", defined.translation to defined.sentence, "nothing translated unless asked")
        val translated = run(TaskRequest("reader-a", "word", listOf(StandInRouter.PASSAGE), word = "left", translateTo = "Spanish")).draft as Draft.Definition
        assertEquals("dejó", translated.translation)
        val quiz = run(TaskRequest("reader-a", "quiz", passages, study = StudySpec("quiz", 3)))
        val item = (quiz.draft as Draft.StudySet).items.single()
        assertEquals(1 to StandInRouter.EVIDENCE, item.passage to item.quote)
        assertTrue(quiz.usage.reference!!.startsWith("gen-standin-") && quiz.usage.cost == 24L, "a set keeps its receipt")
        val explain = run(TaskRequest("reader-a", "explain", passages, study = StudySpec("explain", lens = "people"))).draft as Draft.StudySet
        assertEquals(1, explain.items.single().passage, "Explain cites the passage it is about")

        val sent = router.sent.map { it["response_format"]!!.jsonObject["json_schema"]!!.jsonObject }
        assertEquals(listOf("answer", "entity", "definition", "definition", "study_set", "study_set"), sent.map { it["name"]!!.jsonPrimitive.content })
        for ((packet, schema) in router.sent.zip(sent)) {
            assertEquals(JsonPrimitive(true), schema["strict"])
            assertEquals(JsonPrimitive(false), schema["schema"]!!.jsonObject["additionalProperties"])
            val lock = packet["provider"]!!.jsonObject
            assertEquals(JsonArray(listOf(JsonPrimitive(StandInRouter.TAG))), lock["only"])
            assertEquals(JsonPrimitive(false), lock["allow_fallbacks"])
            assertEquals(JsonPrimitive(true), lock["require_parameters"])
        }
        assertTrue("Question: Where is the key?" in router.sent[0].toString() && "Earlier question: Who is Jory?" in router.sent[0].toString())
        // A set may write more than a single draft; its own budget bounds the price and the reply.
        assertEquals(JsonPrimitive(600), router.sent[2]["max_tokens"])
        assertEquals(JsonPrimitive(220 + 3 * 155), router.sent[4]["max_tokens"])
        // Explain's set may cite only the passage it explains.
        val explainPassage = sent[5]["schema"]!!.jsonObject["properties"]!!.jsonObject["items"]!!.jsonObject["items"]!!
            .jsonObject["properties"]!!.jsonObject["passage"]!!.jsonObject["enum"]
        assertEquals(JsonArray(listOf(JsonPrimitive(2))), explainPassage)
    }

    @Test fun anEndpointTooShortForASetSendsNothing() {
        connect()
        router.listing = StandInRouter.listing(StandInRouter.endpoint(maxCompletion = 700))
        router.requests.clear()
        val set = TaskRequest("reader-a", "recap", listOf(StandInRouter.PASSAGE), study = StudySpec("recap", depth = "deep"))
        assertEquals(ProviderProblem.UNSUPPORTED, failure(set).problem)
        assertTrue(router.requests.none { it.startsWith("POST") })
        // A single draft still fits.
        assertTrue(run().draft is Draft.Explanation)
        // An endpoint that can't follow a schema is never used.
        router.listing = StandInRouter.listing(StandInRouter.endpoint(parameters = """"max_tokens","temperature""""))
        router.requests.clear()
        assertEquals(ProviderProblem.UNAVAILABLE, failure(request("ask").let {
            TaskRequest("reader-a", "ask", it.passages, question = "Where is the key?") }).problem)
        assertTrue(router.requests.none { it.startsWith("POST") })
    }

    @Test fun aSetItemWhoseQuoteIsNotInItsPassageKeepsOnlyItsPoint() {
        connect()
        router.completion = StandInRouter.Completion.UNGROUNDED
        val ask = TaskRequest("reader-a", "quiz", listOf(StandInRouter.PASSAGE), study = StudySpec("quiz", 2))
        // An item whose quote isn't in its passage keeps the item without the quote, as the study page does.
        assertEquals("", (run(ask).draft as Draft.StudySet).items.single().quote)
    }

    @Test fun anotherModelOrTaskIsRefusedBeforeAnythingIsSent() {
        connect()
        router.requests.clear()
        assertEquals(ProviderProblem.UNSUPPORTED, failure(request(model = "synthetic/other")).problem)
        assertEquals(ProviderProblem.UNSUPPORTED, failure(request("word")).problem, "a word request names its word")
        assertEquals(ProviderProblem.UNSUPPORTED, failure(request("xray")).problem, "an X-Ray names its subject")
        assertEquals(ProviderProblem.UNSUPPORTED, failure(TaskRequest("reader-a", "recap", listOf(StandInRouter.PASSAGE),
            study = StudySpec("quiz"))).problem, "a set for another task")
        assertEquals(ProviderProblem.UNSUPPORTED, failure(request("conversation")).problem)
        assertEquals(emptyList(), router.requests)
    }

    @Test fun anExpiredKeySignsTheReaderOutAndAsksForANewKey() {
        connect()
        router.expired += router.good
        assertEquals(ProviderProblem.SIGNED_OUT, failure().problem)
        assertEquals(0, router.posts())
        assertEquals("needs_relink", bench.state("reader-a"))
        assertEquals(AccountStatus.SIGNED_OUT, runBlocking { provider.status("reader-a") })
        assertEquals(ProviderProblem.SIGNED_OUT, failure().problem)

        // A key refused when the completion is sent is the same: nothing ran.
        connect(key = router.other)
        assertEquals("linked", bench.state("reader-a"))
        router.completion = StandInRouter.Completion.KEY_REFUSED
        assertEquals(ProviderProblem.SIGNED_OUT, failure().problem)
        assertEquals("needs_relink", bench.state("reader-a"))
    }

    /** #17: a price ceiling above the reader's own bound for one request sends nothing. */
    @Test fun aCeilingAboveTheReadersBoundSendsNothing() {
        connect()
        val tight = request().bounded(1) { references += it }
        assertEquals(ProviderProblem.QUOTA, failure(tight).problem)
        assertEquals(0, router.posts())
        // The default bound of two cents covers the stand-in route.
        run(request().bounded(20_000) { references += it })
        assertEquals(1, router.posts())
    }

    @Test fun lowCreditSendsNothing() {
        connect()
        router.limitRemaining = "0.00001"
        assertEquals(ProviderProblem.CREDIT, failure().problem)
        router.limitRemaining = "0"
        assertEquals(ProviderProblem.CREDIT, failure().problem)
        router.limitRemaining = "null"
        assertEquals(ProviderProblem.CREDIT, failure().problem)
        assertEquals(0, router.posts())
        // OpenRouter's own refusal for credit is the same category.
        router.limitRemaining = "0.5"
        router.completion = StandInRouter.Completion.NO_CREDIT
        assertEquals(ProviderProblem.CREDIT, failure().problem)
        assertEquals(1, router.posts())
    }

    @Test fun anUnknownPriceSendsNothing() {
        connect()
        val unknown = listOf(
            null,
            StandInRouter.listing(""),
            StandInRouter.listing(StandInRouter.endpoint(pricing = """"prompt":"-1","completion":"0.0000004"""")),
            StandInRouter.listing(StandInRouter.endpoint(pricing = """"prompt":"varies","completion":"0.0000004"""")),
            StandInRouter.listing(StandInRouter.endpoint(pricing = """"completion":"0.0000004"""")),
            StandInRouter.listing(StandInRouter.endpoint(pricing = """"prompt":"0.0000001","completion":"0.0000004","request":"0.001"""")),
            StandInRouter.listing(StandInRouter.endpoint(pricing = """"prompt":"0.0000001","completion":"0.0000004","internal_reasoning":"0.000001"""")),
            StandInRouter.listing(StandInRouter.endpoint(parameters = """"max_tokens"""")),
            // Two listings under the named tag are ambiguous.
            StandInRouter.listing(StandInRouter.endpoint() + "," + StandInRouter.endpoint(tag = "${StandInRouter.TAG}/fast")),
            StandInRouter.listing(StandInRouter.endpoint(tag = "elsewhere")),
            // A price above the route's ceiling of one cent.
            StandInRouter.listing(StandInRouter.endpoint(pricing = """"prompt":"0.001","completion":"0.001"""")),
        )
        for (listing in unknown) {
            router.listing = listing
            assertEquals(ProviderProblem.UNAVAILABLE, failure().problem, listing)
        }
        assertEquals(0, router.posts())
        // Cached prompt reads may only lower the price.
        router.listing = StandInRouter.listing(StandInRouter.endpoint(
            pricing = """"prompt":"0.0000001","completion":"0.0000004","input_cache_read":"0.00000002","request":"0""""))
        run()
    }

    @Test fun anUnclearOutcomeIsNeverRetriedOrGivenAReceipt() {
        connect()
        val unclear = listOf(StandInRouter.Completion.DROP, StandInRouter.Completion.DROP_MID_STREAM, StandInRouter.Completion.SERVER_ERROR,
            StandInRouter.Completion.TIMEOUT, StandInRouter.Completion.UNFINISHED, StandInRouter.Completion.OTHER_PROVIDER,
            StandInRouter.Completion.OTHER_MODEL, StandInRouter.Completion.TOOL_CALL, StandInRouter.Completion.NO_ID,
            StandInRouter.Completion.STREAM_ERROR, StandInRouter.Completion.NO_DONE)
        for ((index, completion) in unclear.withIndex()) {
            router.completion = completion
            assertEquals(ProviderProblem.OUTCOME_UNKNOWN, failure().problem, "$completion")
            assertEquals(index + 1, router.posts(), "$completion was sent exactly once")
        }
        router.completion = StandInRouter.Completion.ANSWER
        val records = listOf(StandInRouter.Record.MISSING, StandInRouter.Record.OTHER_COST, StandInRouter.Record.OTHER_TOKENS,
            StandInRouter.Record.CANCELLED, StandInRouter.Record.OTHER_PROVIDER, StandInRouter.Record.OTHER_MODEL, StandInRouter.Record.ROUTER)
        for (record in records) {
            router.record = record
            assertEquals(ProviderProblem.OUTCOME_UNKNOWN, failure().problem, "$record")
        }
        assertEquals(unclear.size + records.size, router.posts())
        // A record that appears after a moment is read again, not the task.
        router.record = StandInRouter.Record.LATE
        assertEquals(24L, run().usage.cost)
        assertEquals(unclear.size + records.size + 1, router.posts())
        // Every stream that named its generation passed the id on first, so each can be checked again later.
        assertTrue(references.isNotEmpty() && references.all { it.startsWith("gen-standin-") })
    }

    @Test fun refusalsBeforeAnythingRanAreNotUnknown() {
        connect()
        val known = mapOf(StandInRouter.Completion.RATE_LIMITED to ProviderProblem.UNAVAILABLE,
            StandInRouter.Completion.NO_ENDPOINT to ProviderProblem.UNAVAILABLE,
            StandInRouter.Completion.BAD_REQUEST to ProviderProblem.FAILED,
            StandInRouter.Completion.UNGROUNDED to ProviderProblem.FAILED,
            StandInRouter.Completion.NOT_JSON to ProviderProblem.FAILED)
        for ((completion, problem) in known) {
            router.completion = completion
            assertEquals(problem, failure().problem, "$completion")
        }
        assertEquals(known.size, router.posts())
    }

    /** #17: a cancelled task closes its upstream connection and is billed only as OpenRouter records it. */
    @Test fun cancellingClosesTheUpstreamRequestAndIsBilledAsRecorded() = runBlocking {
        connect()
        router.stallNextCompletion()
        val task = async(Dispatchers.Default) { provider.run(request()) }
        withTimeout(10_000) { while (references.isEmpty()) delay(20) }
        delay(100)
        assertFalse(task.isCompleted)
        task.cancel()
        withTimeout(10_000) { task.join() }
        assertTrue(task.isCancelled)
        assertTrue(router.closed.await(10, TimeUnit.SECONDS), "the connection to OpenRouter closed")
        assertEquals(1, router.posts())

        // Reading the record again sends nothing: 120 prompt and 9 completion tokens, $0.0000156, rounded up.
        val reference = references.single()
        val billed = provider.usage("reader-a", reference)!!
        assertEquals(reference, billed.reference)
        assertEquals(StandInRouter.INPUT, billed.inputUnits)
        assertEquals(StandInRouter.PARTIAL, billed.outputUnits)
        assertEquals(16L, billed.cost)
        assertEquals("USD", billed.currency)
        assertEquals(1, router.posts())
        assertNull(provider.usage("reader-a", "gen-standin-404"))
        // Only the reader whose key sent it can look it up, and only a generation id.
        assertEquals(ProviderProblem.SIGNED_OUT, assertFailsWith<ProviderFailure> { provider.usage("reader-b", reference) }.problem)
        assertEquals(ProviderProblem.UNSUPPORTED, assertFailsWith<ProviderFailure> { provider.usage("reader-a", "../key") }.problem)
    }

    /** The lab's free route: a `:free` variant may log prompts only when every price is zero, and says so. */
    @Test fun aFreeSampleRouteMustCostNothing() {
        val free = wordperch.server.providers.RouterRoute("${StandInRouter.MODEL}:free", StandInRouter.TAG, java.math.BigDecimal("0.01"),
            wordperch.server.providers.Retention.FREE_SAMPLE)
        assertFailsWith<IllegalArgumentException> {
            wordperch.server.providers.RouterRoute(StandInRouter.MODEL, StandInRouter.TAG, java.math.BigDecimal("0.01"),
                wordperch.server.providers.Retention.FREE_SAMPLE)
        }
        val sample = OpenRouterProvider(VaultKeys(bench.vault), free, router.base, Reconciliation(4, Duration.ofMillis(20)))
        connect()
        router.model = free.model
        router.listing = StandInRouter.listing(model = free.model)
        assertEquals(ProviderProblem.UNAVAILABLE, assertFailsWith<ProviderFailure> { runBlocking { sample.run(request()) } }.problem)
        assertEquals(0, router.posts())
        router.listing = StandInRouter.listing(StandInRouter.endpoint(pricing = """"prompt":"0","completion":"0","request":"0","discount":0""",
            parameters = """"max_tokens","reasoning","structured_outputs""""), free.model)
        router.free = true
        val result = runBlocking { sample.run(request()) }
        assertEquals(0L, result.usage.cost)
        val routing = router.sent.single().getValue("provider").jsonObject
        assertEquals(JsonPrimitive("allow"), routing["data_collection"])
        assertNull(routing["zdr"])
        assertEquals("""{"effort":"minimal","exclude":true}""", router.sent.single()["reasoning"].toString())
        assertEquals(listOf("0", "0", "0"), listOf("prompt", "completion", "request").map { (routing.getValue("max_price").jsonObject[it] as JsonPrimitive).content })
    }

    @Test fun aKeyIsCheckedBeforeItIsKeptAndRemovalIsLocal() = runBlocking {
        val signIn = provider.beginSignIn("reader-a")
        assertEquals("https://openrouter.ai/settings/keys", signIn.authorizeUrl)
        for (pasted in listOf("not-a-key", router.good + "\nsecond", router.good.dropLast(1), "sk-or-v1-" + "Z".repeat(64))) {
            val refused = assertFailsWith<ProviderFailure> { signIn.prepare(pasted) }
            assertEquals(ProviderProblem.SIGN_IN_CODE_FORMAT, refused.problem)
            assertFalse(pasted.take(20) in (refused.detail ?: ""))
        }
        assertEquals(router.good, signIn.prepare("  ${router.good}\n"))
        // A key without a credit limit, or a management key, is never kept.
        router.limitRemaining = "null"
        assertEquals(ProviderProblem.CREDIT, assertFailsWith<ProviderFailure> { signIn.submit(router.good) }.problem)
        router.limitRemaining = "0.5"
        router.managementKey = true
        val management = provider.beginSignIn("reader-a")
        assertEquals(ProviderProblem.ACCOUNT, assertFailsWith<ProviderFailure> { management.submit(router.good) }.problem)
        assertNull(bench.state("reader-a"))
        router.managementKey = false
        // A sign-in submits once.
        val once = provider.beginSignIn("reader-a")
        assertEquals(AccountStatus.CONNECTED, once.submit(router.good))
        assertEquals(ProviderProblem.SIGN_IN_FAILED, assertFailsWith<ProviderFailure> { once.submit(router.good) }.problem)
        assertEquals("linked", bench.state("reader-a"))
        // Disconnecting removes the key from this server and asks nothing of OpenRouter (#17 disables it there).
        router.requests.clear()
        assertEquals(Disconnection.REMOVED, provider.disconnect("reader-a"))
        assertNull(bench.state("reader-a"))
        assertEquals(emptyList(), router.requests)
    }

    @Test fun onlyAStandInOnThisMachineMayUsePlainHttp() {
        assertFailsWith<IllegalArgumentException> {
            OpenRouterProvider(VaultKeys(bench.vault), StandInRouter.ROUTE, java.net.URI("http://openrouter.example/api/v1"))
        }
        assertFailsWith<IllegalArgumentException> {
            wordperch.server.providers.RouterRoute("openrouter/auto", StandInRouter.TAG, java.math.BigDecimal("0.01"))
        }
    }

    /** Core runs it on the qualified path (#172), for each reader with their own key, and names its failures. */
    @Test fun coreRunsItOnlyForTheReaderWhoseKeyItIs() = runBlocking {
        val readers = ReaderProviders(provider, Provider.OPENROUTER)
        val pending = readers.begin("reader-a", SignInSurface.PHONE)
        assertEquals("openrouter.ai", pending.domain)
        assertEquals(AccountStatus.CONNECTED, readers.complete("reader-a", SignInSurface.PHONE, pending.id, router.good))
        assertEquals(24L, readers.run("reader-a", request()).usage.cost)
        assertEquals("openrouter_signed_out", assertFailsWith<ReaderFailure> { readers.run("reader-b", request(reader = "reader-b")) }.reason)
        router.limitRemaining = "0.00001"
        assertEquals("openrouter_credit", assertFailsWith<ReaderFailure> { readers.run("reader-a", request()) }.reason)
        router.limitRemaining = "0.5"
        router.completion = StandInRouter.Completion.DROP
        assertEquals("openrouter_outcome_unknown", assertFailsWith<ReaderFailure> { readers.run("reader-a", request()) }.reason)
        assertEquals("intelligence_conflict", assertFailsWith<ReaderFailure> { readers.run("reader-a", request("xray")) }.reason)
        for (problem in ProviderProblem.entries.filter { it != ProviderProblem.UNSUPPORTED })
            assertTrue(readerFailureStatus("openrouter_${problem.wire}") != null, problem.wire)
        for (reason in listOf("busy", "sign_in_busy", "sign_in_on_tv", "handoff_invalid", "handoff_other_reader", "sign_in_invalid"))
            assertTrue(readerFailureStatus("openrouter_$reason") != null, reason)
    }
}
