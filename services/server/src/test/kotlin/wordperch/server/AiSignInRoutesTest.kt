package wordperch.server

import io.ktor.client.HttpClient
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.http.isSuccess
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.ReaderAccounts
import wordperch.plugin.api.SignIn
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.server.http.displayCookie
import wordperch.server.http.readerCookie
import wordperch.server.library.LibrarySetup
import wordperch.server.providers.AiSignIns
import wordperch.server.providers.ClaudeProvider
import wordperch.server.providers.ReaderProviders
import wordperch.study.providers.Provider
import java.util.concurrent.ConcurrentHashMap
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Signing in to AI providers from any device except the TV (#101), with a stand-in provider whose "token" stays in
 * this process. No real provider, account or network is used.
 */
class AiSignInRoutesTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val origin = "http://127.0.0.1:12121"
    private val token = "synthetic-provider-token-" + "9e1d".repeat(8)

    /** A provider that keeps each reader's token in memory and accepts one code. */
    private class StandIn(private val token: String) : IntelligenceProvider, ReaderAccounts {
        val tokens = ConcurrentHashMap<String, String>()
        val begun = mutableListOf<String>()
        override val declaration = ClaudeProvider.DECLARATION
        override val accounts: ReaderAccounts get() = this
        override suspend fun run(request: TaskRequest): TaskResult = throw ProviderFailure(ProviderProblem.UNAVAILABLE)
        override suspend fun status(reader: String) = if (tokens.containsKey(reader)) AccountStatus.CONNECTED else AccountStatus.SIGNED_OUT
        override suspend fun disconnect(reader: String): Disconnection { tokens.remove(reader); return Disconnection.REMOVED }
        override suspend fun beginSignIn(reader: String): SignIn {
            begun += reader
            return object : SignIn {
                override val authorizeUrl = "https://claude.ai/oauth/authorize?state=synthetic"
                override val domain = "claude.ai"
                override fun prepare(pasted: String) = pasted.trim().takeIf { Regex("[A-Za-z0-9-]{8,64}").matches(it) }
                    ?: throw ProviderFailure(ProviderProblem.SIGN_IN_CODE_FORMAT)
                override suspend fun submit(code: String): AccountStatus {
                    if (code != "good-code-123") throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED)
                    tokens[reader] = token
                    return AccountStatus.CONNECTED
                }
                override fun cancel() {}
            }
        }
    }

    private fun serve(off: Set<wordperch.server.frontdoor.KotlinRunner> = emptySet(), check: suspend Scope.() -> Unit) = testApplication {
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root).use { f ->
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null).also { it.load() }
            val provider = StandIn(token)
            val signIns = AiSignIns(listOf(AiSignIns.Entry("claude", "Claude", "claude.ai", ReaderProviders(provider, Provider.CLAUDE))))
            // The stand-in is listed as Claude, which waits for the owner's switch (#155).
            wordperch.server.admin.ServerSettings.write(f.store, wordperch.server.admin.ServerSettingsChange(claudeReaders = true))
            application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup, aiSignIns = signIns, off = off) }
            Scope(client, f, provider).check()
        }
    }

    private inner class Scope(val client: HttpClient, val f: IntelligenceFixture, val provider: StandIn) {
        val seen = StringBuilder()
        val reader get() = "$readerCookie=${f.reader}"
        val other get() = "$readerCookie=${f.other}"
        val tv get() = "$displayCookie=${f.tv}"

        suspend fun HttpResponse.kept() = also { seen.append(bodyAsText()).append('\n') }
        suspend fun get(cookie: String) = client.get("/api/v2/me/ai") { header(HttpHeaders.Cookie, cookie) }.kept()
        suspend fun post(path: String, cookie: String, body: String? = null, from: String = origin) = client.post("/api/v2/me/ai/$path") {
            header(HttpHeaders.Cookie, cookie)
            header(HttpHeaders.Origin, from)
            if (body != null) { contentType(ContentType.Application.Json); setBody(body) }
        }.kept()
        suspend fun delete(path: String, cookie: String) = client.delete("/api/v2/me/ai/$path") {
            header(HttpHeaders.Cookie, cookie)
            header(HttpHeaders.Origin, origin)
        }.kept()
        suspend fun json(response: HttpResponse): JsonObject = Json.parseToJsonElement(response.bodyAsText()).jsonObject
        suspend fun state(cookie: String) = json(get(cookie))["connections"]!!.jsonArray.single().jsonObject["state"]!!.jsonPrimitive.content
    }

    @Test fun aReaderConnectsWithTheProvidersCodeAndTheTokenStaysOnTheServer() = serve {
        assertEquals("signed_out", state(reader))
        // The reader sees what the provider declared before connecting (#27): its tasks, who pays and what it keeps.
        val offered = json(get(reader))["connections"]!!.jsonArray.single().jsonObject
        assertEquals(ClaudeProvider.DECLARATION.tasks.map { it.task }, offered["tasks"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals(ClaudeProvider.DECLARATION.disclosure.cost, offered["cost"]!!.jsonPrimitive.content)
        assertEquals(ClaudeProvider.DECLARATION.disclosure.dataHandling, offered["dataHandling"]!!.jsonPrimitive.content)
        val started = post("claude/sign-in", reader)
        assertEquals(HttpStatusCode.OK, started.status)
        assertEquals("no-store", started.headers[HttpHeaders.CacheControl])
        val flow = json(started)
        assertEquals("claude.ai", flow["domain"]!!.jsonPrimitive.content)
        assertTrue(flow["authorizeUrl"]!!.jsonPrimitive.content.startsWith("https://claude.ai/"))
        val id = flow["flow"]!!.jsonPrimitive.content
        // A code in the wrong shape keeps the sign-in open; a wrong one ends it.
        assertEquals(HttpStatusCode.Conflict.value / 100, post("claude/sign-in/$id", reader, """{"code":"no"}""").status.value / 100)
        // Another reader can't finish this reader's sign-in.
        assertFalse(post("claude/sign-in/$id", other, """{"code":"good-code-123"}""").status.isSuccess())
        val done = post("claude/sign-in/$id", reader, """{"code":"good-code-123"}""")
        assertEquals(HttpStatusCode.OK, done.status)
        assertEquals("connected", json(done)["state"]!!.jsonPrimitive.content)
        // The flow is single-use.
        assertFalse(post("claude/sign-in/$id", reader, """{"code":"good-code-123"}""").status.isSuccess())
        // Every device of this reader sees the connection, the TV included; the other reader doesn't.
        assertEquals("connected", state(reader))
        assertEquals("connected", state(tv))
        assertEquals("signed_out", state(other))
        // Signing out on any of the reader's devices removes it at the server.
        val removed = delete("claude", reader)
        assertEquals("true", json(removed)["removed"]!!.jsonPrimitive.content)
        assertEquals("signed_out", state(tv))
        // No answer ever carried the provider's token.
        assertFalse(token in seen.toString(), seen.toString())
        assertEquals("good-code-123" in seen.toString(), false)
    }

    /**
     * Once the front door runs Intelligence (`intelligence-runs`, #268) it holds every sign-in and QR handoff: one that
     * still reaches this process is refused with the provider's `*_unavailable` (503), and the provider never hears of
     * it. Listing the reader's accounts still works.
     */
    @Test fun withIntelligenceRunsOffNoSignInOrHandoffStartsHere() = serve(setOf(wordperch.server.frontdoor.KotlinRunner.INTELLIGENCE_RUNS)) {
        for (refused in listOf(post("claude/sign-in", reader), post("claude/handoff", reader), post("claude/handoff", tv),
            post("claude/handoff/redeem", reader, """{"reference":"x"}"""))) {
            assertEquals(HttpStatusCode.ServiceUnavailable, refused.status)
            assertEquals("claude_unavailable", json(refused)["code"]!!.jsonPrimitive.content)
        }
        // The usual refusals still come first.
        assertEquals(HttpStatusCode.Forbidden, post("claude/sign-in", tv).status)
        assertEquals(HttpStatusCode.NotFound, post("nobody/sign-in", reader).status)
        assertTrue(provider.begun.isEmpty())
        assertEquals("signed_out", state(reader))
    }

    @Test fun theTvOnlyShowsTheConnectionAndNeverStartsASignIn() = serve {
        val view = json(get(tv))
        assertEquals("false", view["signInHere"]!!.jsonPrimitive.content)
        assertEquals("true", json(get(reader))["signInHere"]!!.jsonPrimitive.content)
        val refused = post("claude/sign-in", tv)
        assertEquals(HttpStatusCode.Forbidden, refused.status)
        assertTrue("ai_sign_in_on_tv" in refused.bodyAsText())
        assertEquals(HttpStatusCode.Forbidden, delete("claude", tv).status)
        assertEquals(HttpStatusCode.Forbidden, post("claude/handoff/redeem", tv, """{"reference":"x"}""").status)
        // The TV may show a QR code for its reader. Only that reader's phone can redeem it, and the sign-in happens there.
        val shown = json(post("claude/handoff", tv))["reference"]!!.jsonPrimitive.content
        assertTrue(provider.begun.isEmpty())
        assertFalse(post("claude/handoff/redeem", other, """{"reference":"$shown"}""").status.isSuccess())
        val again = json(post("claude/handoff", tv))["reference"]!!.jsonPrimitive.content
        assertEquals(HttpStatusCode.OK, post("claude/handoff/redeem", reader, """{"reference":"$again"}""").status)
        assertEquals(listOf("one"), provider.begun)
        // Nobody signed in gets nothing.
        assertEquals(HttpStatusCode.Unauthorized, client.get("/api/v2/me/ai").status)
    }

    @Test fun aQrHandoffIsSingleUseAndOnlyForTheSameReader() = serve {
        val handoff = json(post("claude/handoff", reader))
        val reference = handoff["reference"]!!.jsonPrimitive.content
        assertTrue(handoff["expiresAt"]!!.jsonPrimitive.content.toLong() > 0)
        // The reference is all the QR code carries: no token, code or reader.
        assertFalse(f.reader in reference)
        // A different reader's phone is refused, and the reference is used up.
        val wrong = post("claude/handoff/redeem", other, """{"reference":"$reference"}""")
        assertFalse(wrong.status.isSuccess())
        val again = post("claude/handoff/redeem", reader, """{"reference":"$reference"}""")
        assertFalse(again.status.isSuccess())
        // A fresh reference redeemed by the same reader's phone starts the provider's own sign-in there.
        val fresh = json(post("claude/handoff", reader))["reference"]!!.jsonPrimitive.content
        val phone = client.post("/api/v2/me/ai/claude/handoff/redeem") {
            header(HttpHeaders.Cookie, reader)
            header(HttpHeaders.Origin, origin)
            header("X-WordPerch-Surface", "phone")
            contentType(ContentType.Application.Json)
            setBody("""{"reference":"$fresh"}""")
        }
        assertEquals(HttpStatusCode.OK, phone.status)
        assertEquals("claude.ai", json(phone)["domain"]!!.jsonPrimitive.content)
        assertEquals(listOf("one"), provider.begun)
    }

    @Test fun anUnknownProviderOrAnotherSiteIsRefused() = serve {
        assertEquals(HttpStatusCode.NotFound, post("gemini/sign-in", reader).status)
        assertEquals(HttpStatusCode.Forbidden, post("claude/sign-in", reader, from = "https://elsewhere.test").status)
        // Cancelling a flow that isn't the reader's does nothing.
        val id = json(post("claude/sign-in", reader))["flow"]!!.jsonPrimitive.content
        assertEquals(HttpStatusCode.NoContent, delete("claude/sign-in/$id", other).status)
        assertEquals(HttpStatusCode.OK, post("claude/sign-in/$id", reader, """{"code":"good-code-123"}""").status)
    }

    @Test fun noProviderIsOnByDefault() {
        assertTrue(AiSignIns().entries.isEmpty())
    }
}
