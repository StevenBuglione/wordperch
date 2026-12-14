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
    enum class Login { APPROVE, DENY, API_KEY, SETTING_OFF, WAIT }
    enum class Refresh { SAME, OTHER_ACCOUNT, API_KEY }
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
    /** What a grounded answer says the passage means. */
    @Volatile var meaning = "Mara gave the old iron key to Jory near the river."
    /** Makes the next run refresh the sign-in before it answers, as Codex does when its tokens age. */
    @Volatile var refreshNext = false
    /** What the next refresh writes: the same account's new tokens, another account's, or an API key. */
    @Volatile var refreshAs = Refresh.SAME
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
    fun auth(refresh: String, apiKey: Boolean = false, account: String = "synthetic-account") = """
        {
          "OPENAI_API_KEY": ${if (apiKey) "\"sk-synthetic\"" else "null"},
          "tokens": {
            "id_token": "synthetic-id",
            "access_token": "synthetic-access-$refresh",
            "refresh_token": "$refresh",
            "account_id": "$account"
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
            // Codex's wording for this isn't documented; the stand-in uses one plausible line (#170 verifies it live).
            if (outcome == Login.SETTING_OFF) return ProcessBuilder("sh", "-c", "cat >/dev/null; " +
                "printf 'Error: device code authorization is not enabled for this account. Enable it in ChatGPT security settings.\\n' >&2; exit 1").start()
            Files.writeString(home.resolve("next-auth"), auth("rt-${issued.incrementAndGet()}", apiKey = outcome == Login.API_KEY))
            val finish = when (outcome) {
                Login.DENY -> "exit 1"
                // The reader hasn't typed the code yet.
                Login.WAIT -> "sleep 30"
                else -> "mv \"$home/next-auth\" \"$authFile\""
            }
            return ProcessBuilder("sh", "-c", "cat >/dev/null; printf '\\033[1mWelcome to Codex\\033[0m\\nFollow these steps to sign in:\\n" +
                "1. Open this link in your browser and sign in\\n   \\033[94mhttps://auth.openai.com/codex/device\\033[0m\\n" +
                "2. Enter this one-time code \\033[94mABCD-12345\\033[0m\\n'; sleep 0.4; $finish").start()
        }
        if ("app-server" in command) return AppServer(authFile).also { voices += it }
        check(command[1] == "exec")
        val found = runCatching { Files.readString(authFile) }.getOrNull()
        val refresh = refreshOf(found)
        if (refreshNext && refresh != null) {
            refreshNext = false
            val how = refreshAs.also { refreshAs = Refresh.SAME }
            Files.writeString(authFile, auth("$refresh-refreshed", apiKey = how == Refresh.API_KEY,
                account = if (how == Refresh.OTHER_ACCOUNT) "another-account" else "synthetic-account"))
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
                        """{"meaning":"$meaning","evidence":"$evidence"}""")}}}""",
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

    /** How much of the reader's speech, in bytes, the stand-in hears as one sentence. */
    val SENTENCE = 1920

    /** Every App Server a voice session started, in order. */
    val voices = CopyOnWriteArrayList<AppServer>()

    /**
     * A stand-in for `codex app-server --listen stdio://` (#170): it answers the realtime calls WordPerch makes, reads
     * the sign-in from the volume like Codex, and replies to each utterance or typed question with a fixed answer and
     * a little audio. Its refresh follows [refreshNext]; a revoked token makes OpenAI refuse the session.
     */
    inner class AppServer(private val authFile: Path) : Process() {
        private val toServer = java.io.PipedInputStream(1 shl 20)
        private val stdin = java.io.PipedOutputStream(toServer)
        private val stdout = java.io.PipedInputStream(1 shl 20)
        private val toClient = java.io.PipedOutputStream(stdout)
        private val exit = java.util.concurrent.CompletableFuture<Int>()
        /** Each request, as App Server received it. */
        val requests = CopyOnWriteArrayList<JsonObject>()
        /** Bytes of the reader's speech App Server received. */
        val heard = AtomicInteger()

        init {
            kotlin.concurrent.thread(isDaemon = true, name = "app-server-stand-in") {
                runCatching { toServer.bufferedReader().forEachLine(::receive) }
                runCatching { toClient.close() }
                exit.complete(0)
            }
        }

        fun method(name: String) = requests.filter { it["method"]?.jsonPrimitive?.content == name }

        private fun say(line: String) = synchronized(toClient) { toClient.write((line + "\n").encodeToByteArray()); toClient.flush() }

        private fun notice(method: String, params: String) = say("""{"method":"thread/realtime/$method","params":{"threadId":"thread-voice",$params}}""")

        private fun reply() {
            notice("transcript/done", "\"role\":\"assistant\",\"text\":\"Jory keeps the key.\"")
            val pcm = java.util.Base64.getEncoder().encodeToString(ByteArray(960) { 3 })
            notice("outputAudio/delta", "\"audio\":{\"data\":\"$pcm\",\"sampleRate\":24000,\"numChannels\":1,\"samplesPerChannel\":480,\"itemId\":null}")
        }

        private fun receive(line: String) {
            val packet = Json.parseToJsonElement(line).jsonObject
            requests += packet
            val id = packet["id"]?.jsonPrimitive?.content
            val method = packet["method"]?.jsonPrimitive?.content
            val found = runCatching { Files.readString(authFile) }.getOrNull()
            val refresh = refreshOf(found)
            val result = when (method) {
                "account/read" -> {
                    if (refreshNext && refresh != null) {
                        refreshNext = false
                        Files.writeString(authFile, auth("$refresh-refreshed"))
                    }
                    val key = found?.let { Json.parseToJsonElement(it).jsonObject["OPENAI_API_KEY"]?.jsonPrimitive?.content != "null" } == true
                    """{"account":${when { refresh == null -> "null"; key -> """{"type":"apiKey"}"""; else -> """{"type":"chatgpt"}""" }}}"""
                }
                "thread/start" -> """{"thread":{"id":"thread-voice"}}"""
                else -> "{}"
            }
            if (id != null) say("""{"id":$id,"result":$result}""")
            when (method) {
                "thread/realtime/start" -> if (refresh in revoked) {
                    notice("error", "\"message\":\"unexpected status 401 Unauthorized: Your refresh token was revoked.\"")
                    notice("closed", "\"reason\":\"error\"")
                } else notice("started", "\"realtimeSessionId\":null,\"version\":\"v3\"")
                "thread/realtime/appendAudio" -> {
                    val size = java.util.Base64.getDecoder().decode(packet["params"]!!.jsonObject["audio"]!!.jsonObject["data"]!!.jsonPrimitive.content).size
                    val before = heard.getAndAdd(size)
                    // Every 1,920 bytes of speech ends a sentence, as OpenAI's turn detection would.
                    if ((before + size) / SENTENCE > before / SENTENCE) {
                        notice("transcript/done", "\"role\":\"user\",\"text\":\"Who keeps the key?\"")
                        reply()
                    }
                }
                "thread/realtime/appendText" -> reply()
                "thread/realtime/stop" -> notice("closed", "\"reason\":null")
            }
        }

        override fun getOutputStream(): java.io.OutputStream = stdin
        override fun getInputStream(): java.io.InputStream = stdout
        override fun getErrorStream(): java.io.InputStream = java.io.InputStream.nullInputStream()
        override fun waitFor(): Int = exit.get()
        override fun waitFor(timeout: Long, unit: TimeUnit): Boolean =
            runCatching { exit.get(timeout, unit); true }.getOrDefault(false)
        override fun exitValue(): Int = exit.getNow(null) ?: throw IllegalThreadStateException()
        override fun destroy() { runCatching { stdin.close() }; runCatching { toClient.close() }; exit.complete(137) }
    }
}

