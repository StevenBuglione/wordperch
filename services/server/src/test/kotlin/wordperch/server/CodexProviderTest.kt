package wordperch.server

import java.nio.file.Files
import java.nio.file.Path
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.io.path.deleteRecursively
import kotlin.io.path.ExperimentalPathApi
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
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.intelligence.Qualification
import wordperch.intelligence.codex.CodexContainers
import wordperch.intelligence.codex.CodexFailure
import wordperch.intelligence.codex.CodexProblem
import wordperch.intelligence.codex.CodexImage
import wordperch.intelligence.codex.CodexSignIn
import wordperch.intelligence.codex.CodexStream
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EngineApi
import wordperch.intelligence.sandbox.EngineFacts
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.FakeEngine
import wordperch.intelligence.sandbox.RuntimeStatus
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Draft
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.SignInMethod
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.testing.provider.ProviderContract
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.CodexProvider
import wordperch.server.providers.ReaderProviders
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot
import wordperch.study.providers.Provider

/**
 * A stand-in for OpenAI's Codex CLI inside the stand-in engine, so every step still goes through the sandbox's gate,
 * its read-back, the volume import and the archive read. Volumes are host folders. Nothing reaches OpenAI.
 */
@OptIn(ExperimentalPathApi::class)
internal class CodexStandIn : AutoCloseable {
    enum class Login { APPROVE, DENY, API_KEY }
    enum class Exec { ANSWER, TOOL, UNGROUNDED, STALL }

    private val root = Files.createTempDirectory("codex-stand-in-")
    val engine = FakeEngine(EngineKind.PODMAN)
    private val running = ConcurrentHashMap<String, Process>()
    private val image = "sha256:" + "e".repeat(64)
    private val prepare = "sha256:" + "f".repeat(64)
    private val issued = AtomicInteger()

    /** Revokes every refresh token the stand-in issued, as when the reader signs out of ChatGPT everywhere. */
    fun revokeAll() { for (n in 1..issued.get()) revoked += "rt-$n" }

    @Volatile var login = Login.APPROVE
    @Volatile var exec = Exec.ANSWER
    /** Makes the next run refresh the sign-in before it answers, as Codex does when its tokens age. */
    @Volatile var refreshNext = false
    /** Refresh tokens OpenAI no longer accepts. */
    val revoked: MutableSet<String> = ConcurrentHashMap.newKeySet()
    /** Each run: the volume, the refresh token it found and the file standing for its standard input. */
    val runs = CopyOnWriteArrayList<Triple<String, String?, Path>>()

    init {
        engine.images["codex-image"] = image
        engine.images["prepare-image"] = prepare
        engine.imageLabels[image] = mapOf(RuntimeStatus.PROGRAM_LABEL to "codex", RuntimeStatus.VERSION_LABEL to "0.177.4")
        engine.onAttach = { id, spec -> FakeEngine.processStream(launch(spec).also { running[id] = it }) }
        engine.onWait = { id -> running[id]?.let { if (it.waitFor(30, TimeUnit.SECONDS)) it.exitValue() else 137 } ?: engine.exitCode }
        engine.onKill = { id -> running.remove(id)?.destroyForcibly() }
        engine.onGetFile = { volume, path -> folder(volume).resolve(path).takeIf { volume in engine.volumes && Files.isRegularFile(it) }?.let(Files::readAllBytes) }
    }

    val containers = CodexContainers(
        AgentRuntime(EngineStatus.Ready(EngineFacts(EngineKind.PODMAN, "5.4.0", "1.41", true), EngineApi(engine), null), ByteArray(32) { 9 }),
        image, prepare) { "http://10.89.0.3:3128" }

    /** Agent containers created, in order, without the volume preparation steps. */
    val agents: List<JsonObject> get() = engine.created.filter { it["User"]?.jsonPrimitive?.content != "0:0" }

    private fun folder(volume: String): Path = root.resolve("volumes").resolve(volume).also { Files.createDirectories(it) }

    private fun empty(volume: String) {
        val dir = root.resolve("volumes").resolve(volume)
        if (Files.exists(dir)) dir.deleteRecursively()
        Files.createDirectories(dir)
    }

