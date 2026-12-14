package wordperch.server

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.AccountStatus
import wordperch.server.assistant.AskRequest
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.AccountRoute
import wordperch.server.providers.AccountRoutes
import wordperch.server.providers.OpenRouterProvider
import wordperch.server.providers.Reconciliation
import wordperch.server.providers.VaultKeys
import wordperch.server.vault.CredentialVault
import wordperch.study.BookPrivacy
import wordperch.study.IntelligenceChange
import wordperch.study.IntelligencePreferences
import wordperch.study.StudyRequest
import java.time.Duration
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.*

/**
 * A reader's own account on the server's study routes (#191): a stand-in OpenRouter reader gets an Explain through
 * the same route as this server's models, with its receipt; nothing unqualified, unchosen or private is sent.
 */
class AccountRoutingTest {
    @get:Rule val directory = TemporaryFolder()

    private class Bench(val fixture: IntelligenceFixture) : AutoCloseable {
        val router = StandInRouter()
        val vault = CredentialVault(fixture.store, { fixture.library.vaultKey })
        val provider = OpenRouterProvider(VaultKeys(vault), StandInRouter.ROUTE, router.base, Reconciliation(4, Duration.ofMillis(20)))
        val route = AccountRoutes.openRouter(provider, StandInRouter.MODEL)

        init { fixture.library.accounts = AccountRoutes(listOf(route)) }

        suspend fun connect(reader: String = "one") {
            val signIn = provider.beginSignIn(reader)
            assertEquals(AccountStatus.CONNECTED, signIn.submit(signIn.prepare(router.good)))
        }

        override fun close() = router.close()
    }

    private fun scenario(test: suspend Bench.(IntelligenceFixture) -> Unit) = runBlocking {
        IntelligenceFixture(directory.root.toPath()).use { fixture ->
            Bench(fixture).use { withTimeout(20_000) { it.test(fixture) } }
        }
    }

    private suspend fun IntelligenceFixture.choose(task: String, id: String) {
        val state = library.intelligence(reader, false, models)
        library.intelligence(reader, false, models,
            change = IntelligenceChange(state.revision, state.settings.copy(tasks = state.settings.tasks + (task to id))))
    }

    /** The reader's one-time consent to their own OpenRouter key, with the default spend bounds (#17). */
    private fun IntelligenceFixture.allow() = store.transaction { db ->
        wordperch.server.providers.SpendConsents.accept(db, "one", "openrouter", wordperch.study.ConsentChange(20_000, 200_000), 1_700_000_000)
    }

    private suspend fun IntelligenceFixture.explain() =
        library.study(reader, false, "book", StudyRequest("explain", noteId = "none"), models).complete()

    @Test fun aConnectedOpenRouterReaderGetsAnExplainThroughTheRoute() = scenario { f ->
        // Not connected: the option is listed for Connect, but can't be chosen yet.
        val before = f.library.intelligence(f.reader, false, f.models).models.single { it.id == "account:openrouter" }
        assertEquals("needs_sign_in", before.status)
        assertEquals("invalid_preferences", assertFailsWith<ReaderFailure> { f.choose("explain", "account:openrouter") }.reason)
        connect()
        val option = f.library.intelligence(f.reader, false, f.models).models.single { it.id == "account:openrouter" }
        assertEquals("ready", option.status)
        assertEquals(StandInRouter.MODEL, option.label)
        f.choose("explain", "account:openrouter")

        // Nothing leaves the server until the reader allows their key, once (#17).
        assertEquals("remote_provider_consent_required", assertFailsWith<ReaderFailure> { f.explain() }.reason)
        assertTrue(router.sent.isEmpty())
        assertTrue(f.calls.isEmpty(), "no fallback to this server's model")
        f.allow()

        router.meaning = "Mara left the iron key with Jory."
        val page = f.explain()
        val meaning = page.blocks.single { it.ai && it.kind == "Meaning" }
        assertEquals("Mara left the iron key with Jory.", meaning.text)
        assertEquals(1, router.sent.size, "one request to the reader's own route")
        assertTrue(f.calls.isEmpty(), "this server's model wasn't asked")

        // The receipt is the reader's: OpenRouter, the cost it reported and its generation, settled as completed.
        val receipt = f.library.modelUsage(f.reader).first()
        assertEquals("openrouter" to "completed", receipt.provider to receipt.state)
        assertEquals("explain" to StandInRouter.MODEL, receipt.task to receipt.model)
        assertEquals("confirmed", receipt.charge)
        assertEquals(24L to "USD", receipt.cost to receipt.currency)
        assertEquals(StandInRouter.INPUT to StandInRouter.OUTPUT, receipt.inputTokens to receipt.outputTokens)
        assertTrue(f.library.modelUsage(f.other).isEmpty())

        // Other tasks stay where they were: "auto" never reaches an account.
        f.library.askForReader(f.reader, "book", AskRequest("Where did Mara leave the key?"), f.models)
        assertEquals(1, router.sent.size)
        assertEquals(1, f.calls.size)
    }

