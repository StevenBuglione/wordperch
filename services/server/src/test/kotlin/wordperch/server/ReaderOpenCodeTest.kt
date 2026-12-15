package wordperch.server

import io.ktor.client.HttpClient
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.patch
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.http.isSuccess
import io.ktor.server.testing.testApplication
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.http.cookieName
import wordperch.server.http.readerCookie
import wordperch.server.install.Claim
import wordperch.server.library.LibrarySetup
import wordperch.server.providers.AccountRoutes
import wordperch.server.vault.CredentialVault
import wordperch.server.admin.DEFAULT_FREE_MODEL
import wordperch.server.admin.ReaderOpenCode
import wordperch.server.admin.ServerSettings
import wordperch.study.IntelligenceChange
import wordperch.study.IntelligencePreferences
import wordperch.study.IntelligenceState
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * A household from install to a reader's OpenRouter key through OpenCode (#207), over HTTP against a stand-in
 * OpenRouter. The owner allows OpenCode in Admin, with no file to edit and no restart. The reader finds OpenRouter
 * under OpenCode and adds a key, which OpenRouter checks; they allow it, and their key starts on Free models only.
 * Nothing answers a task in-process: OpenCode in the agent runtime does (#157), so no `account:` choice is offered and
 * the stand-in is never sent a completion. No real provider is reached.
 */
class ReaderOpenCodeTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "http://127.0.0.1:12121"
    private val json = Json { ignoreUnknownKeys = true }

    private inner class Household(val client: HttpClient, val f: IntelligenceFixture, val router: StandInRouter, val setup: LibrarySetup) {
        val owner = "$cookieName=" + (f.store.claim(f.store.issue(recovery = false), "Owner") as Claim.Success).session
        val reader = "$readerCookie=${f.reader}"

        suspend fun send(method: String, path: String, cookie: String, body: String? = null): HttpResponse {
            val build: io.ktor.client.request.HttpRequestBuilder.() -> Unit = {
                header(HttpHeaders.Cookie, cookie)
                header(HttpHeaders.Origin, origin)
                if (body != null) { contentType(ContentType.Application.Json); setBody(body) }
            }
            return when (method) {
                "GET" -> client.get(path, build)
                "POST" -> client.post(path, build)
                "PUT" -> client.put(path, build)
                "PATCH" -> client.patch(path, build)
                else -> error(method)
            }
        }

        suspend fun obj(response: HttpResponse): JsonObject {
            val text = response.bodyAsText()
            assertTrue(response.status.isSuccess(), "${response.status}: $text")
            return Json.parseToJsonElement(text).jsonObject
        }

        suspend fun turnOn(body: String = """{"readerOpenCode":{"on":true}}""") =
            send("PUT", "/api/v2/admin/settings", owner, body)

        /** The reader adds [key], which OpenRouter checks, and allows it with the default spend limits. */
        suspend fun addKey(key: String = router.good, allow: Boolean = true) {
            val flow = obj(send("POST", "/api/v2/me/ai/openrouter/sign-in", reader))["flow"]!!.jsonPrimitive.content
            val added = obj(send("POST", "/api/v2/me/ai/openrouter/sign-in/$flow", reader, """{"code":"$key"}"""))
            assertEquals("connected", added["state"]!!.jsonPrimitive.content)
            if (allow) allowKey()
        }

        /** The reader's one-time approval of their key, with spend limits (#17). */
        suspend fun allowKey() = obj(send("PUT", "/api/v2/me/ai/openrouter/consent", reader, """{"perTask":20000,"daily":200000}"""))

        suspend fun intelligence() = json.decodeFromString<IntelligenceState>(send("GET", "/api/v2/me/intelligence", reader).bodyAsText())

        suspend fun choose(change: (IntelligencePreferences) -> IntelligencePreferences): IntelligenceState {
            val state = json.decodeFromString<IntelligenceState>(send("GET", "/api/v2/me/intelligence", reader).bodyAsText())
            obj(send("PATCH", "/api/v2/me/intelligence", reader, Json.encodeToString(IntelligenceChange(state.revision, change(state.settings)))))
            return state
        }

        suspend fun rows() = obj(send("GET", "/api/v2/me/ai", reader))["connections"]!!.jsonArray.map { it.jsonObject }
        suspend fun offered(): List<String> = rows().map { it["provider"]!!.jsonPrimitive.content }
    }

    private fun household(openCode: Boolean = false, listed: Map<String, String>? = null, logins: Boolean = false,
                          check: suspend Household.() -> Unit) = testApplication {
        val root = directory.newFolder().toPath()
        IntelligenceFixture(root).use { f ->
            StandInRouter().use { router -> OpenCodeStandIn(router).use { standIn ->
                val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null).also { it.load() }
                // As Main does when the environment lists no providers: the owner's choice in Admin decides.
                val vault = CredentialVault(f.store, { setup.active?.vaultKey })
                // With [openCode], as Main registers it (#157): the stand-in OpenCode runs each reader's key.
                val harness = if (!openCode) null else { keys: wordperch.server.providers.OpenRouterProvider,
                                                          forReader: wordperch.server.providers.ReaderRoute ->
                    wordperch.server.providers.OpenCodeProvider(keys, { standIn.containers }, seconds = 20, forReader = forReader) }
                if (listed != null) {
                    // As Main does when the environment lists OpenRouter: that route decides, Admin only shows it.
                    // With [logins], as Main builds the dedicated harnesses: Claude Code and Codex, each behind its Admin switch.
                    val claude = if (!logins) null else wordperch.server.providers.AgentClaude.unavailable(
                        wordperch.server.providers.AgentClaude.NO_ENGINE, wordperch.server.providers.AgentRuns())
                    val codex = if (!logins) null else { v: CredentialVault ->
                        wordperch.server.providers.CodexProvider({ error("no engine in this test") }, v) }
                    val routes = AccountRoutes.fromEnvironment(listed, vault, router.base, claude = claude, codex = codex,
                        operator = { ServerSettings.codexOperator(f.store) }, readers = harness?.let { AccountRoutes.Readers(f.store, it) })
                    if (logins) routes.signIns.allowed = { ServerSettings.aiAllowed(f.store, it) }
                    setup.envAccounts = routes
                    setup.accounts = routes
                } else {
                    setup.ownerAccounts = { AccountRoutes.fromSettings(f.store, vault, router.base, harness) }
                    setup.refreshAccounts()
                }
                // No local model: a fresh household with nothing but readers' own accounts.
                application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup) }
                Household(client, f, router, setup).check()
            } }
        }
    }

    @Test fun theOwnerAllowsOpenCodeAndAReaderAddsTheirOpenRouterKey() = household {
        // Fresh: off, on the default free model, and nothing offered to readers.
        val fresh = obj(send("GET", "/api/v2/admin/settings", owner))["readerOpenCode"]!!.jsonObject
        assertEquals(false, fresh["on"]!!.jsonPrimitive.boolean)
        assertEquals(DEFAULT_FREE_MODEL, fresh["freeModel"]!!.jsonPrimitive.content)
        assertEquals(emptyList(), offered())

        // One switch, at once: OpenRouter is listed under OpenCode, saying what free models cost.
        assertEquals(true, obj(turnOn())["readerOpenCode"]!!.jsonObject["on"]!!.jsonPrimitive.boolean)
        val row = rows().single()
        assertEquals("openrouter" to "opencode", row["provider"]!!.jsonPrimitive.content to row["harness"]!!.jsonPrimitive.content)
        assertEquals("api_key" to "signed_out", row["method"]!!.jsonPrimitive.content to row["state"]!!.jsonPrimitive.content)
        assertTrue("Free models may keep" in row["dataHandling"]!!.jsonPrimitive.content)

        // The reader adds their key; OpenRouter checks it first. They allow it once, with spend limits.
        addKey()
        assertEquals("connected", rows().single()["state"]!!.jsonPrimitive.content)

        // Free models only is on, on the server's free model; the reader may choose their own free model.
        val openCode = ServerSettings.readerOpenCode(f.store)
        var mine = intelligence().settings
        assertTrue(mine.openRouterFreeOnly)
        assertEquals(DEFAULT_FREE_MODEL, openCode.freeModelFor(mine))
        choose { it.copy(openRouterFreeModel = "synthetic/reader-2:free") }
        mine = intelligence().settings
        assertEquals("synthetic/reader-2:free", openCode.freeModelFor(mine))
        // A model that isn't free is never chosen for Free models only; turned off, none is chosen here.
        assertEquals(DEFAULT_FREE_MODEL, openCode.freeModelFor(mine.copy(openRouterFreeModel = "synthetic/reader-2")))
        assertNull(openCode.freeModelFor(mine.copy(openRouterFreeOnly = false)))

        // Nothing runs on free models until the reader accepts their terms; withdrawing stops it again.
        assertEquals(ReaderOpenCode.FREE_TERMS_REQUIRED, openCode.refusal(mine))
        choose { it.copy(openRouterFreeAcceptedAt = 1_765_000_000) }
        mine = intelligence().settings
        // The server stamps the acceptance itself, never the device's clock.
        assertTrue(mine.openRouterFreeAcceptedAt!! >= wordperch.server.providers.Intelligence.FREE_TERMS_SINCE)
        assertNull(openCode.refusal(mine))
        assertNull(openCode.refusal(mine.copy(openRouterFreeOnly = false, openRouterFreeAcceptedAt = null)))

        // Nothing serves it in-process: no `account:` choice, and no completion was sent.
        assertTrue(intelligence().models.none { it.id.startsWith("account:") })
        assertTrue(router.sent.isEmpty())

        // Turned off: readers no longer see it, and their key is kept for when it's back.
        obj(send("PUT", "/api/v2/admin/settings", owner, """{"readerOpenCode":{"on":false}}"""))
        assertEquals(emptyList(), offered())
    }

    @Test fun withOpenCodeARunUsesTheReadersFreeModelOnlyOnceTheyAccept() = household(openCode = true) {
        // The owner's free model, listed with a priced endpoint first by tag: only the free one is ever named.
        router.model = DEFAULT_FREE_MODEL
        router.free = true
        router.listing = StandInRouter.listing(StandInRouter.endpoint("a-priced") + "," +
            StandInRouter.endpoint("b-free", pricing = """"prompt":"0","completion":"0","request":"0","image":"0""""), DEFAULT_FREE_MODEL)
        obj(turnOn())
        addKey()
        // Registered: the reader may choose their key for a feature.
        assertTrue(intelligence().models.any { it.id == "account:openrouter" })
        val connections = setup.accounts!!.routes.single { it.id == "openrouter" }.entry.connections
        // As the study routes call it: by the reader's own principal, never the cookie.
        val principal = setup.active!!.readerId(f.reader)
        suspend fun explain() = connections.run(principal, wordperch.plugin.api.TaskRequest(principal, "explain", listOf(StandInRouter.PASSAGE)))
        suspend fun refused() = kotlin.runCatching { explain() }.exceptionOrNull().let { (it as wordperch.server.library.ReaderFailure).reason }

        // Nothing is sent until the reader accepts how free models use their text.
        assertEquals(ReaderOpenCode.FREE_TERMS_REQUIRED, refused())
        assertTrue(router.sent.isEmpty())

        choose { it.copy(openRouterFreeAcceptedAt = 1_765_000_000) }
        val result = explain()
        assertEquals(0L, result.usage.cost)
        val sent = router.sent.single()
        assertEquals(DEFAULT_FREE_MODEL, sent["model"]!!.jsonPrimitive.content)
        val provider = sent["provider"]!!.jsonObject
        assertEquals(listOf("b-free"), provider["only"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals("allow", provider["data_collection"]!!.jsonPrimitive.content)

        // Busy free models say so and never reach a paid one: OpenRouter's rate limit, then no free endpoint up.
        router.nextCompletion(StandInRouter.Completion.RATE_LIMITED)
        assertEquals(AccountRoutes.FREE_BUSY, refused())
        assertEquals(2, router.sent.size)
        assertTrue(router.sent.all { it["model"]!!.jsonPrimitive.content == DEFAULT_FREE_MODEL })
        router.listing = StandInRouter.listing(StandInRouter.endpoint("a-priced"), DEFAULT_FREE_MODEL)
        assertEquals(AccountRoutes.FREE_BUSY, refused())
        assertEquals(2, router.sent.size)

        // Free models only off, as the reader chose: the same model's paid variant, zero-retention, on its cheapest
        // endpoint and billed to their own key.
        choose { it.copy(openRouterFreeOnly = false) }
        val paid = DEFAULT_FREE_MODEL.removeSuffix(":free")
        router.model = paid
        router.free = false
        router.listing = StandInRouter.listing(StandInRouter.endpoint("a-dear",
            pricing = """"prompt":"0.000001","completion":"0.000004","request":"0","image":"0"""") + "," +
            StandInRouter.endpoint("z-cheap"), paid)
        val billed = explain()
        assertTrue(billed.usage.cost!! > 0)
        val zeroRetention = router.sent.last()
        assertEquals(paid, zeroRetention["model"]!!.jsonPrimitive.content)
        val routing = zeroRetention["provider"]!!.jsonObject
        assertEquals(listOf("z-cheap"), routing["only"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals("deny" to true, routing["data_collection"]!!.jsonPrimitive.content to routing["zdr"]!!.jsonPrimitive.boolean)
        assertEquals(false, routing["allow_fallbacks"]!!.jsonPrimitive.boolean)
        // There, OpenRouter's rate limit is its own reason, not free models being busy.
        router.nextCompletion(StandInRouter.Completion.RATE_LIMITED)
        assertEquals("openrouter_quota", refused())
    }

    @Test fun theOperatorsListedRouteKeepsEveryReadersModeAndAcceptance() = household(openCode = true, listed = mapOf(
        "WORDPERCH_AI_PROVIDERS" to "openrouter", "WORDPERCH_OPENROUTER_MODEL" to DEFAULT_FREE_MODEL,
        "WORDPERCH_OPENROUTER_ENDPOINT" to "b-free", "WORDPERCH_OPENROUTER_CEILING_USD" to "0.01")) {
        // The household's own settings: the operator names the free model, its endpoint and the ceiling.
        router.model = DEFAULT_FREE_MODEL
        router.free = true
        val zero = """"prompt":"0","completion":"0","request":"0","image":"0""""
        router.listing = StandInRouter.listing(StandInRouter.endpoint("a-free", pricing = zero) + "," +
            StandInRouter.endpoint("b-free", pricing = zero), DEFAULT_FREE_MODEL)
        val admin = obj(send("GET", "/api/v2/admin/settings", owner))["readerOpenCode"]!!.jsonObject
        assertEquals(true to true, admin["on"]!!.jsonPrimitive.boolean to admin["fixed"]!!.jsonPrimitive.boolean)
        addKey()
        val principal = setup.active!!.readerId(f.reader)
        val connections = setup.accounts!!.routes.single { it.id == "openrouter" }.entry.connections
        suspend fun explain() = connections.run(principal, wordperch.plugin.api.TaskRequest(principal, "explain", listOf(StandInRouter.PASSAGE)))
        suspend fun refused() = kotlin.runCatching { explain() }.exceptionOrNull().let { (it as wordperch.server.library.ReaderFailure).reason }

        // The reader's acceptance is required here too.
        assertEquals(ReaderOpenCode.FREE_TERMS_REQUIRED, refused())
        assertTrue(router.sent.isEmpty())
        choose { it.copy(openRouterFreeAcceptedAt = 1) }
        assertEquals(0L, explain().usage.cost)
        // The operator's named endpoint, for a free model that may keep the text: never zero-retention flags it can't meet.
        val routing = router.sent.single()["provider"]!!.jsonObject
        assertEquals(listOf("b-free"), routing["only"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals("allow", routing["data_collection"]!!.jsonPrimitive.content)
        assertNull(routing["zdr"])

        // Free models only off: zero-retention on the paid variant, within the operator's ceiling.
        choose { it.copy(openRouterFreeOnly = false) }
        val paid = DEFAULT_FREE_MODEL.removeSuffix(":free")
        router.model = paid
        router.free = false
        router.listing = StandInRouter.listing(StandInRouter.endpoint("z-cheap"), paid)
        assertTrue(explain().usage.cost!! > 0)
        val zeroRetention = router.sent.last()
        assertEquals(paid, zeroRetention["model"]!!.jsonPrimitive.content)
        assertEquals(true, zeroRetention["provider"]!!.jsonObject["zdr"]!!.jsonPrimitive.boolean)
    }

    /**
     * The owner's iPhone on build 222: add a key, accept the free models' terms, then Explain, through the study route
     * that writes the receipt. Free models only asks for that one acceptance; a separate approval with spend limits
     * on a route that costs nothing left them refused in a loop. Turned off, the paid route still needs that approval.
     */
    @Test fun onThePhoneAddingAKeyAndAcceptingTheFreeTermsIsEnoughToExplain() = household(openCode = true, listed = mapOf(
        "WORDPERCH_AI_PROVIDERS" to "openrouter", "WORDPERCH_OPENROUTER_MODEL" to DEFAULT_FREE_MODEL,
        "WORDPERCH_OPENROUTER_ENDPOINT" to "meta", "WORDPERCH_OPENROUTER_CEILING_USD" to "0.01")) {
        router.model = DEFAULT_FREE_MODEL
        router.free = true
        router.listing = StandInRouter.listing(StandInRouter.endpoint("meta",
            pricing = """"prompt":"0","completion":"0","request":"0","image":"0""""), DEFAULT_FREE_MODEL)
        router.meaning = "Mara left the iron key with Jory."
        addKey(allow = false)
        choose { it.copy(tasks = it.tasks + ("explain" to "account:openrouter")) }
        f.library.accounts = setup.accounts
        suspend fun explain() = f.library.study(f.reader, false, "book",
            wordperch.study.StudyRequest("explain", noteId = "none"), f.models).complete()
        suspend fun refused() = kotlin.runCatching { explain() }.exceptionOrNull().let { (it as wordperch.server.library.ReaderFailure).reason }

        // Before accepting, the free models' terms are what the reader is asked for, and nothing is sent.
        assertEquals(ReaderOpenCode.FREE_TERMS_REQUIRED, refused())
        assertTrue(router.sent.isEmpty())
        // Accepted on the phone: Explain runs, at no cost, with no other approval.
        choose { it.copy(openRouterFreeAcceptedAt = 1) }
        val page = explain()
        assertEquals("Mara left the iron key with Jory.", page.blocks.single { it.ai && it.kind == "Meaning" }.text)
        assertEquals(1, router.sent.size)
        assertEquals(DEFAULT_FREE_MODEL, router.sent.single()["model"]!!.jsonPrimitive.content)

        // Free models only off: the reader's key may now spend, so it waits for their approval and limits (#17).
        choose { it.copy(openRouterFreeOnly = false) }
        f.library.accounts = setup.accounts
        val paid = DEFAULT_FREE_MODEL.removeSuffix(":free")
        router.model = paid
        router.free = false
        router.listing = StandInRouter.listing(StandInRouter.endpoint("z-cheap"), paid)
        router.meaning = "Jory promised to keep the lantern lit."
        assertEquals(ReaderOpenCode.SPEND_LIMITS_REQUIRED, refused())
        assertEquals(1, router.sent.size)
        allowKey()
        explain()
        assertEquals(paid, router.sent.last()["model"]!!.jsonPrimitive.content)
    }

    /**
     * #157: OpenCode is additive. With the dedicated harnesses listed and their Admin switches on, a reader sees Claude
     * (Claude Code) and ChatGPT (Codex) beside OpenRouter through OpenCode, exactly as they are without OpenRouter;
     * only OpenRouter's row runs through OpenCode, and Admin still offers both switches.
     */
    @Test fun addingOpenCodeHidesNoneOfTheDedicatedSignIns() {
        val dedicated = mapOf("WORDPERCH_AI_PROVIDERS" to "claude,codex")
        val withOpenCode = mapOf("WORDPERCH_AI_PROVIDERS" to "claude,codex,openrouter", "WORDPERCH_OPENROUTER_MODEL" to DEFAULT_FREE_MODEL,
            "WORDPERCH_OPENROUTER_ENDPOINT" to "meta", "WORDPERCH_OPENROUTER_CEILING_USD" to "0.01")
        fun rows(listed: Map<String, String>, openCode: Boolean): List<JsonObject> {
            var seen = emptyList<JsonObject>()
            household(openCode = openCode, listed = listed, logins = true) {
                val principal = setup.active!!.readerId(f.reader)
                assertTrue(ServerSettings.write(f.store, wordperch.server.admin.ServerSettingsChange(claudeReaders = true, codexOperator = true), principal))
                val admin = obj(send("GET", "/api/v2/admin/settings", owner))
                assertEquals(true to true, admin["claudeOffered"]!!.jsonPrimitive.boolean to admin["codexOffered"]!!.jsonPrimitive.boolean)
                seen = rows()
            }
            return seen
        }
        fun JsonObject.id() = this["provider"]!!.jsonPrimitive.content
        fun JsonObject.harness() = (this["harness"] as? kotlinx.serialization.json.JsonPrimitive)?.contentOrNull()
        val before = rows(dedicated, openCode = false)
        val after = rows(withOpenCode, openCode = true)
        assertEquals(listOf("claude", "codex"), before.map { it.id() })
        assertEquals(listOf("claude", "codex", "openrouter"), after.map { it.id() })
        // The dedicated sign-ins are unchanged, and only OpenRouter runs through OpenCode.
        assertEquals(before, after.filter { it.id() != "openrouter" })
        assertEquals(listOf(null, null, "opencode"), after.map { it.harness() })
    }

    private fun kotlinx.serialization.json.JsonPrimitive.contentOrNull() = if (this is kotlinx.serialization.json.JsonNull) null else content

    @Test fun anAcceptanceOfOlderWordingIsAskedAgain() = household {
        val principal = setup.active!!.readerId(f.reader)
        fun store(at: Long) = f.store.transaction { db ->
            db.prepareStatement("INSERT INTO ai_preference VALUES(?,1,?) ON CONFLICT(principal_id) DO UPDATE SET settings=excluded.settings").use {
                it.setString(1, principal)
                it.setString(2, Json.encodeToString(IntelligencePreferences(openRouterFreeAcceptedAt = at)))
                it.executeUpdate()
            }
        }
        store(wordperch.server.providers.Intelligence.FREE_TERMS_SINCE - 1)
        assertNull(intelligence().settings.openRouterFreeAcceptedAt)
        assertEquals(ReaderOpenCode.FREE_TERMS_REQUIRED, ServerSettings.readerOpenCode(f.store).refusal(intelligence().settings))
        store(wordperch.server.providers.Intelligence.FREE_TERMS_SINCE)
        assertEquals(wordperch.server.providers.Intelligence.FREE_TERMS_SINCE, intelligence().settings.openRouterFreeAcceptedAt)
        // Withdrawn, it is gone; accepted again, the server stamps the time.
        choose { it.copy(openRouterFreeAcceptedAt = null) }
        assertNull(intelligence().settings.openRouterFreeAcceptedAt)
        choose { it.copy(openRouterFreeAcceptedAt = 1) }
        assertTrue(intelligence().settings.openRouterFreeAcceptedAt!! > wordperch.server.providers.Intelligence.FREE_TERMS_SINCE)
    }

    @Test fun onlyAFreeModelIsKeptAndOnlyTheOwnerMayChangeIt() = household {
        assertEquals(HttpStatusCode.BadRequest, turnOn("""{"readerOpenCode":{"on":true,"freeModel":"meta/muse-ember-1.1"}}""").status)
        assertEquals(emptyList(), offered())
        assertEquals(HttpStatusCode.Forbidden, send("PUT", "/api/v2/admin/settings", reader, """{"readerOpenCode":{"on":true}}""").status)
        // Blank goes back to the default free model.
        val back = obj(turnOn("""{"readerOpenCode":{"on":true,"freeModel":""}}"""))["readerOpenCode"]!!.jsonObject
        assertEquals(DEFAULT_FREE_MODEL, back["freeModel"]!!.jsonPrimitive.content)
    }

    @Test fun aRefusedKeyIsNotKept() = household {
        obj(turnOn())
        val flow = obj(send("POST", "/api/v2/me/ai/openrouter/sign-in", reader))["flow"]!!.jsonPrimitive.content
        val refused = send("POST", "/api/v2/me/ai/openrouter/sign-in/$flow", reader, """{"code":"${router.refused}"}""")
        assertEquals(HttpStatusCode.UnprocessableEntity, refused.status)
        assertTrue("openrouter_sign_in_failed" in refused.bodyAsText())
        assertEquals("signed_out", rows().single()["state"]!!.jsonPrimitive.content)
    }

    @Test fun aChatAnswerRunsOnTheModelTheReaderPicked() = household(openCode = true) {
        val picked = "other/lantern-2:free"
        router.model = picked
        router.free = true
        router.listing = StandInRouter.listing(StandInRouter.endpoint("b-free", pricing = """"prompt":"0","completion":"0","request":"0","image":"0""""), picked)
        obj(turnOn())
        addKey()
        choose { it.copy(openRouterFreeAcceptedAt = 1_765_000_000) }
        val connections = setup.accounts!!.routes.single { it.id == "openrouter" }.entry.connections
        val principal = setup.active!!.readerId(f.reader)
        suspend fun explain(model: String?) = connections.run(principal,
            wordperch.plugin.api.TaskRequest(principal, "explain", listOf(StandInRouter.PASSAGE), model = model))
        suspend fun refused(model: String) = kotlin.runCatching { explain(model) }.exceptionOrNull()

        // A free model picked in the chat runs on its free endpoint, in place of the reader's own.
        assertEquals(0L, explain(picked).usage.cost)
        assertEquals(picked, router.sent.single()["model"]!!.jsonPrimitive.content)
        // A paid one is refused while Free models only is on, and nothing is sent.
        assertTrue(refused("other/lantern-2") != null)
        assertEquals(1, router.sent.size)

        // Turned off, a paid pick runs zero-retention on the reader's own key.
        choose { it.copy(openRouterFreeOnly = false) }
        router.model = "other/lantern-2"
        router.free = false
        router.listing = StandInRouter.listing(StandInRouter.endpoint("z-cheap"), "other/lantern-2")
        explain("other/lantern-2")
        val paid = router.sent.last()
        assertEquals("other/lantern-2", paid["model"]!!.jsonPrimitive.content)
        assertEquals("deny", paid["provider"]!!.jsonObject["data_collection"]!!.jsonPrimitive.content)
    }

    @Test fun theChatsModelMenuListsOpenRoutersModelsAndKeepsStars() = household(openCode = true) {
        val before = wordperch.server.intelligence.AiModelCatalog.openRouter
        wordperch.server.intelligence.AiModelCatalog.openRouter = wordperch.server.intelligence.OpenRouterModels(fetch = {
            """{"data":[
              {"id":"other/lantern-2:free","name":"Lantern 2 (free)","context_length":131072,"supported_parameters":["tools"],
               "pricing":{"prompt":"0","completion":"0"},"architecture":{"input_modalities":["text"],"output_modalities":["text"]}},
              {"id":"other/lantern-2","name":"Lantern 2","pricing":{"prompt":"0.000002","completion":"0.000008"},
               "supported_parameters":["reasoning"],"architecture":{"input_modalities":["text","image"],"output_modalities":["text"]}}
            ]}"""
        })
        try {
            obj(turnOn())
            addKey()
            suspend fun menu() = json.decodeFromString<wordperch.study.AiModels>(send("GET", "/api/v2/me/ai/models", reader).bodyAsText())
            val account = menu().accounts.single { it.provider == "openrouter" }
            assertEquals(listOf(DEFAULT_FREE_MODEL, "other/lantern-2:free", "other/lantern-2"), account.models.map { it.id },
                "the reader's own model first, then OpenRouter's, free ones first")
            assertEquals(wordperch.server.intelligence.AiModelCatalog.PAID_OFF, account.models.last().hint)
            assertTrue(account.models.last().vision && account.models.last().reasoning)
            assertEquals(null, account.models[1].hint)

            // Stars hold on every device, and a Settings save never drops them.
            val star = wordperch.study.AiModelChoice(account.id, "other/lantern-2:free")
            assertEquals(HttpStatusCode.OK, send("PUT", "/api/v2/me/ai/models/favorites", reader, """{"favorites":[{"account":"${account.id}","model":"other/lantern-2:free"}]}""").status)
            assertEquals(listOf(star), menu().favorites)
            choose { it.copy(openRouterFreeOnly = false) }
            assertEquals(listOf(star), menu().favorites)
            assertEquals(null, menu().accounts.single { it.provider == "openrouter" }.models.last().hint, "paid models open once Free models only is off")
            // Another server's model can't be starred.
            assertEquals(HttpStatusCode.UnprocessableEntity,
                send("PUT", "/api/v2/me/ai/models/favorites", reader, """{"favorites":[{"account":"local:fixture"}]}""").status)
        } finally { wordperch.server.intelligence.AiModelCatalog.openRouter = before }
    }

    @Test fun busyFreeModelsAndOtherAccountProblemsSayWhatHappened() {
        assertEquals("Free models are busy right now. Try again shortly. Nothing was sent.",
            wordperch.server.assistant.accountProblem("openrouter_free_busy"))
        for (reason in listOf("openrouter_free_consent_required", "openrouter_signed_out", "openrouter_credit", "openrouter_account", "openrouter_unavailable",
            "intelligence_account_required", "remote_provider_consent_required"))
            assertTrue(wordperch.server.assistant.accountProblem(reason)!!.contains("Nothing was sent"), reason)
        assertNull(wordperch.server.assistant.accountProblem("reading_place_required"))
    }
}