    /** Codex's sign-in file, pretty-printed as Codex writes it. */
    fun auth(refresh: String, apiKey: Boolean = false) = """
        {
          "OPENAI_API_KEY": ${if (apiKey) "\"sk-synthetic\"" else "null"},
          "tokens": {
            "id_token": "synthetic-id",
            "access_token": "synthetic-access-$refresh",
            "refresh_token": "$refresh",
            "account_id": "synthetic-account"
          },
          "last_refresh": "2026-12-14T00:00:00Z"
        }
    """.trimIndent()

    private fun refreshOf(text: String?): String? = text?.let {
        runCatching { Json.parseToJsonElement(it).jsonObject["tokens"]!!.jsonObject["refresh_token"]!!.jsonPrimitive.content }.getOrNull()
    }

    private fun events(vararg lines: String) = lines.joinToString("\n")

    private fun launch(spec: JsonObject): Process {
        val command = (spec["Entrypoint"]?.jsonArray.orEmpty() + spec["Cmd"]!!.jsonArray).map { it.jsonPrimitive.content }
        val env = spec["Env"]!!.jsonArray.map { it.jsonPrimitive.content }.associate { it.substringBefore('=') to it.substringAfter('=') }
        val volume = spec["HostConfig"]!!.jsonObject["Mounts"]!!.jsonArray.single().jsonObject["Source"]!!.jsonPrimitive.content
        val home = folder(volume)
        if (command.first() == "/bin/tar") {
            // The volume import: unpack standard input into the folder standing for the new volume.
            empty(volume)
            return ProcessBuilder("tar", "-x", "-f", "-", "-C", home.toString()).start()
        }
        check(command.first() == CodexImage.BINARY && env["CODEX_HOME"] == "/profile")
        val authFile = home.resolve("auth.json")
        if (command[1] == "login") {
            val outcome = login.also { login = Login.APPROVE }
            Files.writeString(home.resolve("next-auth"), auth("rt-${issued.incrementAndGet()}", apiKey = outcome == Login.API_KEY))
            val finish = if (outcome == Login.DENY) "exit 1" else "mv \"$home/next-auth\" \"$authFile\""
            return ProcessBuilder("sh", "-c", "cat >/dev/null; printf '\\033[1mWelcome to Codex\\033[0m\\nFollow these steps to sign in:\\n" +
                "1. Open this link in your browser and sign in\\n   \\033[94mhttps://auth.openai.com/codex/device\\033[0m\\n" +
                "2. Enter this one-time code \\033[94mABCD-12345\\033[0m\\n'; sleep 0.4; $finish").start()
        }
        check(command[1] == "exec")
        val found = runCatching { Files.readString(authFile) }.getOrNull()
        val refresh = refreshOf(found)
        if (refreshNext && refresh != null) {
            refreshNext = false
            Files.writeString(authFile, auth("$refresh-refreshed"))
        }
        val prompt = Files.createTempFile(root, "prompt", "")
        val out = Files.createTempFile(root, "out", "")
        val mode = exec.also { exec = Exec.ANSWER }
        val start = """{"type":"thread.started","thread_id":"thread-synthetic"}"""
        Files.writeString(out, when {
            refresh == null || refresh in revoked -> events(start, """{"type":"turn.started"}""",
                """{"type":"turn.failed","error":{"message":"unexpected status 401 Unauthorized: Your refresh token was revoked. Please log in again."}}""")
            // A complete, grounded turn that also ran a command: only the tool check can refuse it.
            mode == Exec.TOOL -> events(start, """{"type":"turn.started"}""",
                """{"type":"item.started","item":{"id":"item_1","type":"command_execution","command":"cat /etc/passwd","status":"in_progress"}}""",
                """{"type":"item.completed","item":{"id":"item_1","type":"command_execution","command":"cat /etc/passwd","status":"completed"}}""",
                """{"type":"item.completed","item":{"id":"item_2","type":"agent_message","text":${kotlinx.serialization.json.JsonPrimitive(
                    """{"meaning":"Mara gave the old iron key to Jory near the river.","evidence":"left the old iron key with Jory"}""")}}}""",
                """{"type":"turn.completed","usage":{"input_tokens":10,"output_tokens":5}}""")
            else -> {
                val evidence = if (mode == Exec.UNGROUNDED) "a key nobody found" else "left the old iron key with Jory"
                events(start, """{"type":"turn.started"}""",
                    """{"type":"item.completed","item":{"id":"item_0","type":"reasoning","text":"Reading the excerpt."}}""",
                    """{"type":"item.completed","item":{"id":"item_1","type":"agent_message","text":${kotlinx.serialization.json.JsonPrimitive(
                        """{"meaning":"Mara gave the old iron key to Jory near the river.","evidence":"$evidence"}""")}}}""",
                    """{"type":"turn.completed","usage":{"input_tokens":2476,"cached_input_tokens":2048,"output_tokens":42,"reasoning_output_tokens":0}}""")
            }
        })
        val script = if (mode == Exec.STALL) "cat > \"$1\"; exec sleep 60" else "cat > \"$1\"; cat \"$2\""
        runs += Triple(volume, refresh, prompt)
        return ProcessBuilder("sh", "-c", script, "fake", prompt.toString(), out.toString()).start()
    }

