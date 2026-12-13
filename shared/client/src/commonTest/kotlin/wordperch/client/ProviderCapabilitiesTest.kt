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

    @Test fun claudeSubscriptionIsExternalOnly() {
        assertEquals(Access.EXTERNAL, Provider.CLAUDE.access)
        assertEquals(Removal.NOT_CONNECTED, Provider.CLAUDE.removal)
        assertEquals(Modalities(), Provider.CLAUDE.maximum)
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
