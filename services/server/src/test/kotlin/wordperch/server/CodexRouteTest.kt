package wordperch.server

import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.admin.ServerSettings
import wordperch.server.admin.ServerSettingsChange
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.AccountRoutes
import wordperch.server.providers.CodexProvider
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot
import wordperch.study.IntelligenceChange
import wordperch.study.StudyRequest
import wordperch.study.providers.SignInSurface
import kotlin.test.*

/**
 * The operator's own ChatGPT plan through Codex on a fresh server (#170), end to end with a stand-in Codex program and
 * engine: the owner's switch, the device sign-in, a grounded Explain and its receipt. Nothing reaches OpenAI.
 */
class CodexRouteTest {
    @get:Rule val directory = TemporaryFolder()

    private class Bench(val f: IntelligenceFixture) : AutoCloseable {
        val codex = CodexStandIn()
        val vault = CredentialVault(f.store, { f.library.vaultKey })
        val route = AccountRoutes.codex(CodexProvider({ codex.containers }, vault)) { ServerSettings.codexOperator(f.store) }

        init { f.library.accounts = AccountRoutes(listOf(route)) }

        fun switch(on: Boolean, from: String? = "one") = ServerSettings.write(f.store, ServerSettingsChange(codexOperator = on), from)

        /** The phone's sign-in: OpenAI's page and code, then polling until Codex reports it finished. */
        suspend fun signIn(reader: String): String {
            val pending = route.connections.begin(reader, SignInSurface.PHONE)
            assertEquals("https://auth.openai.com/codex/device", pending.authorizeUrl)
            assertEquals("ABCD-12345", pending.userCode)
            var state = "waiting"
            withTimeout(15_000) { while (state == "waiting") { delay(100); state = route.connections.progress(reader, pending.id) } }
            return state
        }

        override fun close() = codex.close()
    }

    private fun scenario(test: suspend Bench.(IntelligenceFixture) -> Unit) = runBlocking {
        IntelligenceFixture(directory.root.toPath()).use { fixture ->
            Bench(fixture).use { withTimeout(60_000) { it.test(fixture) } }
        }
    }

    private suspend fun IntelligenceFixture.choose(task: String, id: String, token: String = reader) {
        val state = library.intelligence(token, false, models)
        library.intelligence(token, false, models,
            change = IntelligenceChange(state.revision, state.settings.copy(tasks = state.settings.tasks + (task to id))))
    }

    private suspend fun IntelligenceFixture.explain(token: String = reader) =
        library.study(token, false, "book", StudyRequest("explain", noteId = "none"), models).complete()

    private fun IntelligenceFixture.options(token: String = reader) =
        runBlocking { library.intelligence(token, false, models).models.map { it.id } }

