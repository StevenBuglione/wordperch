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
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.security.MessageDigest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.intelligence.claude.ClaudeBinaries
import wordperch.server.admin.ServerSettings
import wordperch.server.admin.ServerSettingsChange
import wordperch.server.http.cookieName
import wordperch.server.http.displayCookie
import wordperch.server.http.readerCookie
import wordperch.server.library.LibrarySetup
import wordperch.server.providers.AiSignIns
import wordperch.server.providers.ClaudeProvider
import wordperch.server.providers.ClaudeVolumes
import wordperch.server.providers.ReaderProviders
import wordperch.study.providers.Provider
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Each reader's own Claude plan through the HTTP routes (#155): WordPerch's real Claude provider over a stand-in
 * Claude program in a fake engine. No real account, program or network is used.
 */
class ClaudeSignInRoutesTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val origin = "http://127.0.0.1:12121"
    private var clock = 1_000L

    private fun serve(switchOn: Boolean = true, check: suspend Scope.() -> Unit) = testApplication {
        val root = directory.newFolder().toPath()
        val binary = root.resolve("claude").also {
            Files.writeString(it, "#!/bin/sh\nexit 0\n")
            Files.setPosixFilePermissions(it, PosixFilePermissions.fromString("rwxr-xr-x"))
        }
        val digest = MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(binary)).joinToString("") { "%02x".format(it) }
        // The stand-in signs a profile in only with one code, and reports the account from its own marker file.
        val launcher: FakeClaude = { command, env, work ->
            val marker = Path.of(env.getValue("CLAUDE_CONFIG_DIR"), "signed-in")
            val out = Files.createTempFile(root, "out", "")
            when {
                "status" in command -> Files.writeString(out, """{"loggedIn":${Files.exists(marker)},"authMethod":"claude.ai","apiProvider":"firstParty"}""")
                "logout" in command -> Files.deleteIfExists(marker)
            }
            if ("login" in command) ProcessBuilder("sh", "-c",
                "echo https://claude.ai/oauth/authorize?state=x; read code; [ \"\$code\" = good-code-123 ] && echo ok > \"$1\"", "fake",
                marker.toString()).directory(work.toFile()).start()
            else ProcessBuilder("sh", "-c", "cat >/dev/null; cat \"$1\"", "fake", out.toString()).directory(work.toFile()).start()
        }
        val engine = ClaudeFakeEngine(root) { launcher }
        val hosting = ClaudeVolumes(ClaudeBinaries(binary, published = mapOf("9.9.9" to digest)), engine.containers(digest))
        IntelligenceFixture(root).use { f ->
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null).also { it.load() }
            val signIns = AiSignIns(listOf(AiSignIns.Entry("claude", ClaudeProvider.DECLARATION.label, "claude.ai",
                ReaderProviders(ClaudeProvider(hosting), Provider.CLAUDE) { clock }, method = "paste_code")))
            if (switchOn) ServerSettings.write(f.store, ServerSettingsChange(claudeReaders = true))
            application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup, aiSignIns = signIns) }
            Scope(client, f).check()
        }
    }

    private inner class Scope(val client: HttpClient, val f: IntelligenceFixture) {
        val seen = StringBuilder()
        val a get() = "$readerCookie=${f.reader}"
        val b get() = "$readerCookie=${f.other}"
        val tv get() = "$displayCookie=${f.tv}"

        suspend fun HttpResponse.kept() = also { seen.append(bodyAsText()).append('\n') }
        suspend fun list(cookie: String) = client.get("/api/v2/me/ai") { header(HttpHeaders.Cookie, cookie) }.kept()
        suspend fun post(path: String, cookie: String, body: String? = null) = client.post("/api/v2/me/ai/claude$path") {
            header(HttpHeaders.Cookie, cookie)
            header(HttpHeaders.Origin, origin)
            header("X-WordPerch-Surface", "phone")
            if (body != null) { contentType(ContentType.Application.Json); setBody(body) }
        }.kept()
        suspend fun delete(path: String, cookie: String) = client.delete("/api/v2/me/ai/claude$path") {
            header(HttpHeaders.Cookie, cookie)
            header(HttpHeaders.Origin, origin)
        }.kept()
        suspend fun json(response: HttpResponse): JsonObject = Json.parseToJsonElement(response.bodyAsText()).jsonObject
        suspend fun state(cookie: String) = json(list(cookie))["connections"]!!.jsonArray.single().jsonObject["state"]!!.jsonPrimitive.content
        suspend fun begin(cookie: String) = json(post("/sign-in", cookie))["flow"]!!.jsonPrimitive.content
        suspend fun signIn(cookie: String) = json(post("/sign-in/${begin(cookie)}", cookie, """{"code":"good-code-123"}"""))
    }

    @Test fun claudeIsOffNoMatterWhatUntilTheOwnerTurnsItOn() = serve(switchOn = false) {
        assertFalse(ServerSettings.claudeReaders(f.store))
        // Off: nothing lists Claude, and every route answers as if it weren't there.
        assertTrue(json(list(a))["connections"]!!.jsonArray.isEmpty())
        assertEquals(HttpStatusCode.NotFound, post("/sign-in", a).status)
        assertEquals(HttpStatusCode.NotFound, post("/handoff", a).status)
        assertEquals(HttpStatusCode.NotFound, delete("", a).status)
        ServerSettings.write(f.store, ServerSettingsChange(claudeReaders = true))
        assertEquals("signed_out", state(a))
        assertEquals("connected", signIn(a)["state"]!!.jsonPrimitive.content)
        // Turning it off again hides the connection without touching it, and turning it back on finds it.
        ServerSettings.write(f.store, ServerSettingsChange(claudeReaders = false))
        assertTrue(json(list(a))["connections"]!!.jsonArray.isEmpty())
        ServerSettings.write(f.store, ServerSettingsChange(claudeReaders = true))
        assertEquals("connected", state(a))
    }

    @Test fun eachReaderSignsInToTheirOwnClaudeAndOnlyTheirs() = serve {
        val offered = json(list(a))["connections"]!!.jsonArray.single().jsonObject
        assertEquals("paste_code", offered["method"]!!.jsonPrimitive.content)
        assertEquals("claude.ai", offered["domain"]!!.jsonPrimitive.content)
        val flow = json(post("/sign-in", a))
        assertTrue(flow["authorizeUrl"]!!.jsonPrimitive.content.startsWith("https://claude.ai/oauth/authorize?"))
        val id = flow["flow"]!!.jsonPrimitive.content
        // Reader B can neither finish nor cancel reader A's sign-in.
        assertFalse(post("/sign-in/$id", b, """{"code":"good-code-123"}""").status.isSuccess())
        assertEquals(HttpStatusCode.NoContent, delete("/sign-in/$id", b).status)
        // A wrong code ends this sign-in at Claude; it can't be tried again.
        assertFalse(post("/sign-in/$id", a, """{"code":"wrong-code-456"}""").status.isSuccess())
        assertFalse(post("/sign-in/$id", a, """{"code":"good-code-123"}""").status.isSuccess())
        assertEquals("signed_out", state(a))
        // The account category is all that comes back: no email, name or token.
        val done = signIn(a)
        assertEquals(setOf("provider", "state"), done.keys)
        assertEquals("connected", done["state"]!!.jsonPrimitive.content)
        // A and B: each sees only their own connection, on every device, the TV included.
        assertEquals("connected", state(a))
        assertEquals("connected", state(tv))
        assertEquals("signed_out", state(b))
        assertEquals("connected", signIn(b)["state"]!!.jsonPrimitive.content)
        // Signing A out leaves B signed in.
        assertEquals("true", json(delete("", a))["removed"]!!.jsonPrimitive.content)
        assertEquals("signed_out", state(a))
        assertEquals("connected", state(b))
        assertFalse("good-code-123" in seen.toString())
    }

    @Test fun theOwnersSessionCantActForAnyReader() = serve {
        signIn(a)
        // The admin cookie alone is no reader: no route takes a target reader, and none answers it.
        val owner = "$cookieName=" + "o".repeat(43)
        assertEquals(HttpStatusCode.Unauthorized, list(owner).status)
        assertEquals(HttpStatusCode.Unauthorized, post("/sign-in", owner).status)
        assertEquals(HttpStatusCode.Unauthorized, delete("", owner).status)
        assertEquals(HttpStatusCode.Unauthorized, post("/handoff", owner).status)
        assertEquals("connected", state(a))
    }

    @Test fun theTvShowsAQrCodeThatOnlyItsReadersPhoneRedeemsOnceAndInTime() = serve {
        assertEquals(HttpStatusCode.Forbidden, post("/sign-in", tv).status)
        assertEquals(HttpStatusCode.Forbidden, delete("", tv).status)
        val shown = json(post("/handoff", tv))["reference"]!!.jsonPrimitive.content
        assertFalse(f.reader in shown)
        // Another reader's phone is refused, and that spends the reference.
        assertFalse(post("/handoff/redeem", b, """{"reference":"$shown"}""").status.isSuccess())
        assertFalse(post("/handoff/redeem", a, """{"reference":"$shown"}""").status.isSuccess())
        // A fresh one starts Claude's own sign-in on the reader's phone, once.
        val fresh = json(post("/handoff", tv))["reference"]!!.jsonPrimitive.content
        val started = json(post("/handoff/redeem", a, """{"reference":"$fresh"}"""))
        assertEquals("claude.ai", started["domain"]!!.jsonPrimitive.content)
        assertFalse(post("/handoff/redeem", a, """{"reference":"$fresh"}""").status.isSuccess())
        val flow = started["flow"]!!.jsonPrimitive.content
        assertEquals("connected", json(post("/sign-in/$flow", a, """{"code":"good-code-123"}"""))["state"]!!.jsonPrimitive.content)
        // The TV notices the connection.
        assertEquals("connected", state(tv))
        // An expired reference is refused.
        val late = json(post("/handoff", tv))["reference"]!!.jsonPrimitive.content
        clock += ReaderProviders.HANDOFF_SECONDS
        assertFalse(post("/handoff/redeem", a, """{"reference":"$late"}""").status.isSuccess())
    }
}
