package wordperch.server

import java.time.Duration
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.intelligence.opencode.OpenCodeRelay
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Draft
import wordperch.plugin.api.Execution
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.plugin.testing.provider.ProviderContract
import wordperch.server.providers.AccountRoutes
import wordperch.server.providers.OpenCodeProvider
import wordperch.server.providers.OpenRouterProvider
import wordperch.server.providers.Reconciliation
import wordperch.server.providers.VaultKeys

/** The stand-in OpenRouter with a free endpoint, a vault, and readers' keys run through the stand-in OpenCode. */
internal class OpenCodeBench : AutoCloseable {
    private val routerBench = RouterBench()
    val router = routerBench.router.apply {
        free = true
        listing = StandInRouter.listing(StandInRouter.endpoint(pricing = """"prompt":"0","completion":"0","request":"0","image":"0""""))
    }
    val vault = routerBench.vault
    val openCode = OpenCodeStandIn(router)
    val keys = OpenRouterProvider(VaultKeys(vault), StandInRouter.ROUTE, router.base, Reconciliation(4, Duration.ofMillis(20)), freeOnly = true)
    val provider = OpenCodeProvider(keys, { openCode.containers }, seconds = 20)

    override fun close() {
        openCode.close()
        routerBench.close()
    }
}

/** The provider contract (#96) for readers' OpenRouter keys through OpenCode. */
class OpenCodeProviderContractTest : ProviderContract() {
    override fun subject(): Subject = object : Subject {
        private val bench = OpenCodeBench()
        override val provider = bench.provider
        override val passage = StandInRouter.PASSAGE
        override val goodCode = bench.router.good
        override val refusedCode = bench.router.refused
        override fun stallNextRun() { bench.openCode.agent = OpenCodeStandIn.Agent.STALL }
        override val sent get() = bench.router.sent.size
        override fun ungroundNextAnswer() = bench.router.nextCompletion(StandInRouter.Completion.UNGROUNDED)
        override fun limitUpstream() {
            bench.router.listing = StandInRouter.listing(StandInRouter.endpoint(pricing = """"prompt":"0","completion":"0"""",
                parameters = """"max_tokens","temperature","response_format""""))
        }
        override fun interruptNextAnswer() = bench.router.nextCompletion(StandInRouter.Completion.DROP_MID_STREAM)
        override fun revoke(reader: String) { bench.router.expired += bench.router.good }
        override val configuredHosts = listOf("127.0.0.1")
        override fun close() = bench.close()
    }
}

/**
 * #157: a reader's OpenRouter key runs only through OpenCode, only on a free endpoint, with the key held by the relay
 * outside OpenCode, the session pinned to the one model, the server's routing on every completion, and a receipt
 * that matches OpenRouter's own record.
 */
class OpenCodeProviderTest {
    private val bench = OpenCodeBench()
    private val router = bench.router
    private val openCode = bench.openCode
    private val provider = bench.provider
    private val references = java.util.concurrent.CopyOnWriteArrayList<String>()

    @AfterTest fun close() = bench.close()

    private fun connect(reader: String = "reader-a") = runBlocking {
        val signIn = provider.accounts.beginSignIn(reader)
        assertEquals(AccountStatus.CONNECTED, signIn.submit(signIn.prepare(router.good)))
    }

    private fun request(task: String = "explain") =
        TaskRequest("reader-a", task, listOf(StandInRouter.PASSAGE), onReference = { references += it })

    private fun run(request: TaskRequest = request()): TaskResult = runBlocking { provider.run(request) }

    private fun failure(request: TaskRequest = request()): ProviderFailure {
        val failure = assertFailsWith<ProviderFailure> { run(request) }
        val text = generateSequence<Throwable>(failure) { it.cause }.joinToString("\n") { "$it ${it.message} ${(it as? ProviderFailure)?.detail}" }
        for (secret in listOf(router.good, StandInRouter.PASSAGE, StandInRouter.EVIDENCE)) assertFalse(secret in text, "a failure repeats a key or the passage")
        return failure
    }

    private fun env(spec: JsonObject) = spec["Env"]!!.jsonArray.map { it.jsonPrimitive.content }

    @Test fun anExplainRunsThroughOpenCodeWithTheKeyOnlyInTheRelay() {
        connect()
        val result = run()
        assertEquals(StandInRouter.EVIDENCE, (result.draft as Draft.Explanation).evidence)
        val usage = result.usage
        assertEquals(references.single(), usage.reference)
        assertEquals(StandInRouter.INPUT, usage.inputUnits)
        assertEquals(0L, usage.cost)
        // The stand-in's address; OpenRouter's own is openrouter.ai, the recipe's one egress host.
        assertEquals(listOf("127.0.0.1"), usage.destinations)

        // The relay got the key on standard input; OpenCode never had it anywhere.
        assertEquals(1, openCode.keys.size)
        assertTrue(router.good in openCode.keys.single())
        val (relay, agent) = openCode.created.also { assertEquals(2, it.size) }
        for (spec in listOf(relay, agent)) {
            assertFalse(spec.toString().contains(router.good), "a container's settings hold the key")
            assertEquals("1000:1000", spec["User"]!!.jsonPrimitive.content)
            assertTrue(spec["HostConfig"]!!.jsonObject["NetworkMode"]!!.jsonPrimitive.content.startsWith("wp-agent-openrouter-int"))
        }
        // The relay's only way out is the egress proxy; OpenCode's only way out is the relay.
        assertTrue("HTTPS_PROXY=http://10.89.0.3:3128" in env(relay))
        assertTrue(env(agent).any { it.startsWith("HTTPS_PROXY=http://10.89.") && it.endsWith(":8080") && "3128" !in it })
        val config = Json.parseToJsonElement(openCode.environments.single().getValue("OPENCODE_CONFIG_CONTENT")).jsonObject
        assertEquals("wordperch/${StandInRouter.MODEL}", config["model"]!!.jsonPrimitive.content)
        assertEquals("wordperch-relay-adds-the-key", config["providers"]!!.jsonObject["wordperch"]!!.jsonObject["settings"]!!
            .jsonObject["apiKey"]!!.jsonPrimitive.content)
        assertTrue(config["permissions"].toString().contains("\"deny\""))

        // The server's routing, schema and length replaced OpenCode's own.
        val sent = router.sent.single()
        val routing = sent["provider"]!!.jsonObject
        assertEquals("false", routing["allow_fallbacks"]!!.jsonPrimitive.content)
        assertEquals(StandInRouter.TAG, routing["only"]!!.jsonArray.single().jsonPrimitive.content)
        assertEquals("0", routing["max_price"]!!.jsonObject["completion"]!!.jsonPrimitive.content.trimEnd('0').trimEnd('.').ifEmpty { "0" })
        assertTrue(sent["max_tokens"]!!.jsonPrimitive.content.toInt() < 32000)
        assertNotNull(sent["response_format"])
        assertTrue(StandInRouter.PASSAGE in openCode.prompts.single())
        // Both containers are gone.
        assertEquals(0, openCode.alive)
    }

    @Test fun everyReadingTaskRunsThroughOpenCode() {
        connect()
        for (task in listOf("ask", "xray", "word")) {
            val request = when (task) {
                "ask" -> TaskRequest("reader-a", task, listOf(StandInRouter.PASSAGE), question = "Who has the key?")
                "xray" -> TaskRequest("reader-a", task, listOf(StandInRouter.PASSAGE), subject = "Mara", question = "Who is Mara?")
                else -> TaskRequest("reader-a", task, listOf(StandInRouter.PASSAGE), word = "key")
            }
            runCatching { run(request) }.onFailure { assertTrue(it !is ProviderFailure || it.problem != ProviderProblem.UNSUPPORTED, "$task: $it") }
        }
        assertEquals(3, router.sent.size)
        assertEquals(3, openCode.prompts.size)
    }

    @Test fun anEndpointWithAPriceIsRefusedBeforeAnythingRuns() {
        connect()
        router.free = false
        router.listing = StandInRouter.listing()
        assertEquals(ProviderProblem.UNAVAILABLE, failure().problem)
        assertTrue(router.sent.isEmpty())
        assertTrue(openCode.created.isEmpty(), "no container started")
    }

    @Test fun aSessionOfferingAnotherModelIsRefusedBeforeThePrompt() {
        connect()
        openCode.agent = OpenCodeStandIn.Agent.OTHER_MODEL
        assertEquals(ProviderProblem.OUTCOME_UNKNOWN, failure().problem)
        assertTrue(router.sent.isEmpty())
        assertTrue(openCode.prompts.isEmpty())
        assertEquals(0, openCode.alive)
    }

    @Test fun aToolAModelSwitchOrAPermissionRequestStopsTheTask() {
        connect()
        for (mode in listOf(OpenCodeStandIn.Agent.TOOL, OpenCodeStandIn.Agent.SWITCH, OpenCodeStandIn.Agent.PERMISSION)) {
            openCode.agent = mode
            assertEquals(ProviderProblem.OUTCOME_UNKNOWN, failure().problem, "$mode")
        }
        // The permission request was answered with its reject option, which the stand-in reads after it was stopped.
        runBlocking { withTimeout(10_000) { while (openCode.answers.isEmpty()) delay(20) } }
        val answer = openCode.answers.single()["result"]!!.jsonObject["outcome"]!!.jsonObject
        assertEquals("reject", answer["optionId"]!!.jsonPrimitive.content)
        assertTrue(router.sent.isEmpty())
    }

    @Test fun theReceiptMustBeOneCompletionThatMatchesOpenRoutersRecord() {
        connect()
        openCode.agent = OpenCodeStandIn.Agent.TWO
        assertEquals(ProviderProblem.OUTCOME_UNKNOWN, failure().problem)
        openCode.agent = OpenCodeStandIn.Agent.NONE
        assertEquals(ProviderProblem.OUTCOME_UNKNOWN, failure().problem)
        router.record = StandInRouter.Record.OTHER_TOKENS
        assertEquals(ProviderProblem.OUTCOME_UNKNOWN, failure().problem)
        router.record = StandInRouter.Record.MATCHING
        openCode.agent = OpenCodeStandIn.Agent.WRONG_MODEL_REQUEST
        assertEquals(ProviderProblem.FAILED, failure().problem)
    }

    /**
     * #270: the relay writes a completion's line just after OpenCode has its response, so OpenCode can answer before the
     * line of its second completion exists. Here that line comes only as the relay drains.
     */
    @Test fun aCompletionLoggedAsTheRelayDrainsStillCounts() {
        connect()
        openCode.agent = OpenCodeStandIn.Agent.TWO_LATE
        val failure = failure()
        assertEquals(ProviderProblem.OUTCOME_UNKNOWN, failure.problem)
        assertEquals("OpenCode sent 2 completions, not one", failure.detail)
        // The relay was stopped with its grace period, not killed.
        val stops = openCode.engine.calls.filter { it.method == "POST" && it.path.substringBefore('?').endsWith("/stop") }
        assertEquals(listOf("t=${OpenCodeRelay.GRACE_SECONDS}"), stops.map { it.path.substringAfter('?') })
        val relay = openCode.engine.stopped.single()
        val calls = openCode.engine.paths
        val removed = calls.indexOf("DELETE /containers/$relay")
        assertTrue(removed > 0 && calls.indexOf("POST /containers/$relay/kill") !in 0 until removed, "the relay was killed: $calls")
        assertEquals(0, openCode.alive)
    }

    /** A relay that doesn't drain in time is killed, and its log can't show every completion: never a receipt. */
    @Test fun aRelayThatDoesNotDrainLeavesTheOutcomeUnknown() {
        connect()
        openCode.relayDrains = false
        val failure = failure()
        assertEquals(ProviderProblem.OUTCOME_UNKNOWN, failure.problem)
        assertEquals(OpenCodeRelay.UNDRAINED, failure.detail)
        assertEquals(1, openCode.engine.stopped.size)
        assertEquals(0, openCode.alive)
    }

    @Test fun cancellingStopsBothContainers() = runBlocking {
        connect()
        openCode.agent = OpenCodeStandIn.Agent.STALL
        val task = async(Dispatchers.IO) { provider.run(request()) }
        withTimeout(10_000) { while (openCode.created.size < 2 || openCode.prompts.isEmpty()) delay(20) }
        task.cancel()
        withTimeout(10_000) { while (openCode.alive > 0) delay(20) }
        assertTrue(router.sent.isEmpty())
    }

    @Test fun readersReachOpenRouterOnlyThroughOpenCode() {
        assertEquals(Execution.HARNESS, OpenCodeProvider.DECLARATION.execution)
        assertTrue(OpenCodeProvider.DECLARATION.problems().isEmpty(), "${OpenCodeProvider.DECLARATION.problems()}")
        assertEquals("openrouter", OpenCodeProvider.DECLARATION.id)
        val env = mapOf("WORDPERCH_AI_PROVIDERS" to "openrouter", "WORDPERCH_OPENROUTER_MODEL" to StandInRouter.MODEL + ":free",
            "WORDPERCH_OPENROUTER_ENDPOINT" to StandInRouter.TAG, "WORDPERCH_OPENROUTER_CEILING_USD" to "0.01")
        // Without the agent runtime there is no OpenRouter for readers at all.
        assertFailsWith<IllegalArgumentException> { AccountRoutes.fromEnvironment(env, bench.vault) }
        var wrapped: OpenRouterProvider? = null
        val routes = AccountRoutes.fromEnvironment(env, bench.vault, openCode = { router -> wrapped = router; provider })
        assertNotNull(wrapped)
        assertEquals(listOf("openrouter"), routes.routes.map { it.id })
    }

    @Test fun aMistakeInOneProvidersSettingsLeavesOnlyThatProviderOff() {
        // As the server starts: a ceiling of 0 once stopped a household build, and every reader lost every feature.
        val env = mapOf("WORDPERCH_AI_PROVIDERS" to "openrouter,claude,codex,openai,openrouter", "WORDPERCH_OPENROUTER_MODEL" to StandInRouter.MODEL + ":free",
            "WORDPERCH_OPENROUTER_ENDPOINT" to StandInRouter.TAG, "WORDPERCH_OPENROUTER_CEILING_USD" to "0")
        val off = linkedMapOf<String, String>()
        val claude = wordperch.server.providers.AgentClaude.unavailable(wordperch.server.providers.AgentClaude.NO_ENGINE,
            wordperch.server.providers.AgentRuns())
        val routes = AccountRoutes.fromEnvironment(env, bench.vault, claude = claude, openCode = { provider }, off = { id, why -> off[id] = why })
        assertEquals(listOf("claude"), routes.routes.map { it.id }, "the providers whose settings are right still run")
        assertEquals(listOf("WORDPERCH_AI_PROVIDERS", "codex", "openrouter", "openai"), off.keys.toList())
        assertTrue(off.getValue("openrouter").startsWith("WORDPERCH_OPENROUTER_CEILING_USD is 0: it must be more than 0"), off["openrouter"])
        // Without [off], the first mistake is thrown, as tests and `agents check` expect.
        assertFailsWith<IllegalArgumentException> { AccountRoutes.fromEnvironment(env - "WORDPERCH_AI_PROVIDERS" +
            ("WORDPERCH_AI_PROVIDERS" to "openrouter"), bench.vault, openCode = { provider }) }
    }
}
