package wordperch.ui.screens

import wordperch.client.AiConnection
import wordperch.client.AiConnections
import wordperch.client.CredentialStatus
import wordperch.study.providers.AccountAction
import wordperch.study.providers.AccountResult
import wordperch.study.providers.AccountState
import wordperch.study.providers.PersonalAccounts
import wordperch.study.providers.Provider
import wordperch.ui.screens.settings.AiOverview
import wordperch.ui.screens.settings.deviceRoutes
import wordperch.ui.screens.settings.leftover
import wordperch.ui.screens.settings.permissionNote
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** One list of a reader's AI accounts (#27): server rows, kept keys nothing offers, then this device's own routes. */
class AiAccountListTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    private fun offered(provider: String, state: String = "connected", tasks: List<String> = listOf("explain"), credential: String? = null) =
        AiConnection(provider, provider.replaceFirstChar(Char::uppercase), "$provider.example", state, credential = credential, tasks = tasks)

    private fun kept(provider: String) = CredentialStatus("h-$provider", "intelligence", provider, "api_key",
        "${provider.replaceFirstChar(Char::uppercase)} API key", state = "linked", createdAt = 1, updatedAt = 1)

    private fun device(vararg providers: Provider, sample: Boolean = false) = object : PersonalAccounts {
        override val supported = providers.toSet()
        override val sampleOnly = sample
        override suspend fun perform(provider: Provider, action: AccountAction, slot: Int) = AccountResult(AccountState.SIGNED_OUT)
    }

    @Test fun aKeyTheServerOffersIsOneRowAndOneItNoLongerOffersIsKeptForRemoval() {
        val overview = AiOverview(AiConnections(listOf(offered("openrouter", credential = "intelligence/openrouter"), offered("claude"))),
            listOf(kept("openrouter"), kept("openai")))
        assertEquals(listOf("openai"), overview.leftover().map { it.provider })
    }

    @Test fun aRouteThisDeviceRunsShowsOnlyWhenTheServerHasNothingForIt() {
        val both = device(Provider.CHATGPT, Provider.OPENROUTER)
        // Nothing on the server: both of this device's routes show.
        assertEquals(listOf(Provider.CHATGPT, Provider.OPENROUTER), deviceRoutes(both, AiOverview(AiConnections(), emptyList())))
        // The server offers OpenRouter: never a second OpenRouter row.
        assertEquals(listOf(Provider.CHATGPT), deviceRoutes(both, AiOverview(AiConnections(listOf(offered("openrouter"))), emptyList())))
        // The vault keeps an OpenRouter key the server no longer offers: still one row, the kept key.
        assertEquals(listOf(Provider.CHATGPT), deviceRoutes(both, AiOverview(AiConnections(), listOf(kept("openrouter")))))
        // A disposable sample session and a device with no runtime list nothing.
        assertTrue(deviceRoutes(device(Provider.CHATGPT, sample = true), null).isEmpty())
        assertTrue(deviceRoutes(null, null).isEmpty())
    }

    @Test fun permissionsSayWhatAnAccountMayRunAndWhereItStands() = runTest {
        Words.load(UiLocale("en"))
        assertEquals("May run Explain, Recaps and Quizzes", permissionNote(offered("openrouter", tasks = listOf("explain", "recap", "quiz"))))
        assertEquals("May run Explain · Not connected", permissionNote(offered("claude", state = "signed_out")))
        assertEquals("May run Voice conversation · Needs sign-in again", permissionNote(offered("codex", state = "needs_sign_in", tasks = listOf("conversation"))))
    }
}
