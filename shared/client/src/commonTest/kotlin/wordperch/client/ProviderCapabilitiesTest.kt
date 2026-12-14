package wordperch.client

import kotlin.test.*
import kotlinx.serialization.json.Json
import wordperch.study.ModelOption
import wordperch.study.readingTasks
import wordperch.study.providers.*
import wordperch.study.providers.Modality.*

class ProviderCapabilitiesTest {
    private val all = Modalities(Modality.entries.toSet(), Modality.entries.toSet(), liveVoice = true)
    private val text = Modalities(setOf(TEXT), setOf(TEXT))
    @Test fun intersectionCanOnlyRemoveCapabilities() {
        val chat = Provider.CHATGPT.available(all, all, all)
        assertTrue(chat.accepts(IMAGE, TEXT))
        assertFalse(chat.accepts(TEXT, IMAGE))
        assertFalse(chat.accepts(VOICE, VOICE))
        val router = Provider.OPENROUTER.available(all, all, all)
        assertTrue(router.accepts(VOICE, VOICE))
        assertFalse(router.accepts(VOICE, VOICE, live = true))
        assertEquals(text, Provider.OPENROUTER.available(text, all, all))
        assertEquals(text, Provider.OPENROUTER.available(all, text, all))
        assertEquals(text, Provider.OPENROUTER.available(all, all, text))
        assertFails { Modalities(liveVoice = true) }
    }
    private class FixtureAdapter(val path: InferencePath, var grant: Permission?, var deployment: Distribution?,
                                 var model: Modalities?, var tasks: Set<Capability>) {
        fun permits(request: Capability) = path.permits(request, grant, deployment, model, tasks)
    }

    @Test fun planNeverExpandsIntoAnActionOrAnotherPayer() {
        val explain = Capability.explain
        val image = explain.copy(input = IMAGE)
        val voice = Capability.bookmark
        val plan = FixtureAdapter(InferencePath.PLAN, Permission.CHATGPT_PLAN, Distribution.PERSONAL_PREVIEW,
            all, setOf(explain, image, voice, explain.copy(action = ReadingAction.BOOKMARK)))
        assertTrue(plan.permits(explain))
        assertFalse(plan.permits(image))
        assertFalse(plan.permits(voice))
        assertFalse(plan.permits(explain.copy(action = ReadingAction.BOOKMARK)))
        assertFalse(plan.path.matches("openai", "personal-credits"))
        assertFalse(plan.path.matches("openrouter", "chatgpt-plan"))
        plan.model = Modalities(setOf(IMAGE), setOf(TEXT))
        assertFalse(plan.permits(explain))
        plan.model = all
        plan.tasks = setOf(image)
        assertFalse(plan.permits(explain))
        plan.tasks = setOf(explain)
        plan.deployment = Distribution.HOUSEHOLD
        assertFalse(plan.permits(explain))
        plan.deployment = Distribution.PERSONAL_PREVIEW
        plan.grant = null
        assertFalse(plan.permits(explain))
    }

    @Test fun voiceRequiresTheSpecificActionAccountAndLiveModel() {
        val bookmark = Capability.bookmark
        val unscoped = bookmark.copy(action = null)
        val voice = FixtureAdapter(InferencePath.CODEX, Permission.CODEX_SESSION, Distribution.VOICE_PREVIEW,
            all, setOf(bookmark, unscoped))
        assertTrue(voice.permits(bookmark))
        assertFalse(voice.permits(unscoped))
        voice.model = all.copy(liveVoice = false)
        assertFalse(voice.permits(bookmark))
        voice.model = all
        voice.grant = Permission.CHATGPT_PLAN
        assertFalse(voice.permits(bookmark))
        assertNull(IntelligenceTask.from("delete"))
    }

    @Test fun legacyOptionsRemainLocalAndTaskSpecific() {
        val option = Json.decodeFromString<ModelOption>(
            """{"id":"local:test","label":"Example","service":"Ollama","destination":"local","tasks":["quiz","unknown"]}""")
        assertTrue(option.supports("quiz"))
        assertFalse(option.supports("unknown"))
        assertFalse(option.supports("ask"))
        assertFalse(option.supportsDefault())
        assertTrue(option.copy(tasks = readingTasks).supportsDefault())
        assertFalse(option.copy(status = "offline").supports("quiz"))
        assertFalse(option.copy(destination = "openai").supports("quiz"))
        assertFalse(option.copy(billing = "chatgpt-plan").supports("quiz"))
        assertFalse(option.copy(id = "remote:other").supports("quiz"))
        assertFalse(option.copy(service = "unknown").supports("quiz"))
    }

