package wordperch.server

import java.io.BufferedInputStream
import java.io.InputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.URI
import java.nio.file.Files
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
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
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.intelligence.Qualification
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Draft
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.testing.provider.ProviderContract
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.providers.OpenAiKeyProvider
import wordperch.server.providers.ReaderProviders
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot
import wordperch.study.providers.Provider

/**
 * A stand-in for OpenAI's API on loopback, speaking plain HTTP/1.1 on a raw socket so a test can see the client hang
 * up. It knows the keys in [valid]; [next] picks how the next `/v1/responses` call answers.
 */
internal class StandInOpenAi : AutoCloseable {
    enum class Reply { ANSWER, STALL, QUOTA, RATE, SERVER_ERROR, UNGROUNDED, TOOL_CALL, INCOMPLETE }

    class Seen(val path: String, val authorization: String?, val body: String)

    private val server = ServerSocket(0, 50, InetAddress.getLoopbackAddress())
    val base = URI("http://127.0.0.1:${server.localPort}")
    val valid = mutableSetOf<String>()
    @Volatile var next = Reply.ANSWER
    val seen = CopyOnWriteArrayList<Seen>()
    /** Counted down when a stalled request's client hangs up. */
    @Volatile var hungUp = CountDownLatch(1)

    init {
        thread(isDaemon = true, name = "stand-in-openai") {
            while (!server.isClosed) {
                val socket = runCatching { server.accept() }.getOrNull() ?: break
                thread(isDaemon = true) { socket.use(::serve) }
            }
        }
    }

    private fun line(input: InputStream): String {
        val out = StringBuilder()
        while (true) {
            val c = input.read()
            if (c == -1 || c == '\n'.code) return out.toString().trimEnd('\r')
            out.append(c.toChar())
        }
    }

    private fun serve(socket: Socket) {
        val input = BufferedInputStream(socket.getInputStream())
        val request = line(input)
        val headers = generateSequence { line(input).takeIf(String::isNotEmpty) }
            .associate { it.substringBefore(':').lowercase() to it.substringAfter(':').trim() }
        val body = String(input.readNBytes(headers["content-length"]?.toInt() ?: 0))
        val path = request.split(' ')[1]
        val key = headers["authorization"]?.removePrefix("Bearer ")
        seen += Seen(path, headers["authorization"], body)
        fun respond(status: Int, json: String) {
            val bytes = json.encodeToByteArray()
            socket.getOutputStream().apply {
                write("HTTP/1.1 $status X\r\nContent-Type: application/json\r\nContent-Length: ${bytes.size}\r\nConnection: close\r\n\r\n".encodeToByteArray())
                write(bytes)
                flush()
            }
        }
        // OpenAI's own message repeats part of the key; the provider must never pass it on.
        if (key !in valid) return respond(401, """{"error":{"message":"Incorrect API key provided: $key","code":"invalid_api_key"}}""")
        if (path == "/v1/models") return respond(200, """{"object":"list","data":[{"id":"gpt-test-1"}]}""")
        val reply = next.also { next = Reply.ANSWER }
        val message = { text: String ->
            """{"id":"resp_123","status":"completed","model":"gpt-test-1-2026","output":[{"type":"reasoning","summary":[]},""" +
                """{"type":"message","content":[{"type":"output_text","text":${JsonPrimitive(text)}}]}],""" +
                """"usage":{"input_tokens":41,"output_tokens":17}}"""
        }
        when (reply) {
            Reply.ANSWER -> respond(200, message("""{"meaning":"Mara gave the old iron key to Jory near the river.","evidence":"left the old iron key with Jory"}"""))
            Reply.UNGROUNDED -> respond(200, message("""{"meaning":"Mara gave the old iron key to Jory near the river.","evidence":"a key nobody ever found"}"""))
            Reply.TOOL_CALL -> respond(200, """{"id":"resp_1","status":"completed","output":[{"type":"web_search_call","status":"completed"}]}""")
            Reply.INCOMPLETE -> respond(200, """{"id":"resp_1","status":"incomplete","output":[]}""")
            Reply.QUOTA -> respond(429, """{"error":{"message":"You exceeded your current quota","code":"insufficient_quota"}}""")
            Reply.RATE -> respond(429, """{"error":{"message":"Rate limit reached","code":"rate_limit_exceeded"}}""")
            Reply.SERVER_ERROR -> respond(500, """{"error":{"message":"oops"}}""")
            Reply.STALL -> {
                // Wait for the client to hang up: read returns -1 or fails once the connection closes.
                runCatching { while (input.read() != -1) Unit }
                hungUp.countDown()
            }
        }
    }

    val responses get() = seen.filter { it.path == "/v1/responses" }

    override fun close() = server.close()
}

/** A vault on a fresh store and installation key, as the server keeps one. */
internal fun scratchVault(): Pair<CredentialVault, java.nio.file.Path> {
    val root = Files.createTempDirectory("vault-")
    val keyFile = root.resolve("install.tink").also(::initializeKey)
    val key = readKey(keyFile)
    val store = Store(root.resolve("db"), root.resolve("assets"))
    // Credentials belong to readers, so the store needs the readers the tests name.
    store.transaction { db ->
        val source = installSource(db, 1, "https://fixture.test", null)
        db.createStatement().use { sql ->
            listOf("reader-a", "reader-b", "reader-c").forEachIndexed { i, id ->
                sql.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('$id','${source.id}',${i + 1},'Reader',X'00',1)")
            }
        }
    }
    return CredentialVault(store, { key }) to root
}