    @Test fun theOperatorSignsInOnTheirPhoneAndGetsAGroundedExplainWithAReceipt() = scenario { f ->
        // Off by default: nobody is offered ChatGPT, and nobody can start its sign-in.
        assertFalse(ServerSettings.read(f.store).codexOperator)
        assertFalse("account:codex" in f.options())
        assertEquals("codex_operator_only", assertFailsWith<ReaderFailure> { route.connections.begin("one", SignInSurface.PHONE) }.reason)
        assertTrue(codex.agents.isEmpty(), "no Codex container started")

        // The owner turns it on from their own reader session: that reader is the operator.
        assertFalse(switch(true, from = null), "turning it on needs the reader it is for")
        assertTrue(switch(true))
        assertEquals("Reader", ServerSettings.read(f.store).codexOperatorName)
        assertNull(route.entry.notFor("one"))
        assertEquals("needs_sign_in", f.library.intelligence(f.reader, false, f.models).models.single { it.id == "account:codex" }.status)

        // The phone shows OpenAI's page and the code; the sign-in finishes when Codex does, and only the vault keeps it.
        assertEquals("connected", signIn("one"))
        assertEquals("linked", vault.state("one", VaultSlot.CODEX))
        assertTrue(codex.engine.volumes.isEmpty())

        val option = f.library.intelligence(f.reader, false, f.models).models.single { it.id == "account:codex" }
        assertEquals("ready", option.status)
        assertEquals("ChatGPT plan with Codex", option.service)
        assertEquals("chatgpt-plan", option.billing)
        f.choose("explain", "account:codex")

        // An answer the study page's own quality check accepts: it restates the passage in its words.
        codex.meaning = "Mara left the iron key with Jory."
        val page = f.explain()
        val meaning = page.blocks.single { it.ai && it.kind == "Meaning" }
        assertEquals("Mara left the iron key with Jory.", meaning.text)
        // Cited: the evidence Codex gave is the passage's own words.
        assertEquals(listOf(0), meaning.sources)
        assertTrue("left the old iron key with Jory" in page.sources.single().quote)
        assertEquals(1, codex.runs.size, "one Codex run")
        assertTrue(f.text in java.nio.file.Files.readString(codex.runs.single().third), "the passage went on standard input")
        assertTrue(f.calls.isEmpty(), "this server's model wasn't asked")

        // The receipt is the operator's: Codex, its plan's allowance, the tokens and thread it reported.
        val receipt = f.library.modelUsage(f.reader).first()
        assertEquals("codex" to "completed", receipt.provider to receipt.state)
        assertEquals("explain", receipt.task)
        assertEquals("allowance", receipt.charge)
        assertEquals(2476L to 42L, receipt.inputTokens to receipt.outputTokens)
        assertTrue(f.library.modelUsage(f.other).isEmpty())
    }

    @Test fun anyOtherReaderSeesItIsNotForThemAndCanDoNothingWithIt() = scenario { f ->
        assertTrue(switch(true))
        // Listed for the other reader with its reason, never offered as a choice, and every step refuses them.
        assertEquals(AccountRoutes.CODEX_NOT_FOR_YOU, route.entry.notFor("two"))
        assertFalse("account:codex" in f.options(f.other))
        assertEquals("invalid_preferences", assertFailsWith<ReaderFailure> { f.choose("explain", "account:codex", f.other) }.reason)
        assertEquals("codex_operator_only", assertFailsWith<ReaderFailure> { route.connections.begin("two", SignInSurface.PHONE) }.reason)
        assertFailsWith<ReaderFailure> { route.connections.handoff("two", SignInSurface.TV) }
        // Even a sign-in the vault somehow held runs nothing for them.
        vault.link("two", VaultSlot.CODEX, codex.auth("rt-other").let { kotlinx.serialization.json.Json.parseToJsonElement(it).toString() })
        val request = wordperch.plugin.api.TaskRequest("two", "explain", listOf(f.text))
        assertEquals("intelligence_conflict", assertFailsWith<ReaderFailure> { route.connections.run("two", request) }.reason)
        assertTrue(codex.runs.isEmpty())
    }

    @Test fun turningTheSwitchOffStopsTheRouteAtOnce() = scenario { f ->
        assertTrue(switch(true))
        assertEquals("connected", signIn("one"))
        f.choose("explain", "account:codex")
        f.explain()
        assertTrue(switch(false))
        assertFalse(ServerSettings.read(f.store).codexOperator)
        assertNull(ServerSettings.read(f.store).codexOperatorName)
        assertFalse("account:codex" in f.options())
        // The page already made stays the reader's own; nothing new runs, and every new request is refused.
        assertTrue(f.explain().cached)
        assertEquals("codex_operator_only", assertFailsWith<ReaderFailure> { route.connections.begin("one", SignInSurface.PHONE) }.reason)
        val request = wordperch.plugin.api.TaskRequest("one", "explain", listOf(f.text))
        assertEquals("intelligence_conflict", assertFailsWith<ReaderFailure> { route.connections.run("one", request) }.reason)
        assertEquals(1, codex.runs.size)
        assertTrue(f.calls.isEmpty(), "no fallback to this server's model")
    }
}