    /** #191: a reader's own account is chosen per feature, never as the default, and only on its own path. */
    @Test fun anAccountOptionIsChosenPerFeatureOnly() {
        val account = ModelOption("account:openrouter", "synthetic/reader-1", "OpenRouter", "openrouter",
            listOf("explain", "quiz", "recap"), billing = "personal-credits")
        assertTrue(account.supports("explain"))
        assertTrue(account.supportsAccount("quiz"))
        assertFalse(account.supportsServer("explain"), "never shown as this server's free model")
        assertFalse(account.supports("ask"), "only the tasks it declares")
        assertTrue(account.copy(tasks = readingTasks).supports("word"), "every reading task on the router path (#172)")
        assertFalse(account.copy(tasks = readingTasks).supportsDefault(), "never the default")
        assertFalse(account.copy(status = "needs_sign_in").supports("explain"))
        assertFalse(account.copy(billing = "none").supports("explain"), "the reader's own credits only")
        assertFalse(account.copy(id = "account:").supports("explain"))
        assertFalse(account.copy(id = "local:openrouter").supports("explain"))
    }

    /** #69: the catalog entry grants nothing by itself. The only Claude inference is a reader's own server-held
     * connection, for that reader's text Explain, and nothing else. */
    @Test fun claudeRunsOnlyAsTheSignedInReadersOwnExplain() {
        assertEquals(Modalities(), Provider.CLAUDE.available(all, all, all))
        val claude = FixtureAdapter(InferencePath.CLAUDE, Permission.CLAUDE_SIGN_IN, Distribution.HOUSEHOLD,
            all, setOf(Capability.explain, Capability.explain.copy(input = IMAGE), Capability.bookmark,
                Capability(IntelligenceTask.ASK), Capability.explain.copy(action = ReadingAction.BOOKMARK)))
        assertTrue(claude.permits(Capability.explain))
        for (other in claude.tasks - Capability.explain) assertFalse(claude.permits(other), "$other")
        for (deployment in Distribution.entries - Distribution.HOUSEHOLD) {
            claude.deployment = deployment
            assertFalse(claude.permits(Capability.explain), "$deployment")
        }
        claude.deployment = Distribution.HOUSEHOLD
        for (grant in Permission.entries - Permission.CLAUDE_SIGN_IN + listOf(null)) {
            claude.grant = grant
            assertFalse(claude.permits(Capability.explain), "$grant")
        }
        claude.grant = Permission.CLAUDE_SIGN_IN
        claude.model = Modalities(setOf(IMAGE), setOf(TEXT))
        assertFalse(claude.permits(Capability.explain))
        // A Claude sign-in never opens a ChatGPT, OpenRouter, Console or household payer, and no other grant opens Claude.
        assertTrue(InferencePath.CLAUDE.matches("anthropic", "claude-plan"))
        assertFalse(InferencePath.CLAUDE.matches("anthropic", "api"))
        assertFalse(InferencePath.CLAUDE.matches("local", "local"))
        for (path in InferencePath.entries - InferencePath.CLAUDE)
            for (deployment in Distribution.entries)
                assertFalse(path.permits(Capability.explain, Permission.CLAUDE_SIGN_IN, deployment, all,
                    setOf(Capability.explain)), "$path $deployment")
    }

