package wordperch.ui.screens

import kotlinx.serialization.json.Json
import wordperch.client.CredentialInput
import wordperch.client.CredentialList
import wordperch.ui.screens.settings.stateLabel
import wordperch.ui.screens.settings.summary
import wordperch.ui.screens.settings.usedAgo
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words

/** Connected accounts in Settings (#91): what a row says about a secret the server keeps, never the secret. */
class ConnectedAccountsTest {
    private val now = 1_800_000_000L

    // The shape the server sends: a handle and a state, no value.
    private val list = Json { ignoreUnknownKeys = true }.decodeFromString<CredentialList>("""
        {"slots":[{"kind":"library","provider":"kavita","method":"api_key","title":"Kavita account"},
                  {"kind":"intelligence","provider":"openrouter","method":"api_key","title":"OpenRouter API key"}],
         "credentials":[
           {"handle":"h1","kind":"library","provider":"kavita","method":"api_key","title":"Kavita account","label":null,
            "state":"linked","expiresAt":null,"createdAt":1,"updatedAt":1,"lastUsedAt":${now - 300}},
           {"handle":"h2","kind":"intelligence","provider":"openrouter","method":"api_key","title":"OpenRouter API key","label":null,
            "state":"needs_relink","expiresAt":null,"createdAt":1,"updatedAt":1,"lastUsedAt":${now - 2 * 86_400}},
           {"handle":"h3","kind":"intelligence","provider":"other","method":"api_key","title":"Other key","label":null,
            "state":"expired","expiresAt":10,"createdAt":1,"updatedAt":1,"lastUsedAt":null}]}
    """)

    @Test fun eachRowSaysItsStateAndWhenItWasLastUsed() = runTest {
        Words.load(UiLocale("en"))
        val (kavita, router, other) = list.credentials
        assertEquals("Linked · Last used 5 min ago", kavita.summary(now))
        assertEquals("Needs relinking · Last used 2 days ago", router.summary(now))
        assertEquals("Expired · Not used yet", other.summary(now))
        assertEquals("Needs relinking", router.stateLabel())
    }

    @Test fun timesReadNaturally() = runTest {
        Words.load(UiLocale("en"))
        assertEquals("just now", usedAgo(now - 10, now))
        assertEquals("3 h ago", usedAgo(now - 3 * 3600, now))
        assertEquals("yesterday", usedAgo(now - 86_400 - 10, now))
        assertEquals("just now", usedAgo(now + 60, now), "a clock running ahead isn't read as the future")
        assertNull(usedAgo(null, now))
    }

    @Test fun aSecretOnItsWayToTheServerCantBePrinted() {
        val secret = "sk-or-v1-synthetic-" + "7f3a".repeat(12)
        assertFalse(secret in CredentialInput(secret).toString())
    }
}