    /** #172: a reader who points every feature at their OpenRouter key gets each one from it, never from this server. */
    @Test fun everyFeatureCanRunOnTheReadersOpenRouterKey() = scenario { f ->
        connect()
        f.allow()
        for (task in wordperch.study.readingTasks) f.choose(task, "account:openrouter")
        router.meaning = "Mara left the iron key with Jory."
        assertTrue(f.explain().blocks.any { it.ai })
        f.library.askForReader(f.reader, "book", AskRequest("Where did Mara leave the key?"), f.models)
        f.library.wordForReader(f.reader, "book", wordperch.reader.WordRequest("river"), f.models, null)
        val entry = f.library.xrayPerson(f.reader, false, "book", "Jory", f.models)
        f.library.xrayPerson(f.reader, false, "book", entry.name, f.models,
            wordperch.study.XrayDescription(entry.name, assertNotNull(entry.offer), java.util.UUID.randomUUID().toString()))
        f.library.study(f.reader, false, "book", StudyRequest("quiz", operationId = java.util.UUID.randomUUID().toString()), f.models).complete()
        f.library.study(f.reader, false, "book", StudyRequest("recap", operationId = java.util.UUID.randomUUID().toString()), f.models).complete()

        val formats = router.sent.map { it["response_format"]!!.jsonObject["json_schema"]!!.jsonObject["name"]!!.jsonPrimitive.content }
        assertEquals(listOf("study_set", "answer", "definition", "entity", "study_set", "study_set"), formats)
        assertTrue(f.calls.isEmpty(), "this server's model wasn't asked")
        val receipts = f.library.modelUsage(f.reader)
        assertEquals(setOf("explain", "ask", "word", "xray", "quiz", "recap"), receipts.map { it.task }.toSet())
        assertTrue(receipts.all { it.provider == "openrouter" && it.charge == "confirmed" && it.cost == 24L }, "$receipts")
    }

    @Test fun aSignedOutAccountSaysSoAndNeverFallsBack() = scenario { f ->
        connect()
        f.choose("explain", "account:openrouter")
        f.allow()
        provider.disconnect("one")
        val failure = assertFailsWith<ReaderFailure> { f.explain() }
        assertEquals("openrouter_signed_out", failure.reason)
        assertTrue(router.sent.isEmpty())
        assertTrue(f.calls.isEmpty(), "no fallback to this server's model")
        // Refused before sending: nothing charged.
        val receipt = f.library.modelUsage(f.reader).firstOrNull()
        assertTrue(receipt == null || receipt.state == "refused" && receipt.charge == "none")
    }

    @Test fun aPrivateBookNeverReachesAnAccount() = scenario { f ->
        connect()
        f.choose("explain", "account:openrouter")
        f.library.bookPrivacy(f.reader, "book", BookPrivacy(0, true))
        assertEquals("intelligence_book_private", assertFailsWith<ReaderFailure> { f.explain() }.reason)
        assertTrue(router.sent.isEmpty())
        assertTrue(f.calls.isEmpty())
    }

    @Test fun anUnqualifiedProviderIsRefused() = scenario { f ->
        // The operator can't turn on a provider that hasn't qualified.
        for (id in listOf("codex", "openai", "claude", "chatgpt"))
            assertFailsWith<IllegalArgumentException> { AccountRoutes.fromEnvironment(mapOf("WORDPERCH_AI_PROVIDERS" to id), vault) }
        assertTrue(AccountRoutes.fromEnvironment(emptyMap(), vault).routes.isEmpty(), "none are on by default")

        // A reader can't choose one, and a choice saved before it was turned off runs nothing.
        assertEquals("invalid_preferences", assertFailsWith<ReaderFailure> { f.choose("explain", "account:codex") }.reason)
        f.store.transaction { db ->
            db.prepareStatement("INSERT INTO ai_preference VALUES('one',1,?) ON CONFLICT(principal_id) DO UPDATE SET settings=excluded.settings").use {
                it.setString(1, kotlinx.serialization.json.Json.encodeToString(
                    IntelligencePreferences(tasks = mapOf("explain" to AccountRoute.PREFIX + "codex"))))
                it.executeUpdate()
            }
        }
        assertEquals("intelligence_account_required", assertFailsWith<ReaderFailure> { f.explain() }.reason)
        assertTrue(router.sent.isEmpty())
        assertTrue(f.calls.isEmpty())
        assertTrue(f.library.modelUsage(f.reader).isEmpty())
    }
}