    /**
     * #157: OpenCode carries only a reader's own OpenRouter key, for the six text reading tasks on the household. No
     * subscription runs through it (decision of December 14, 2026), and no other provider's key until one qualifies.
     * The dedicated harnesses keep their own paths beside it.
     */
    @Test fun openCodeCarriesOnlyAReadersOpenRouterKeyForTextReadingTasks() {
        assertEquals(listOf(InferencePath.ROUTER_KEY), InferencePath.entries.filter { it.harness == Harness.OPENCODE })
        val path = InferencePath.ROUTER_KEY
        val qualified = listOf(IntelligenceTask.EXPLAIN, IntelligenceTask.ASK, IntelligenceTask.QUIZ, IntelligenceTask.RECAP,
            IntelligenceTask.XRAY, IntelligenceTask.WORD)
        for (task in IntelligenceTask.entries) {
            val request = Capability(task)
            assertEquals(task in qualified, path.permits(request, Permission.READER_KEY, Distribution.HOUSEHOLD, all, setOf(request)), "$task")
        }
        for (request in listOf(Capability.explain.copy(input = IMAGE), Capability.explain.copy(output = VOICE),
                Capability.explain.copy(input = VOICE), Capability.bookmark, Capability.explain.copy(action = ReadingAction.BOOKMARK)))
            assertFalse(path.permits(request, Permission.READER_KEY, Distribution.HOUSEHOLD, all, setOf(request)), "$request")
        for (deployment in Distribution.entries - Distribution.HOUSEHOLD)
            assertFalse(path.permits(Capability.explain, Permission.READER_KEY, deployment, all, setOf(Capability.explain)), "$deployment")
        for (grant in Permission.entries - Permission.READER_KEY)
            assertFalse(path.permits(Capability.explain, grant, Distribution.HOUSEHOLD, all, setOf(Capability.explain)), "$grant")
        for (provider in Provider.entries) for (grant in Permission.entries)
            assertEquals(provider == Provider.OPENROUTER && grant == Permission.READER_KEY,
                Harness.OPENCODE.carries(provider, grant), "OpenCode with $provider $grant")
        // Subscriptions stay in their own harnesses, and Antigravity's carries nothing until it qualifies (#156).
        assertEquals(Harness.CLAUDE_CODE, InferencePath.CLAUDE.harness)
        assertEquals(Harness.CODEX, InferencePath.CODEX_PLAN.harness)
        assertTrue(Harness.CLAUDE_CODE.carries(Provider.CLAUDE, Permission.CLAUDE_SIGN_IN))
        assertTrue(Harness.CODEX.carries(Provider.CHATGPT, Permission.CHATGPT_OPERATOR))
        for (provider in Provider.entries) for (grant in Permission.entries) {
            assertFalse(Harness.ANTIGRAVITY.carries(provider, grant), "Antigravity with $provider $grant")
            if (provider != Provider.CLAUDE) assertFalse(Harness.CLAUDE_CODE.carries(provider, grant), "Claude Code with $provider")
            if (provider != Provider.CHATGPT) assertFalse(Harness.CODEX.carries(provider, grant), "Codex with $provider")
        }
        // A reader's OpenRouter key still serves only that reader.
        val key = ReaderConnection(Provider.OPENROUTER, "reader-a")
        assertTrue(key.permits("reader-a", Capability.explain, all, setOf(Capability.explain)))
        assertFalse(key.permits("reader-b", Capability.explain, all, setOf(Capability.explain)))
    }

    /** #69: reader A's request never runs on reader B's connection, from any device or role. */
    @Test fun aReadersClaudeConnectionServesOnlyThatReader() {
        val alice = ReaderConnection(Provider.CLAUDE, "reader-a")
        val bob = ReaderConnection(Provider.CLAUDE, "reader-b")
        val tasks = setOf(Capability.explain)
        assertTrue(alice.permits("reader-a", Capability.explain, all, tasks))
        assertTrue(bob.permits("reader-b", Capability.explain, all, tasks))
        for (requester in listOf("reader-b", "admin", "household", "", "reader-a ", "READER-A", "reader-a2"))
            assertFalse(alice.permits(requester, Capability.explain, all, tasks), requester)
        assertFalse(bob.permits("reader-a", Capability.explain, all, tasks))
        assertNotEquals(alice, bob)
        // Only Claude and OpenRouter have a server-held path for every reader. A ChatGPT connection carries nothing
        // unless its reader operates the server (#170); an Antigravity one carries nothing at all.
        for (provider in Provider.entries - Provider.CLAUDE - Provider.OPENROUTER)
            assertFalse(ReaderConnection(provider, "reader-a").permits("reader-a", Capability.explain, all, tasks))
        for (provider in Provider.entries - Provider.CLAUDE - Provider.OPENROUTER - Provider.CHATGPT)
            assertFalse(ReaderConnection(provider, "reader-a", operator = true).permits("reader-a", Capability.explain, all, tasks))
        assertFalse(alice.permits("reader-a", Capability.explain.copy(input = IMAGE), all, tasks + Capability.explain.copy(input = IMAGE)))
        assertFalse(alice.permits("reader-a", Capability.explain, null, tasks))
        assertFails { ReaderConnection(Provider.CLAUDE, "") }
        assertFails { ReaderConnection(Provider.CLAUDE, "../reader-b") }
        assertEquals("ReaderConnection(CLAUDE)", alice.toString())
    }