class OpenAiKeyProviderContractTest : ProviderContract() {
    override fun subject(): Subject = object : Subject {
        val api = StandInOpenAi().also { it.valid += GOOD }
        val vault = scratchVault().first
        override val provider = OpenAiKeyProvider(vault, "gpt-test-1", api.base)
        override val passage = Qualification.fixtureText
        override val goodCode = GOOD
        override val refusedCode = "sk-" + "r".repeat(40)
        override fun stallNextRun() { api.next = StandInOpenAi.Reply.STALL }
        override val sent get() = api.responses.size
        override fun ungroundNextAnswer() { api.next = StandInOpenAi.Reply.UNGROUNDED }
        override fun interruptNextAnswer() { api.next = StandInOpenAi.Reply.SERVER_ERROR }
        override fun revoke(reader: String) { api.valid -= GOOD }
        override val configuredHosts = listOf("127.0.0.1")
        override val waived = mapOf(Steer.LIMITED to
            "OpenAI's API lists no output limit or structured-output support to check before sending, and the model is fixed")
        override fun close() = api.close()
    }

    companion object {
        val GOOD = "sk-" + "g".repeat(40)
    }
}

class OpenAiKeyProviderTest {
    private val api = StandInOpenAi()
    private val vault = scratchVault().first
    private val provider = OpenAiKeyProvider(vault, "gpt-test-1", api.base)
    private val keyA = "sk-a" + "1".repeat(40)
    private val keyB = "sk-b" + "2".repeat(40)

    @AfterTest fun close() = api.close()

    private fun link(reader: String, key: String) = runBlocking {
        val signIn = provider.beginSignIn(reader)
        assertEquals("https://platform.openai.com/api-keys", signIn.authorizeUrl)
        signIn.submit(signIn.prepare(key))
    }

    private fun explain(reader: String) = runBlocking { provider.run(TaskRequest(reader, "explain", listOf(Qualification.fixtureText))) }

    private fun refused(reader: String = "reader-a"): ProviderFailure = assertFailsWith { explain(reader) }

    private fun assertClean(failure: ProviderFailure, vararg secrets: String) {
        val text = listOfNotNull(failure.message, failure.detail, failure.cause?.message, failure.toString()).joinToString(" ")
        for (secret in secrets.toList() + Qualification.fixtureText) assertFalse(secret in text, "an error repeated a key or the passage")
    }

    @Test fun aKeyIsCheckedBeforeItIsStoredAndOnlyThenUsedForItsOwnReader() {
        api.valid += setOf(keyA, keyB)
        assertEquals(AccountStatus.CONNECTED, link("reader-a", keyA))
        assertEquals(AccountStatus.CONNECTED, link("reader-b", keyB))
        assertEquals("/v1/models", api.seen.first().path)
        explain("reader-a")
        explain("reader-b")
        assertEquals(listOf("Bearer $keyA", "Bearer $keyB"), api.responses.map { it.authorization })
        // The key is only in the vault, sealed.
        assertEquals(keyA, vault.use("reader-a", VaultSlot.OPENAI) { it.reveal() })
    }

    @Test fun aRefusedKeyIsNeverStoredOrRepeated() {
        val bad = "sk-" + "x".repeat(40)
        val signIn = runBlocking { provider.beginSignIn("reader-a") }
        val failure = assertFailsWith<ProviderFailure> { runBlocking { signIn.submit(signIn.prepare(bad)) } }
        assertEquals(ProviderProblem.SIGN_IN_FAILED, failure.problem)
        assertClean(failure, bad)
        assertNull(vault.state("reader-a", VaultSlot.OPENAI))
        for (paste in listOf("", "sk- spaced key ${"x".repeat(30)}", "pk-" + "x".repeat(40), "sk-short")) {
            val format = assertFailsWith<ProviderFailure> { signIn.prepare(paste) }
            assertEquals(ProviderProblem.SIGN_IN_CODE_FORMAT, format.problem)
            if (paste.length > 4) assertClean(format, paste)
        }
        // Bracketed-paste markers and surrounding space are removed.
        assertEquals(keyA, signIn.prepare("  \u001b[200~$keyA\u001b[201~\n"))
    }

