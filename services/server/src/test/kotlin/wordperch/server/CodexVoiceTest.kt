package wordperch.server

import io.ktor.client.plugins.websocket.DefaultClientWebSocketSession
import io.ktor.client.plugins.websocket.WebSockets
import io.ktor.client.plugins.websocket.webSocket
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import io.ktor.websocket.CloseReason
import io.ktor.websocket.Frame
import io.ktor.websocket.readText
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.ActionCapability
import wordperch.plugin.api.ProviderDeclaration
import wordperch.plugin.api.TaskCapability
import wordperch.server.admin.ServerSettings
import wordperch.server.admin.ServerSettingsChange
import wordperch.server.http.readerCookie
import wordperch.server.library.LibrarySetup
import wordperch.server.providers.AccountRoutes
import wordperch.server.providers.CodexProvider
import wordperch.server.providers.CodexVoice
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot
import wordperch.study.providers.SignInSurface
import kotlin.test.*

/**
 * The operator's ChatGPT voice through Codex (#170), end to end over the server's own HTTP and WebSocket with a
 * stand-in App Server and engine: the owner's two switches, the passage taken from the server's copy, speech only in a
 * listening window, answers as words and audio, and a receipt with only its start and end. Nothing reaches OpenAI.
 */
class CodexVoiceTest {
    @get:Rule val directory = TemporaryFolder()
    private val origin = "https://books.test"
    /** Where the test engine serves the app, for the apps' own client. */
    private val app = "http://localhost"

    private class Bench(val f: IntelligenceFixture, declaration: ProviderDeclaration = CodexProvider.VOICE_DECLARATION) : AutoCloseable {
        val codex = CodexStandIn()
        val vault = CredentialVault(f.store, { f.library.vaultKey })
        val provider = CodexProvider({ codex.containers }, vault)
        val route = AccountRoutes.codex(provider) { ServerSettings.codexOperator(f.store) }
        val voice = CodexVoice(provider, { ServerSettings.codexVoice(f.store) }, { ServerSettings.codexOperator(f.store) }, declaration)

        init { f.library.accounts = AccountRoutes(listOf(route), voice = voice) }

        fun switches(plan: Boolean?, voice: Boolean?, from: String? = "one") =
            ServerSettings.write(f.store, ServerSettingsChange(codexOperator = plan, codexVoice = voice), from)

        suspend fun signIn(reader: String) {
            val pending = route.connections.begin(reader, SignInSurface.PHONE)
            var state = "waiting"
            withTimeout(15_000) { while (state == "waiting") { delay(100); state = route.connections.progress(reader, pending.id) } }
            assertEquals("connected", state)
        }

        override fun close() = codex.close()
    }