class CodexProviderContractTest : ProviderContract() {
    override fun subject(): Subject = object : Subject {
        val codex = CodexStandIn()
        override val provider = CodexProvider({ codex.containers }, scratchVault().first)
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
    /** What the provider reported about each sign-in a run handed back, as the owner's run log would see it. */
    private val handedBack = CopyOnWriteArrayList<Pair<wordperch.intelligence.sandbox.CredentialsOutcome, String?>>()
    private val provider = CodexProvider({ codex.containers }, vault, credentials = { outcome, reason -> handedBack += outcome to reason })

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

    @Test fun theSignInFinishesOnItsOwnOnceTheReaderTypesTheCode() {
        // The phone only polls: nothing is confirmed or pasted, and the sign-in is kept when Codex exits.
        val flow = runBlocking { provider.beginSignIn("reader-a") }
        assertNull(flow.finished)
        runBlocking { withTimeout(10_000) { while (flow.finished == null) delay(50) } }
        assertEquals(true, flow.finished)
        assertEquals("rt-1", refreshIn("reader-a"))
        assertTrue(codex.engine.volumes.isEmpty())
        // A refusal reads as false, and nothing is kept.
        codex.login = CodexStandIn.Login.DENY
        val denied = runBlocking { provider.beginSignIn("reader-b") }
        runBlocking { withTimeout(10_000) { while (denied.finished == null) delay(50) } }
        assertEquals(false, denied.finished)
        assertNull(vault.state("reader-b", VaultSlot.CODEX))
        // A cancelled one ends the container, frees the reader and keeps nothing.
        codex.login = CodexStandIn.Login.WAIT
        val waiting = runBlocking { provider.beginSignIn("reader-c") }
        waiting.cancel()
        assertEquals(false, waiting.finished)
        assertNull(vault.state("reader-c", VaultSlot.CODEX))
        signIn("reader-c")
    }

    @Test fun anAccountWithoutDeviceCodeSignInIsToldWhereToTurnItOn() {
        codex.login = CodexStandIn.Login.SETTING_OFF
        val failure = assertFailsWith<ProviderFailure> { runBlocking { provider.beginSignIn("reader-a") } }
        assertEquals(ProviderProblem.SIGN_IN_SETTING, failure.problem)
        assertEquals(CodexProvider.SETTING_OFF, failure.detail)
        assertTrue("security settings" in failure.detail!! && "workspace" in failure.detail!!)
        assertNull(vault.state("reader-a", VaultSlot.CODEX))
        assertTrue(codex.engine.volumes.isEmpty())
        // Through core the reader gets its own code, not a plain failure.
        val core = ReaderProviders(provider, Provider.CHATGPT, operator = { true })
        codex.login = CodexStandIn.Login.SETTING_OFF
        val reader = assertFailsWith<ReaderFailure> { runBlocking { core.begin("reader-a", wordperch.study.providers.SignInSurface.PHONE) } }
        assertEquals("codex_sign_in_setting", reader.reason)
        assertEquals(io.ktor.http.HttpStatusCode.Conflict, wordperch.server.http.readerFailureStatus(reader.reason))
    }

    @Test fun aRefreshForAnotherAccountOrNotASignInIsDroppedAndNeverLogged() {
        signIn("reader-a")
        for ((how, reason) in listOf(CodexStandIn.Refresh.OTHER_ACCOUNT to "Another ChatGPT account", CodexStandIn.Refresh.API_KEY to "Not a ChatGPT sign-in")) {
            handedBack.clear()
            codex.refreshNext = true
            codex.refreshAs = how
            explain("reader-a")
            assertEquals("rt-1", refreshIn("reader-a"), "$how: the vault keeps the sign-in the run started from")
            assertEquals(listOf(wordperch.intelligence.sandbox.CredentialsOutcome.REJECTED to reason), handedBack.toList(), "$how")
            assertFalse(handedBack.any { "rt-" in "${it.second}" || "account" in "${it.second}".removePrefix("Another ChatGPT account") })
        }
        // An unchanged sign-in reports nothing; a refresh for the same account is kept and reported.
        handedBack.clear()
        explain("reader-a")
        assertEquals(emptyList(), handedBack.toList())
        codex.refreshNext = true
        explain("reader-a")
        assertEquals("rt-1-refreshed", refreshIn("reader-a"))
        assertEquals(listOf(wordperch.intelligence.sandbox.CredentialsOutcome.REFRESHED to null), handedBack.toList())
    }

    @Test fun aSignInChangedDuringARunWinsOverTheRunsRefresh() {
        signIn("reader-a")
        val newer = codex.auth("rt-newer").let { Json.parseToJsonElement(it).toString() }
        for (change in listOf("replaced", "removed")) {
            handedBack.clear()
            codex.refreshNext = true
            codex.exec = CodexStandIn.Exec.STALL
            runBlocking {
                val task = async(Dispatchers.Default) { provider.run(request("reader-a")) }
                delay(500)
                // The reader's own vault route doesn't wait for Codex's step: a newer sign-in, or none, lands mid-run.
                if (change == "replaced") vault.link("reader-a", VaultSlot.CODEX, newer) else vault.removeSlot("reader-a", VaultSlot.CODEX)
                withTimeout(10_000) { task.cancel(); task.join() }
            }
            if (change == "replaced") assertEquals("rt-newer", refreshIn("reader-a")) else assertNull(vault.state("reader-a", VaultSlot.CODEX))
            assertEquals(listOf(wordperch.intelligence.sandbox.CredentialsOutcome.DISCARDED to null), handedBack.toList(), change)
            assertTrue(codex.engine.volumes.isEmpty())
            if (change == "replaced") { runBlocking { provider.disconnect("reader-a") }; signIn("reader-a") }
        }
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
        codex.login = CodexStandIn.Login.WAIT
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

    @Test fun onlyTheServersOperatorCanUseTheRoute() {
        signIn("reader-a")
        // Without the owner's switch naming them, a signed-in reader runs nothing.
        val core = ReaderProviders(provider, Provider.CHATGPT)
        val failure = assertFailsWith<ReaderFailure> { runBlocking { core.run("reader-a", request("reader-a")) } }
        assertEquals("intelligence_conflict", failure.reason)
        assertTrue(codex.runs.isEmpty())
        // The operator gets their Explain on the household path (#170).
        val operator = ReaderProviders(provider, Provider.CHATGPT, operator = { it == "reader-a" })
        val result = runBlocking { operator.run("reader-a", request("reader-a")) }
        assertTrue((result.draft as Draft.Explanation).evidence in Qualification.fixtureText)
        assertEquals(1, codex.runs.size)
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