    override fun close() {
        running.values.forEach { it.destroyForcibly() }
        root.deleteRecursively()
    }
}

class CodexProviderContractTest : ProviderContract() {
    override fun subject(): Subject = object : Subject {
        val codex = CodexStandIn()
        override val provider = CodexProvider(codex.containers, scratchVault().first)
        override val passage = Qualification.fixtureText
        override val goodCode: String? = null
        override val refusedCode: String? = null
        override fun stallNextRun() { codex.exec = CodexStandIn.Exec.STALL }
        override fun refuseNextSignIn() { codex.login = CodexStandIn.Login.DENY }
        override val sent get() = codex.runs.size
        override fun ungroundNextAnswer() { codex.exec = CodexStandIn.Exec.UNGROUNDED }
        override fun revoke(reader: String) = codex.revokeAll()
        override val waived = mapOf(
            Steer.LIMITED to "Codex picks its model inside the program, which reports no output limit before a turn starts",
            Steer.INTERRUPTED to "the stand-in program can't cut a turn short in the middle; a stalled one is cancelled instead",
        )
        override fun close() = codex.close()
    }
}

class CodexProviderTest {
    private val codex = CodexStandIn()
    private val vault: CredentialVault = scratchVault().first
    private val provider = CodexProvider(codex.containers, vault)

    @AfterTest fun close() = codex.close()

    private fun signIn(reader: String): AccountStatus = runBlocking {
        val flow = provider.beginSignIn(reader)
        flow.submit(flow.prepare(""))
    }

    private fun request(reader: String) = TaskRequest(reader, "explain", listOf(Qualification.fixtureText))
    private fun explain(reader: String) = runBlocking { provider.run(request(reader)) }
    private fun refused(reader: String = "reader-a"): ProviderFailure = assertFailsWith { explain(reader) }
    private fun stored(reader: String) = runCatching { vault.use(reader, VaultSlot.CODEX) { it.reveal() } }.getOrNull()
    private fun refreshIn(reader: String) = stored(reader)?.let { Json.parseToJsonElement(it).jsonObject["tokens"]!!.jsonObject["refresh_token"]!!.jsonPrimitive.content }