    @Test fun theRequestIsStoredOffToolFreeAndGrounded() {
        api.valid += keyA
        link("reader-a", keyA)
        val result = explain("reader-a")
        val body = Json.parseToJsonElement(api.responses.single().body).jsonObject
        assertEquals("false", body["store"]!!.jsonPrimitive.content)
        assertEquals(0, body["tools"]!!.jsonArray.size)
        assertEquals("gpt-test-1", body["model"]!!.jsonPrimitive.content)
        assertEquals(Qualification.fixtureText, body["input"]!!.jsonPrimitive.content)
        assertEquals("json_schema", (body["text"]!!.jsonObject["format"] as JsonObject)["type"]!!.jsonPrimitive.content)
        val draft = result.draft as Draft.Explanation
        assertTrue(draft.evidence in Qualification.fixtureText)
        assertEquals("resp_123", result.usage.reference)
        assertEquals(41L, result.usage.inputUnits)
        assertEquals(17L, result.usage.outputUnits)
        assertEquals("gpt-test-1-2026", result.usage.model)
        assertNull(result.usage.cost, "OpenAI reports no price, so the cost stays unknown")
        assertEquals(listOf("127.0.0.1"), result.usage.destinations)
    }

    @Test fun anotherModelOrTaskIsRefusedBeforeAnythingIsSent() {
        api.valid += keyA
        link("reader-a", keyA)
        for (request in listOf(TaskRequest("reader-a", "explain", listOf(Qualification.fixtureText), model = "gpt-other"),
            TaskRequest("reader-a", "recap", listOf(Qualification.fixtureText)))) {
            assertEquals(ProviderProblem.UNSUPPORTED, assertFailsWith<ProviderFailure> { runBlocking { provider.run(request) } }.problem)
        }
        assertTrue(api.responses.isEmpty())
    }

    @Test fun aKeyOpenAiRefusesMarksTheSlotForRelinkingWithoutRepeatingIt() {
        api.valid += keyA
        link("reader-a", keyA)
        api.valid -= keyA
        val failure = refused()
        assertEquals(ProviderProblem.SIGNED_OUT, failure.problem)
        assertClean(failure, keyA, keyA.takeLast(8))
        assertEquals("needs_relink", vault.state("reader-a", VaultSlot.OPENAI))
        assertEquals(AccountStatus.SIGNED_OUT, runBlocking { provider.status("reader-a") })
        // A key that needs relinking is never sent again.
        assertEquals(ProviderProblem.SIGNED_OUT, refused().problem)
        assertEquals(1, api.responses.size)
    }

    @Test fun eachRefusalHasItsOwnCategoryAndNothingIsRetried() {
        api.valid += keyA
        link("reader-a", keyA)
        val cases = listOf(
            StandInOpenAi.Reply.QUOTA to ProviderProblem.ACCOUNT,
            StandInOpenAi.Reply.RATE to ProviderProblem.UNAVAILABLE,
            StandInOpenAi.Reply.SERVER_ERROR to ProviderProblem.UNAVAILABLE,
            StandInOpenAi.Reply.UNGROUNDED to ProviderProblem.FAILED,
            StandInOpenAi.Reply.TOOL_CALL to ProviderProblem.FAILED,
            StandInOpenAi.Reply.INCOMPLETE to ProviderProblem.FAILED,
        )
        for ((reply, problem) in cases) {
            val before = api.responses.size
            api.next = reply
            val failure = refused()
            assertEquals(problem, failure.problem, reply.name)
            assertClean(failure, keyA)
            assertEquals(before + 1, api.responses.size, "$reply was sent once, with no retry")
        }
        assertEquals("linked", vault.state("reader-a", VaultSlot.OPENAI), "only a refused key needs relinking")
    }

    @Test fun cancellingClosesTheUpstreamRequest() {
        api.valid += keyA
        link("reader-a", keyA)
        api.next = StandInOpenAi.Reply.STALL
        runBlocking {
            val task = async(Dispatchers.Default) { provider.run(TaskRequest("reader-a", "explain", listOf(Qualification.fixtureText))) }
            delay(300)
            withTimeout(10_000) { task.cancel(); task.join() }
        }
        assertTrue(api.hungUp.await(10, TimeUnit.SECONDS), "the stand-in saw the connection close")
    }

    @Test fun disconnectRemovesOnlyThatReadersKey() {
        api.valid += setOf(keyA, keyB)
        link("reader-a", keyA)
        link("reader-b", keyB)
        runBlocking { provider.disconnect("reader-a") }
        assertNull(vault.state("reader-a", VaultSlot.OPENAI))
        assertEquals(AccountStatus.CONNECTED, runBlocking { provider.status("reader-b") })
        assertEquals(ProviderProblem.SIGNED_OUT, refused("reader-a").problem)
    }

    @Test fun readersCannotUseTheRouteUntilItsPathQualifies() {
        api.valid += keyA
        link("reader-a", keyA)
        // OpenAI's routes sit under the ChatGPT provider; OpenRouter's qualified key path must not stand in for it.
        val core = ReaderProviders(provider, Provider.CHATGPT)
        val failure = assertFailsWith<ReaderFailure> {
            runBlocking { core.run("reader-a", TaskRequest("reader-a", "explain", listOf(Qualification.fixtureText))) }
        }
        assertEquals("intelligence_conflict", failure.reason)
        assertTrue(api.responses.isEmpty())
    }

    @Test fun aReaderCannotPasteIntoAServerOnlySlot() {
        assertFalse(VaultSlot.CODEX.readerLinked)
        assertTrue(vault.slots().none { it.provider == "codex" })
        assertTrue(vault.slots().any { it.provider == "openai" })
    }
}
