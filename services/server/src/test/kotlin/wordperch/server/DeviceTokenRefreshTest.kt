package wordperch.server

import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.DeviceSignInEndpoints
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
import wordperch.server.providers.HouseholdClients
import wordperch.server.providers.ReaderKeys
import wordperch.server.providers.ReaderProviders
import wordperch.server.providers.VaultKeys
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSecret
import wordperch.server.vault.VaultSlot
import wordperch.study.providers.Provider
import java.net.InetSocketAddress
import java.net.URI
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ConcurrentLinkedQueue
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * The second half of a device sign-in (#101): the endpoints and client a provider declares, and keeping each reader's
 * token fresh. Everything runs against a stand-in on 127.0.0.1 that answers for `provider.example.test`; no real
 * provider, account or network is used.
 */
class DeviceTokenRefreshTest {
    @get:Rule
    val directory = TemporaryFolder()

    private fun access(n: Int) = "synthetic-access-$n-" + "51c0".repeat(8)
    private fun refresh(n: Int) = "synthetic-refresh-$n-" + "a7e2".repeat(8)

    /**
     * The provider's endpoints. The token endpoint answers a device-code poll with token 1; a refresh with [refreshAnswer],
     * which by default issues the next token and rotates the refresh token.
     */
    private inner class StandIn(answer: ((Int) -> Pair<Int, String>)? = null) : AutoCloseable {
        var refreshAnswer: (Int) -> Pair<Int, String> = answer ?: { n -> 200 to granted(n) }
        val server: HttpServer = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        val forms = ConcurrentLinkedQueue<String>()
        val registrations = ConcurrentLinkedQueue<String>()
        var refreshes = 0
        val port get() = server.address.port

        init {
            server.createContext("/register") { exchange ->
                registrations += exchange.requestBody.readAllBytes().decodeToString()
                reply(exchange, 201, """{"client_id":"registered-household-7","client_secret":"synthetic-secret-never-kept"}""")
            }
            server.createContext("/device") { exchange ->
                forms += exchange.requestBody.readAllBytes().decodeToString()
                reply(exchange, 200, """{"device_code":"synthetic-device-code","user_code":"WDJB-MJHT","verification_uri":"https://provider.example.test/device","expires_in":600,"interval":1}""")
            }
            server.createContext("/token") { exchange ->
                val form = exchange.requestBody.readAllBytes().decodeToString()
                forms += form
                if ("grant_type=refresh_token" in form) {
                    val (status, body) = synchronized(this) { refreshAnswer(++refreshes + 1) }
                    reply(exchange, status, body)
                } else reply(exchange, 200, granted(1))
            }
            server.start()
        }

        fun granted(n: Int, lifetime: Long = 3600) =
            """{"access_token":"${access(n)}","refresh_token":"${refresh(n)}","token_type":"Bearer","expires_in":$lifetime}"""

        private fun reply(exchange: HttpExchange, status: Int, body: String) {
            val bytes = body.encodeToByteArray()
            exchange.responseHeaders.add("Content-Type", "application/json")
            exchange.sendResponseHeaders(status, bytes.size.toLong())
            exchange.responseBody.use { it.write(bytes) }
        }

        /** Sends `https://provider.example.test/…` to this stand-in; the declared addresses are what core checks. */
        val via: (URI) -> URI = { uri ->
            assertEquals("provider.example.test", uri.host, "core only ever calls the declared host")
            URI("http://127.0.0.1:$port${uri.rawPath}")
        }

        override fun close() = server.stop(0)
    }

    private val declared = DeviceSignInEndpoints(
        host = "provider.example.test",
        deviceEndpoint = "https://provider.example.test/device",
        tokenEndpoint = "https://provider.example.test/token",
        verificationHost = "provider.example.test",
        scope = "read",
        registrationEndpoint = "https://provider.example.test/register",
    )

    private class MemoryKeys : ReaderKeys {
        val stored = ConcurrentHashMap<String, String>()
        val refused = ConcurrentLinkedQueue<String>()
        override fun has(reader: String) = stored.containsKey(reader)
        override fun key(reader: String) = stored[reader]?.let { VaultSecret(it) }
        override fun link(reader: String, key: String) { stored[reader] = key }
        override fun refused(reader: String) { refused += reader; stored.remove(reader) }
        override fun remove(reader: String) { stored.remove(reader) }
        override fun readers() = stored.keys.sorted()
        fun sealed(reader: String) = Json.parseToJsonElement(stored.getValue(reader)).jsonObject
    }

    private class MemoryClients : HouseholdClients {
        val kept = ConcurrentHashMap<String, String>()
        override fun clientId(provider: String, register: () -> String) = kept.getOrPut(provider, register)
    }

    private suspend fun signIn(accounts: DeviceCodeAccounts, reader: String) {
        val signIn = accounts.beginSignIn(reader)
        signIn.submit(signIn.prepare(""))
    }

    @Test fun aDeclaredProviderIsRegisteredOnceAsAPublicClient(): Unit = runBlocking {
        StandIn().use { provider ->
            val clients = MemoryClients()
            val keys = MemoryKeys()
            val accounts = DeviceCodeAccounts(DeviceAuthorization.declared("stand-in", declared, clients, via = provider.via), keys,
                minimumInterval = 1, second = 10, sweepEvery = null)
            assertTrue(provider.registrations.isEmpty(), "nothing is registered until a reader signs in")
            signIn(accounts, "one")
            signIn(accounts, "two")
            assertEquals(1, provider.registrations.size, "the household registers once")
            val registration = Json.parseToJsonElement(provider.registrations.single()).jsonObject
            assertEquals("none", registration["token_endpoint_auth_method"]!!.jsonPrimitive.content)
            assertTrue("urn:ietf:params:oauth:grant-type:device_code" in registration["grant_types"].toString())
            assertEquals("registered-household-7", clients.kept["stand-in"])
            assertFalse(clients.kept.values.any { "secret" in it }, "a client secret is never kept")
            assertTrue(provider.forms.all { "client_id=registered-household-7" in it }, provider.forms.toString())
            assertEquals(access(1), keys.sealed("one")["access_token"]!!.jsonPrimitive.content)
        }
    }

    @Test fun aDeclarationOffItsHostIsRefusedBeforeAnyCall() {
        for (wrong in listOf(
            declared.copy(tokenEndpoint = "https://elsewhere.example.test/token"),
            declared.copy(registrationEndpoint = "https://provider.example.test.elsewhere.test/register"),
            declared.copy(deviceEndpoint = "http://provider.example.test/device"),
        )) assertFailsWith<IllegalArgumentException> { DeviceAuthorization.declared("stand-in", wrong, MemoryClients()) }
    }

    @Test fun tokensAreRefreshedBeforeTheyExpireWithJitter(): Unit = runBlocking {
        StandIn().use { provider ->
            var now = 1_000_000L
            val keys = MemoryKeys()
            val jitters = ArrayDeque(listOf(0L, 300L, 120L, 120L, 0L))
            val accounts = DeviceCodeAccounts(DeviceAuthorization.declared("stand-in", declared, MemoryClients(), via = provider.via), keys,
                now = { now }, minimumInterval = 1, second = 10, jitter = { jitters.removeFirst() }, sweepEvery = null)
            signIn(accounts, "one")
            signIn(accounts, "two")
            // Each token refreshes 5 minutes early plus its own jitter, so readers' refreshes spread out.
            val one = keys.sealed("one")
            val two = keys.sealed("two")
            assertEquals(now + 3600, one["expires_at"]!!.jsonPrimitive.long)
            assertEquals(now + 3600 - 300, one["refresh_at"]!!.jsonPrimitive.long)
            assertEquals(now + 3600 - 600, two["refresh_at"]!!.jsonPrimitive.long)

            // Before it is due, a task uses the token as it is.
            now += 2900
            assertEquals(access(1), accounts.accessToken("one")!!.reveal())
            assertEquals(0, accounts.refreshDue())
            assertEquals(0, provider.refreshes)

            // The sweep refreshes only the reader whose token is due.
            now += 100
            assertEquals(1, accounts.refreshDue())
            assertEquals(1, provider.refreshes)
            assertEquals(access(1), keys.sealed("one")["access_token"]!!.jsonPrimitive.content)
            val refreshed = keys.sealed("two")
            assertEquals(access(2), refreshed["access_token"]!!.jsonPrimitive.content)
            assertEquals(refresh(2), refreshed["refresh_token"]!!.jsonPrimitive.content, "the rotated refresh token is kept")
            assertEquals(now + 3600 - 420, refreshed["refresh_at"]!!.jsonPrimitive.long)
            val form = provider.forms.last()
            assertTrue("grant_type=refresh_token" in form && "refresh_token=${refresh(1)}" in form && "client_id=registered-household-7" in form)

            // A task that finds its token due refreshes it first.
            now += 300
            assertEquals(access(3), accounts.accessToken("one")!!.reveal())
            assertEquals(2, provider.refreshes)

            // A provider that keeps the refresh token leaves the old one in place.
            provider.refreshAnswer = { n -> 200 to """{"access_token":"${access(n)}","expires_in":120}""" }
            now = keys.sealed("one")["refresh_at"]!!.jsonPrimitive.long
            assertEquals(access(4), accounts.accessToken("one")!!.reveal())
            val short = keys.sealed("one")
            assertEquals(refresh(3), short["refresh_token"]!!.jsonPrimitive.content)
            // A short-lived token is never refreshed before half its life.
            assertEquals(now + 60, short["refresh_at"]!!.jsonPrimitive.long)
            assertTrue(keys.refused.isEmpty())
        }
    }

    @Test fun aFailureThatMayPassKeepsTheTokenUntilItExpires(): Unit = runBlocking {
        StandIn(answer = { 503 to """{"message":"busy"}""" }).use { provider ->
            var now = 1_000_000L
            val keys = MemoryKeys()
            val accounts = DeviceCodeAccounts(DeviceAuthorization.declared("stand-in", declared, MemoryClients(), via = provider.via), keys,
                now = { now }, minimumInterval = 1, second = 10, jitter = { 0 }, sweepEvery = null)
            signIn(accounts, "one")
            now += 3400
            assertEquals(access(1), accounts.accessToken("one")!!.reveal(), "still valid, so still used")
            assertEquals(0, accounts.refreshDue())
            assertTrue(keys.refused.isEmpty())
            now += 200
            assertNull(accounts.accessToken("one"), "expired and not refreshed")
            assertEquals(listOf("one"), keys.refused.toList())
        }
    }

    private class Adapter(accounts: ReaderAccounts) : IntelligenceProvider {
        override val declaration = ClaudeProvider.DECLARATION
        override val accounts: ReaderAccounts = accounts
        override suspend fun run(request: TaskRequest): TaskResult = throw ProviderFailure(ProviderProblem.UNAVAILABLE)
    }

    @Test fun aRefusedRefreshAsksTheReaderToSignInAgain() {
        StandIn(answer = { 400 to """{"error":"invalid_grant"}""" }).use { provider ->
            testApplication {
                val root = directory.newFolder().toPath()
                IntelligenceFixture(root).use { f ->
                    val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null).also { it.load() }
                    val vault = CredentialVault(f.store, { setup.active!!.vaultKey })
                    var now = System.currentTimeMillis() / 1000
                    val accounts = DeviceCodeAccounts(DeviceAuthorization.declared("stand-in", declared, MemoryClients(), via = provider.via),
                        VaultKeys(vault, VaultSlot.CODEX), now = { now }, minimumInterval = 1, second = 10, jitter = { 0 }, sweepEvery = null)
                    val signIns = AiSignIns(listOf(AiSignIns.Entry("claude", "Stand-in", "provider.example.test",
                        ReaderProviders(Adapter(accounts), Provider.CLAUDE), slot = VaultSlot.CODEX)))
                    // The stand-in is listed as Claude, which waits for the owner's switch (#155).
                    wordperch.server.admin.ServerSettings.write(f.store, wordperch.server.admin.ServerSettingsChange(claudeReaders = true))
                    application { wordperch(f.store, WebConfig(setOf("http://127.0.0.1:12121"), "", root), setup, aiSignIns = signIns) }
                    suspend fun state() = Json.parseToJsonElement(
                        client.get("/api/v2/me/ai") { header(HttpHeaders.Cookie, "$readerCookie=${f.reader}") }.bodyAsText()
                    ).jsonObject["connections"]!!.jsonArray.single().jsonObject["state"]!!.jsonPrimitive.content

                    signIn(accounts, "one")
                    assertEquals("connected", state())
                    now += 3300
                    assertEquals(0, accounts.refreshDue())
                    assertEquals("needs_sign_in", state(), "the provider refused the refresh token")
                    assertEquals("needs_relink", vault.state("one", VaultSlot.CODEX))
                    assertNull(accounts.accessToken("one"))
                    delay(10)
                    assertEquals(1, provider.refreshes, "a refused token is not tried again")
                }
            }
        }
    }
}