    private fun scenario(declaration: ProviderDeclaration = CodexProvider.VOICE_DECLARATION,
                         off: Set<wordperch.server.frontdoor.KotlinRunner> = emptySet(),
                         test: suspend ApplicationTestBuilder.(Bench) -> Unit) = testApplication {
        // A folder of its own, so one test can run several scenarios.
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root.resolve("fixture")).use { f ->
            Bench(f, declaration).use { bench ->
                // The server's own library over the fixture's store and key, as a running server would load it.
                val setup = LibrarySetup(f.store, root.resolve("fixture/fixture.tink"), root.resolve("assets"), true, false, 30, null)
                setup.accounts = AccountRoutes(listOf(bench.route), voice = bench.voice)
                setup.load()
                application { wordperch(f.store, WebConfig(setOf(origin, app), "/app", root), setup, codexVoice = bench.voice, off = off) }
                try { withTimeout(60_000) { test(bench) } } finally { setup.active?.close() }
            }
        }
    }

    private suspend fun ApplicationTestBuilder.availability(token: String): JsonObject =
        Json.parseToJsonElement(client.get("/app/api/v2/me/voice") { header(HttpHeaders.Cookie, "$readerCookie=$token") }.bodyAsText()).jsonObject

    private suspend fun ApplicationTestBuilder.talk(token: String, from: String? = origin, session: suspend DefaultClientWebSocketSession.() -> Unit) =
        createClient { install(WebSockets) }.webSocket("/app/api/v2/me/voice/live", request = {
            header(HttpHeaders.Cookie, "$readerCookie=$token")
            from?.let { header(HttpHeaders.Origin, it) }
        }) { session() }

    private suspend fun DefaultClientWebSocketSession.json(): JsonObject {
        while (true) {
            val frame = withTimeout(10_000) { incoming.receive() }
            if (frame is Frame.Text) return Json.parseToJsonElement(frame.readText()).jsonObject
        }
    }

    private suspend fun DefaultClientWebSocketSession.say(text: String) = send(Frame.Text(text))
    private fun JsonObject.text(name: String) = this[name]!!.jsonPrimitive.content
    private val open = """{"type":"open","bookId":"book","href":"a.xhtml","offset":0,"replies":"spoken"}"""

    /**
     * A voice whose declaration names an unknown action, an action this route doesn't offer, a text conversation or a
     * live Explain stays unavailable (#202): with both switches on and the operator signed in, Talk is refused before
     * App Server starts.
     */
    @Test fun aVoiceWithUnknownOrConflictingCapabilitiesStaysUnavailable() {
        val voice = CodexProvider.VOICE_DECLARATION
        val conversation = voice.tasks.single()
        for (wrong in listOf(
            voice.copy(actions = listOf(ActionCapability("summon", TaskCapability.CONVERSATION))),
            voice.copy(actions = listOf(ActionCapability(ActionCapability.BOOKMARK, TaskCapability.CONVERSATION))),
            voice.copy(tasks = listOf(TaskCapability(TaskCapability.CONVERSATION))),
            voice.copy(tasks = listOf(conversation.copy(task = "explain"))),
            voice.copy(tasks = listOf(conversation, TaskCapability("explain"))),
        )) scenario(wrong) { bench ->
            val f = bench.f
            assertFalse(bench.voice.declared)
            assertTrue(bench.switches(plan = true, voice = true))
            bench.signIn("one")
            assertEquals("codex_voice_unavailable", availability(f.reader).text("code"))
            talk(f.reader) {
                val denied = json()
                assertEquals("denied", denied.text("type"))
                assertEquals("codex_voice_unavailable", denied.text("code"))
            }
            assertEquals(0, bench.codex.voices.size, "App Server never started")
        }
    }

    /**
     * Once the front door runs Intelligence (`intelligence-runs`, #268), Talk never starts here: a session that still
     * reaches this process (an API key, a lent book the front door relays) is denied `codex_voice_unavailable` before
     * its passage is read, with no receipt, no task and no App Server.
     */
    @Test fun withIntelligenceRunsOffNoVoiceSessionStartsHere() =
        scenario(off = setOf(wordperch.server.frontdoor.KotlinRunner.INTELLIGENCE_RUNS)) { bench ->
            val f = bench.f
            assertTrue(bench.switches(plan = true, voice = true))
            bench.signIn("one")
            talk(f.reader) {
                val denied = json()
                assertEquals("denied", denied.text("type"))
                assertEquals("codex_voice_unavailable", denied.text("code"))
                assertEquals(CodexVoice.NOT_HERE, denied.text("reason"))
                assertEquals(CloseReason.Codes.VIOLATED_POLICY.code, closeReason.await()?.code)
            }
            assertEquals(0, bench.codex.voices.size, "App Server never started")
            f.store.dataSource.connection.use { db ->
                for (table in listOf("ai_task", "ai_operation")) db.createStatement().use { st ->
                    st.executeQuery("SELECT count(*) FROM $table").use { r -> r.next(); assertEquals(0, r.getInt(1), table) }
                }
            }
        }

    @Test fun theOperatorTalksAboutThePassageOnScreenAndOnlyItsStartAndEndAreKept() = scenario { bench ->
        val f = bench.f
        assertTrue(bench.voice.declared, "the voice's own declaration is a live conversation core can offer")
        assertTrue(bench.switches(plan = true, voice = true))
        assertEquals("signed_out", availability(f.reader).text("code"))
        bench.signIn("one")
        assertEquals("true", availability(f.reader).text("available"))
        bench.codex.refreshNext = true

        talk(f.reader) {
            say(open)
            assertEquals("connected", json().text("type"))
            val appServer = bench.codex.voices.single()
            // The passage comes from the server's copy of the book, within what the reader has read.
            val context = appServer.method("thread/realtime/start").single()["params"]!!.jsonObject["initialItems"]!!.jsonArray.single().jsonObject
            assertTrue(f.text in context.text("text"))
            assertTrue("The key" in context.text("text"))
            // Speech before Talk's listening window opens is never passed on.
            send(Frame.Binary(true, ByteArray(960)))
            delay(200)
            assertEquals(0, appServer.heard.get())

            say("""{"type":"listen"}""")
            repeat(2) { send(Frame.Binary(true, ByteArray(960) { 1 })) }
            assertEquals("Who keeps the key?", json().also { assertEquals("heard", it.text("type")); assertEquals("true", it.text("final")) }.text("text"))
            assertEquals("Jory keeps the key.", json().text("text"))
            val audio = withTimeout(10_000) { incoming.receive() }
            assertTrue(audio is Frame.Binary && audio.data.size == 960)
            // The window closed with the sentence: more speech waits for the next Talk press.
            send(Frame.Binary(true, ByteArray(960)))
            delay(200)
            assertEquals(1920, appServer.heard.get())

            // Text only: the words still come, the audio never leaves the server.
            say("""{"type":"replies","mode":"text"}""")
            say("""{"type":"text","text":"Where is the river?"}""")
            assertEquals("answer", json().text("type"))
            say("""{"type":"end"}""")
            val ended = json()
            assertEquals("ended", ended.text("type"))
            assertEquals("Where is the river?", appServer.method("thread/realtime/appendText").single()["params"]!!.jsonObject.text("text"))
            assertEquals(1, appServer.method("thread/realtime/stop").size)
        }

        f.store.dataSource.connection.use { db ->
            db.prepareStatement("SELECT task,model,charge,state,input_units,output_units,reference,finished_at>=started_at FROM ai_operation WHERE principal_id='one' AND task='voice'").use { q ->
                q.executeQuery().use { r ->
                    assertTrue(r.next())
                    assertEquals(listOf("voice", "ChatGPT voice", "allowance", "completed"), (1..4).map { r.getString(it) })
                    assertEquals(listOf(null, null, null), (5..7).map { r.getObject(it) })
                    assertTrue(r.getBoolean(8))
                    assertFalse(r.next())
                }
            }
        }
        // The session's volume is gone, and the sign-in App Server refreshed is the one kept.
        assertTrue(bench.codex.engine.volumes.isEmpty())
        assertTrue(bench.vault.use("one", VaultSlot.CODEX) { it.reveal() }.contains("-refreshed"))
    }

    @Test fun theAppsOwnClientTalksThroughTheSameSession() = scenario { bench ->
        val f = bench.f
        assertTrue(bench.switches(plan = true, voice = true))
        bench.signIn("one")
        // The apps' client, as an iPhone or Android uses it: its cookie, its own origin, its own frames.
        val jar = io.ktor.client.plugins.cookies.AcceptAllCookiesStorage()
        jar.addCookie(io.ktor.http.Url("$app/"), io.ktor.http.Cookie(readerCookie, f.reader, path = "/"))
        val phone = wordperch.client.WordPerchClient("$app/app", jar, createClient { })
        assertTrue(phone.voiceAvailability().available)
        val frames = mutableListOf<String>()
        phone.talk("book", "a.xhtml", 0, spoken = true) {
            assertEquals(wordperch.client.VoiceFrame.Connected, next())
            listen()
            repeat(2) { audio(ByteArray(960) { 1 }) }
            while (true) {
                when (val frame = next()) {
                    is wordperch.client.VoiceFrame.Heard -> frames += "heard ${frame.text} ${frame.final}"
                    is wordperch.client.VoiceFrame.Answer -> frames += "answer ${frame.text} ${frame.final}"
                    is wordperch.client.VoiceFrame.Audio -> { frames += "audio ${frame.pcm.size}"; break }
                    else -> fail("unexpected $frame")
                }
            }
            end()
            val ended = next()
            assertTrue(ended is wordperch.client.VoiceFrame.Ended && ended.reason == "ended")
            assertNull(next())
        }
        assertEquals(listOf("heard Who keeps the key? true", "answer Jory keeps the key. true", "audio 960"), frames)

        // Another reader's client is refused before anything starts.
        val theirs = io.ktor.client.plugins.cookies.AcceptAllCookiesStorage()
        theirs.addCookie(io.ktor.http.Url("$app/"), io.ktor.http.Cookie(readerCookie, f.other, path = "/"))
        val other = wordperch.client.WordPerchClient("$app/app", theirs, createClient { })
        assertEquals("codex_operator_only", other.voiceAvailability().code)
        other.talk("book", "a.xhtml", 0, spoken = true) {
            assertEquals(wordperch.client.VoiceFrame.Denied("codex_operator_only", AccountRoutes.CODEX_NOT_FOR_YOU), next())
        }
        assertEquals(1, bench.codex.voices.size)
    }

    @Test fun onlyTheOperatorMayTalkAndOnlyFromThisServersOwnPages() = scenario { bench ->
        val f = bench.f
        // The voice is only ever the operator's: it needs the plan's switch, and turning that off turns it off too.
        assertFalse(bench.switches(plan = null, voice = true))
        assertTrue(bench.switches(plan = true, voice = null))
        assertEquals("codex_voice_off", availability(f.reader).text("code"))
        assertTrue(bench.switches(plan = null, voice = true))
        bench.signIn("one")
        assertEquals("codex_operator_only", availability(f.other).text("code"))

        talk(f.other) {
            val denied = json()
            assertEquals("denied", denied.text("type"))
            assertEquals("codex_operator_only", denied.text("code"))
        }
        talk(f.reader, from = "https://elsewhere.test") {
            assertNull(incoming.receiveCatching().getOrNull())
            assertEquals(CloseReason.Codes.VIOLATED_POLICY.code, closeReason.await()?.code)
        }
        assertTrue(bench.switches(plan = false, voice = null))
        assertFalse(ServerSettings.read(f.store).codexVoice)
        talk(f.reader) { assertEquals("codex_operator_only", json().text("code")) }
        assertTrue(bench.codex.voices.isEmpty())
    }

    @Test fun aRefusedSignInAPrivateBookOrAnUnreadPlaceStartNothing() = scenario { bench ->
        val f = bench.f
        assertTrue(bench.switches(plan = true, voice = true))
        bench.signIn("one")

        talk(f.reader) {
            say("""{"type":"open","bookId":"book","href":"a.xhtml","offset":100000}""")
            assertEquals("passage_out_of_reach", json().text("code"))
        }
        f.store.transaction { it.createStatement().execute("INSERT INTO ai_book_policy VALUES('one','book',1,1)") }
        talk(f.reader) {
            say(open)
            assertEquals("book_private", json().text("code"))
        }
        assertTrue(bench.codex.voices.isEmpty())
        f.store.transaction { it.createStatement().execute("DELETE FROM ai_book_policy") }

        bench.codex.revokeAll()
        talk(f.reader) {
            say(open)
            val denied = json()
            assertEquals("signed_out", denied.text("code"))
            assertEquals(CodexVoice.SIGNED_OUT, denied.text("reason"))
        }
        assertEquals("needs_relink", bench.vault.state("one", VaultSlot.CODEX))
        assertEquals("signed_out", availability(f.reader).text("code"))
        assertTrue(bench.codex.engine.volumes.isEmpty())
    }
}
