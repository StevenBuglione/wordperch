package wordperch.server

import com.sun.net.httpserver.HttpServer
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.ReaderAccounts
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.server.http.readerCookie
import wordperch.server.library.LibrarySetup
import wordperch.server.providers.AiSignIns
import wordperch.server.providers.ClaudeProvider
import wordperch.server.providers.DeviceAuthorization
import wordperch.server.providers.DeviceCodeAccounts
import wordperch.server.providers.ReaderProviders
import wordperch.server.providers.VaultKeys
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot
import wordperch.study.providers.Provider
import java.net.InetSocketAddress
import java.net.URI
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * A device-code sign-in (RFC 8628) end to end (#101): a stand-in provider on 127.0.0.1, the reader's routes, and the
 * reader's vault. The token reaches only the vault. No real provider, account or network is used; the OpenRouter slot
 * stands in for the provider's own slot.
 */
class DeviceSignInTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val origin = "http://127.0.0.1:12121"
    private val token = "synthetic-access-" + "51c0".repeat(10)
    private val refresh = "synthetic-refresh-" + "a7e2".repeat(10)

    /** The provider's two endpoints. [answers] are the token endpoint's replies, in order; the last one repeats. */
    private inner class StandInProvider(val answers: List<String>, val page: String = "https://provider.example.test/device") : AutoCloseable {
        val server: HttpServer = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        val polls = AtomicInteger()
        val forms = ConcurrentLinkedQueue<String>()
        val base = URI("http://127.0.0.1:${server.address.port}")

        init {
            server.createContext("/device") { exchange ->
                forms += exchange.requestBody.readAllBytes().decodeToString()
                reply(exchange, 200, """{"device_code":"synthetic-device-code","user_code":"WDJB-MJHT","verification_uri":"$page","expires_in":600,"interval":1}""")
            }
            server.createContext("/token") { exchange ->
                forms += exchange.requestBody.readAllBytes().decodeToString()
                val answer = answers[minOf(polls.getAndIncrement(), answers.size - 1)]
                reply(exchange, if ("error" in answer) 400 else 200, answer)
            }
            server.start()
        }

        private fun reply(exchange: com.sun.net.httpserver.HttpExchange, status: Int, body: String) {
            val bytes = body.encodeToByteArray()
            exchange.responseHeaders.add("Content-Type", "application/json")
            exchange.sendResponseHeaders(status, bytes.size.toLong())
            exchange.responseBody.use { it.write(bytes) }
        }

        fun authorization() = DeviceAuthorization("wordperch-household", base.resolve("/device"), base.resolve("/token"),
            "provider.example.test", "read", allowLoopback = true)

        override fun close() = server.stop(0)
    }

    private class Adapter(accounts: ReaderAccounts) : IntelligenceProvider {
        override val declaration = ClaudeProvider.DECLARATION
        override val accounts: ReaderAccounts = accounts
        override suspend fun run(request: TaskRequest): TaskResult = throw ProviderFailure(ProviderProblem.UNAVAILABLE)
    }

    private val pending = """{"error":"authorization_pending"}"""
    private val slowDown = """{"error":"slow_down"}"""
    private val granted get() = """{"access_token":"$token","refresh_token":"$refresh","token_type":"Bearer","expires_in":3600}"""

    @Test fun theReaderEntersTheCodeAtTheProviderAndTheTokenLandsInTheirVault() {
        StandInProvider(listOf(pending, slowDown, pending, granted)).use { provider ->
            testApplication {
                val root = directory.newFolder().toPath()
                IntelligenceFixture(root).use { f ->
                    val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null).also { it.load() }
                    val vault = CredentialVault(f.store, { setup.active!!.vaultKey })
                    val accounts = DeviceCodeAccounts(provider.authorization(), VaultKeys(vault, VaultSlot.OPENROUTER), minimumInterval = 1, second = 20, sweepEvery = null)
                    val signIns = AiSignIns(listOf(AiSignIns.Entry("claude", "Stand-in", "provider.example.test",
                        ReaderProviders(Adapter(accounts), Provider.CLAUDE))))
                    // The stand-in is listed as Claude, which waits for the owner's switch (#155).
                    wordperch.server.admin.ServerSettings.write(f.store, wordperch.server.admin.ServerSettingsChange(claudeReaders = true))
                    application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup, aiSignIns = signIns) }
                    val seen = StringBuilder()
                    suspend fun HttpResponse.kept() = also { seen.append(bodyAsText()).append('\n') }
                    suspend fun state(cookie: String = "$readerCookie=${f.reader}") = Json.parseToJsonElement(
                        client.get("/api/v2/me/ai") { header(HttpHeaders.Cookie, cookie) }.kept().bodyAsText()
                    ).jsonObject["connections"]!!.jsonArray.single().jsonObject["state"]!!.jsonPrimitive.content

                    val started = client.post("/api/v2/me/ai/claude/sign-in") {
                        header(HttpHeaders.Cookie, "$readerCookie=${f.reader}")
                        header(HttpHeaders.Origin, origin)
                    }.kept()
                    assertEquals(HttpStatusCode.OK, started.status)
                    val view = Json.parseToJsonElement(started.bodyAsText()).jsonObject
                    // The screen shows the code and the provider's own page; nothing to paste back.
                    assertEquals("WDJB-MJHT", view["userCode"]!!.jsonPrimitive.content)
                    assertEquals("https://provider.example.test/device", view["authorizeUrl"]!!.jsonPrimitive.content)
                    assertEquals("provider.example.test", view["domain"]!!.jsonPrimitive.content)

                    // The server polls the provider by itself; the reader's screen only asks how the sign-in stands.
                    val flow = view["flow"]!!.jsonPrimitive.content
                    suspend fun progress(cookie: String = "$readerCookie=${f.reader}") = Json.parseToJsonElement(
                        client.get("/api/v2/me/ai/claude/sign-in/$flow") { header(HttpHeaders.Cookie, cookie) }.kept().bodyAsText()
                    ).jsonObject["state"]!!.jsonPrimitive.content
                    assertEquals("cancelled", progress("$readerCookie=${f.other}"), "another reader learns nothing of this flow")
                    var tries = 0
                    var now = progress()
                    while (now == "waiting" && tries++ < 200) { delay(25); now = progress() }
                    assertEquals("connected", now)
                    assertEquals("cancelled", progress(), "a finished flow is let go")
                    assertEquals("connected", state())
                    assertEquals("signed_out", state("$readerCookie=${f.other}"))
                    assertEquals(4, provider.polls.get(), "pending, slow down, pending, granted; then no more polls")
                    delay(200)
                    assertEquals(4, provider.polls.get())
                    assertTrue(provider.forms.all { "client_id=wordperch-household" in it })
                    assertTrue(provider.forms.drop(1).all { "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code" in it })

                    // The token is sealed in this reader's vault, and no answer carried it.
                    val sealed = vault.use("one", VaultSlot.OPENROUTER) { Json.parseToJsonElement(it.reveal()).jsonObject }
                    assertEquals(token, sealed["access_token"]!!.jsonPrimitive.content)
                    assertEquals(refresh, sealed["refresh_token"]!!.jsonPrimitive.content)
                    assertFalse(token in seen || refresh in seen || "synthetic-device-code" in seen, seen.toString())

                    // Signing out removes it from the vault.
                    client.delete("/api/v2/me/ai/claude") {
                        header(HttpHeaders.Cookie, "$readerCookie=${f.reader}")
                        header(HttpHeaders.Origin, origin)
                    }
                    assertEquals("signed_out", state())
                    // Their Kavita account stays linked (#91); only the AI sign-in goes.
                    assertTrue(vault.statuses("one").none { it.kind == "intelligence" })
                }
            }
        }
    }

    @Test fun aRefusalStopsPollingAndAnotherPageIsRefused(): Unit = runBlocking {
        val keys = MemoryKeys()
        StandInProvider(listOf(pending, """{"error":"access_denied"}""", granted)).use { provider ->
            val signIn = DeviceCodeAccounts(provider.authorization(), keys, minimumInterval = 1, second = 10, sweepEvery = null).beginSignIn("one")
            var tries = 0
            while (provider.polls.get() < 2 && tries++ < 200) delay(10)
            delay(100)
            assertEquals(2, provider.polls.get(), "nothing after access_denied")
            assertNull(keys.stored["one"])
            assertEquals(false, signIn.finished, "the screen can say the provider refused")
            signIn.cancel()
        }
        // A provider that names a page on another host never reaches the reader.
        StandInProvider(listOf(granted), page = "https://elsewhere.example.test/device").use { provider ->
            val failure = assertFailsWith<ProviderFailure> {
                DeviceCodeAccounts(provider.authorization(), keys, minimumInterval = 1, second = 10, sweepEvery = null).beginSignIn("one")
            }
            assertEquals(ProviderProblem.SIGN_IN_FAILED, failure.problem)
            delay(50)
            assertEquals(0, provider.polls.get())
        }
        // A cancelled sign-in stops polling; nothing is pasted, and confirming it fails.
        StandInProvider(listOf(pending)).use { provider ->
            val signIn = DeviceCodeAccounts(provider.authorization(), keys, minimumInterval = 1, second = 10, sweepEvery = null).beginSignIn("one")
            signIn.cancel()
            delay(100)
            assertEquals(0, provider.polls.get())
            assertEquals(ProviderProblem.SIGN_IN_CODE_FORMAT, assertFailsWith<ProviderFailure> { signIn.prepare("anything") }.problem)
            assertEquals(ProviderProblem.SIGN_IN_FAILED, assertFailsWith<ProviderFailure> { signIn.submit(signIn.prepare(" ")) }.problem)
        }
        // Confirming waits for the provider's answer, as the contract for device codes says.
        StandInProvider(listOf(pending, granted)).use { provider ->
            val signIn = DeviceCodeAccounts(provider.authorization(), keys, minimumInterval = 1, second = 10, sweepEvery = null).beginSignIn("two")
            assertNull(signIn.finished)
            assertEquals(wordperch.plugin.api.AccountStatus.CONNECTED, signIn.submit(signIn.prepare("")))
            assertTrue(keys.stored.getValue("two").contains(token))
        }
        // Plain http is only for these loopback stand-ins.
        assertFailsWith<IllegalArgumentException> {
            DeviceAuthorization("id", URI("http://provider.example.test/device"), URI("https://provider.example.test/token"), "provider.example.test")
        }
    }

    private class MemoryKeys : wordperch.server.providers.ReaderKeys {
        val stored = java.util.concurrent.ConcurrentHashMap<String, String>()
        override fun has(reader: String) = stored.containsKey(reader)
        override fun key(reader: String) = stored[reader]?.let { wordperch.server.vault.VaultSecret(it) }
        override fun link(reader: String, key: String) { stored[reader] = key }
        override fun refused(reader: String) {}
        override fun remove(reader: String) { stored.remove(reader) }
    }
}