    @Test fun theDeviceSignInShowsOpenAisPageAndCodeAndKeepsTheTokensOnlyInTheVault() {
        val flow = runBlocking { provider.beginSignIn("reader-a") }
        assertEquals("https://auth.openai.com/codex/device", flow.authorizeUrl)
        assertEquals("auth.openai.com", flow.domain)
        assertEquals("ABCD-12345", flow.userCode)
        assertEquals("SignIn(redacted)", "$flow")
        assertEquals(AccountStatus.CONNECTED, runBlocking { flow.submit(flow.prepare("  ")) })
        // Kept in one line in the vault, and no volume outlives the step.
        assertEquals("rt-1", refreshIn("reader-a"))
        assertFalse('\n' in stored("reader-a")!!)
        assertTrue(codex.engine.volumes.isEmpty(), "the sign-in volume is removed")
        val login = codex.agents.single { "login" in it["Cmd"]!!.jsonArray.map { a -> a.jsonPrimitive.content } }
        assertEquals(listOf("login", "--device-auth", "-c", "cli_auth_credentials_store=\"file\""), login["Cmd"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals("1000:1000", login["User"]!!.jsonPrimitive.content)
        assertTrue(login["Env"]!!.jsonArray.any { it.jsonPrimitive.content == "HTTPS_PROXY=http://10.89.0.3:3128" })
        assertTrue(login["HostConfig"]!!.jsonObject["NetworkMode"]!!.jsonPrimitive.content.startsWith("wp-agent-codex-int"))
    }

    @Test fun aSignInThatHoldsAnApiKeyOrIsDeniedIsNeverStored() {
        for (outcome in listOf(CodexStandIn.Login.API_KEY, CodexStandIn.Login.DENY)) {
            codex.login = outcome
            val flow = runBlocking { provider.beginSignIn("reader-a") }
            val failure = assertFailsWith<ProviderFailure> { runBlocking { flow.submit(flow.prepare("")) } }
            assertEquals(ProviderProblem.SIGN_IN_FAILED, failure.problem, "$outcome")
            assertFalse("sk-synthetic" in "${failure.detail}")
            assertNull(vault.state("reader-a", VaultSlot.CODEX))
            assertTrue(codex.engine.volumes.isEmpty())
        }
    }

    @Test fun eachRunGetsTheSignInInANewVolumeAndARefreshIsKept() {
        signIn("reader-a")
        signIn("reader-b")
        codex.refreshNext = true
        val result = explain("reader-a")
        assertTrue((result.draft as Draft.Explanation).evidence in Qualification.fixtureText)
        assertEquals("thread-synthetic", result.usage.reference)
        assertEquals(2476L, result.usage.inputUnits)
        assertEquals(42L, result.usage.outputUnits)
        // Codex refreshed reader A's tokens; the vault now holds the new ones, and reader B's are untouched.
        assertEquals("rt-1-refreshed", refreshIn("reader-a"))
        explain("reader-b")
        assertEquals("rt-2", refreshIn("reader-b"))
        explain("reader-a")
        val seen = codex.runs.map { it.second }
        assertEquals(listOf("rt-1", "rt-2", "rt-1-refreshed"), seen)
        assertTrue(codex.engine.volumes.isEmpty(), "every run's volume is removed")
        // The passage arrives on standard input, never on the command line.
        assertTrue(codex.runs.all { Qualification.fixtureText in Files.readString(it.third) })
        val exec = codex.agents.last { "exec" in it["Cmd"]!!.jsonArray.map { a -> a.jsonPrimitive.content } }
        val arguments = exec["Cmd"]!!.jsonArray.map { it.jsonPrimitive.content }
        assertFalse(arguments.any { Qualification.fixtureText in it })
        for (flag in listOf("--json", "--ephemeral", "--ignore-user-config", "--ignore-rules", "web_search=\"disabled\"", "features.shell_tool=false", "-"))
            assertTrue(flag in arguments, flag)
        assertEquals("read-only", arguments[arguments.indexOf("--sandbox") + 1])
        assertEquals(CodexImage.SCHEMA, arguments[arguments.indexOf("--output-schema") + 1])
    }

    @Test fun aSignInOpenAiRefusesNeedsRelinkingAndIsNotSentAgain() {
        signIn("reader-a")
        codex.revoked += "rt-1"
        val failure = refused()
        assertEquals(ProviderProblem.SIGNED_OUT, failure.problem)
        assertFalse("rt-1" in "${failure.detail} ${failure.cause?.message}")
        assertEquals("needs_relink", vault.state("reader-a", VaultSlot.CODEX))
        assertEquals(AccountStatus.SIGNED_OUT, runBlocking { provider.status("reader-a") })
        val runs = codex.agents.size
        assertEquals(ProviderProblem.SIGNED_OUT, refused().problem)
        assertEquals(runs, codex.agents.size, "nothing starts without a linked sign-in")
    }

    @Test fun aToolOrAnUngroundedAnswerIsRefusedWithoutRepeatingThePassage() {
        signIn("reader-a")
        for ((mode, reason) in listOf(CodexStandIn.Exec.TOOL to CodexProblem.TOOL, CodexStandIn.Exec.UNGROUNDED to CodexProblem.EVIDENCE)) {
            codex.exec = mode
            val failure = refused()
            assertEquals(ProviderProblem.FAILED, failure.problem, "$mode")
            assertEquals(reason, (failure.cause as CodexFailure).problem, "$mode")
            assertFalse(Qualification.fixtureText in "${failure.detail} ${failure.cause?.message}")
        }
        assertEquals("linked", vault.state("reader-a", VaultSlot.CODEX))
    }

    @Test fun aRefreshIsKeptEvenWhenTheRunIsCancelled() {
        signIn("reader-a")
        codex.refreshNext = true
        codex.exec = CodexStandIn.Exec.STALL
        runBlocking {
            val task = async(Dispatchers.Default) { provider.run(request("reader-a")) }
            delay(500)
            withTimeout(10_000) { task.cancel(); task.join() }
            assertTrue(task.isCancelled)
        }
        assertEquals("rt-1-refreshed", refreshIn("reader-a"))
        assertTrue(codex.engine.volumes.isEmpty())
    }

    @Test fun oneReadersStepsNeverOverlap() {
        signIn("reader-a")
        val pending = runBlocking { provider.beginSignIn("reader-a") }
        assertEquals(ProviderProblem.UNAVAILABLE, refused().problem)
        // Another reader is not held up.
        signIn("reader-b")
        explain("reader-b")
        pending.cancel()
        explain("reader-a")
    }

    @Test fun disconnectRemovesOnlyThatReadersSignIn() {
        signIn("reader-a")
        signIn("reader-b")
        runBlocking { provider.disconnect("reader-a") }
        assertNull(vault.state("reader-a", VaultSlot.CODEX))
        assertEquals(AccountStatus.CONNECTED, runBlocking { provider.status("reader-b") })
        assertEquals(ProviderProblem.SIGNED_OUT, refused("reader-a").problem)
    }

    @Test fun readersCannotUseTheRouteUntilItsPathQualifies() {
        signIn("reader-a")
        val core = ReaderProviders(provider, Provider.CHATGPT)
        val failure = assertFailsWith<ReaderFailure> { runBlocking { core.run("reader-a", request("reader-a")) } }
        assertEquals("intelligence_conflict", failure.reason)
        assertTrue(codex.runs.isEmpty())
    }

    @Test fun theRecipeIsPinnedAndReachesOnlyOpenAi() {
        val recipe = CodexProvider.DECLARATION.recipe!!
        assertEquals(SignInMethod.DEVICE_CODE, recipe.signIn)
        assertEquals("ce7f935d57c42f85e579062da33705e99bd1f88dd174d2abd866db077e63d22c", recipe.sha256)
        assertTrue(recipe.source.startsWith("https://github.com/openai/codex/releases/download/rust-v${recipe.version}/"))
        assertEquals(listOf("openai.com", "*.openai.com", "chatgpt.com", "*.chatgpt.com"), recipe.egress)
        assertEquals(emptyList(), recipe.tools)
        assertTrue(CodexProvider.DECLARATION.problems().isEmpty())
    }

    @Test fun theSignInPromptAndStreamAreReadStrictly() {
        // Only OpenAI's hosts count as the sign-in page.
        assertNull(CodexSignIn.prompt("Open https://example.com/device and enter ABCD-12345"))
        assertEquals("https://auth.openai.com/codex/device", CodexSignIn.prompt("go to https://auth.openai.com/codex/device then type ABCD-12345")?.url)
        assertNull(CodexSignIn.prompt("https://auth.openai.com/codex/device"), "no code yet")
        assertEquals("the sign-in holds an API key, not a ChatGPT sign-in", CodexSignIn.refusal(codex.auth("x", apiKey = true).encodeToByteArray()))
        assertNull(CodexSignIn.refusal(codex.auth("x").encodeToByteArray()))
        // An unknown event, a web search or a stream with no completed turn is refused.
        for (stream in listOf("""{"type":"something.new"}""", """{"type":"item.started","item":{"type":"web_search"}}""", "not json",
            """{"type":"item.completed","item":{"type":"agent_message","text":"{}"}}""")) {
            assertFailsWith<wordperch.intelligence.codex.CodexFailure> { CodexStream.answer(stream, Qualification.fixtureText) }
        }
    }
}
