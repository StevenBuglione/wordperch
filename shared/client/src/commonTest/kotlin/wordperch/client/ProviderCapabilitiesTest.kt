package wordperch.client

import kotlin.test.*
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