    /** #170: the operator's own ChatGPT plan runs one text Explain for the operator only. */
    @Test fun theOperatorsChatGptConnectionServesOnlyTheOperator() {
        val tasks = setOf(Capability.explain)
        val operator = ReaderConnection(Provider.CHATGPT, "reader-a", operator = true)
        assertTrue(operator.permits("reader-a", Capability.explain, all, tasks))
        assertFalse(ReaderConnection(Provider.CHATGPT, "reader-b").permits("reader-b", Capability.explain, all, tasks))
        for (requester in listOf("reader-b", "admin", "household", "READER-A"))
            assertFalse(operator.permits(requester, Capability.explain, all, tasks), requester)
        for (task in IntelligenceTask.entries.map { Capability(it) } - Capability.explain)
            assertFalse(operator.permits("reader-a", task, all, tasks + task), "$task")
        assertFalse(operator.permits("reader-a", Capability.explain.copy(input = IMAGE), all, tasks + Capability.explain.copy(input = IMAGE)))
        assertFalse(operator.permits("reader-a", Capability.bookmark, all, tasks + Capability.bookmark))
        assertEquals("ReaderConnection(CHATGPT)", operator.toString())
    }

    /** #172: a reader's own OpenRouter key runs tool-free text for that reader only, never images, voice or actions. */
    @Test fun aReadersOpenRouterKeyServesOnlyThatReaderAndOnlyText() {
        val alice = ReaderConnection(Provider.OPENROUTER, "reader-a")
        // Every tool-free reading task (#172), and nothing that needs a live session or tools.
        val toolFree = listOf(IntelligenceTask.EXPLAIN, IntelligenceTask.ASK, IntelligenceTask.QUIZ, IntelligenceTask.RECAP,
            IntelligenceTask.XRAY, IntelligenceTask.WORD).map { Capability(it) }.toSet()
        for (request in toolFree) assertTrue(alice.permits("reader-a", request, text, toolFree), "$request")
        for (requester in listOf("reader-b", "admin", "household", "READER-A"))
            assertFalse(alice.permits(requester, Capability.explain, text, toolFree), requester)
        for (task in IntelligenceTask.entries.map { Capability(it) } - toolFree)
            assertFalse(alice.permits("reader-a", task, all, toolFree + task), "$task")
        assertFalse(alice.permits("reader-a", Capability.explain.copy(input = IMAGE), all, toolFree + Capability.explain.copy(input = IMAGE)))
        assertFalse(alice.permits("reader-a", Capability.explain, Modalities(setOf(IMAGE), setOf(TEXT)), toolFree))
        assertFalse(alice.permits("reader-a", Capability.explain, null, toolFree))
        // Only what the provider declared runs, even on the qualified path.
        assertFalse(alice.permits("reader-a", Capability(IntelligenceTask.QUIZ), text, setOf(Capability.explain)))
        assertEquals("ReaderConnection(OPENROUTER)", alice.toString())
    }

    /** #69 and #101: a TV may only show the QR reference. Claude's page and its code stay on the reader's own device. */
    @Test fun theTvCannotSignInToClaudeItself() {
        assertTrue(SignInStep.SHOW_HANDOFF.allowedOn(SignInSurface.TV))
        assertFalse(SignInStep.OPEN_PROVIDER.allowedOn(SignInSurface.TV))
        assertFalse(SignInStep.RELAY_CODE.allowedOn(SignInSurface.TV))
        for (surface in SignInSurface.entries - SignInSurface.TV)
            assertTrue(SignInStep.entries.all { it.allowedOn(surface) }, "$surface")
    }

    @Test fun noImplicitEntitlementOrFallback() {
        for (provider in Provider.entries) {
            assertEquals(Modalities(), provider.available(null, all, all))
            assertEquals(Modalities(), provider.available(all, null, all))
            assertEquals(Modalities(), provider.available(all, all, null))
        }
        assertEquals(Modalities(), Provider.CLAUDE.available(all, all, all))
        assertEquals(Modalities(), Provider.ANTIGRAVITY.available(all, all, all))
        assertFails { AccountCommand("", Provider.CHATGPT, AccountAction.STATUS) }
        assertFails { AccountCommand("reader", Provider.OPENROUTER, AccountAction.STATUS, 1) }
    }
}
