package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import wordperch.client.AiConnection
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.settings.AiStep
import wordperch.ui.screens.settings.aiEnding
import wordperch.ui.screens.settings.aiProblem
import wordperch.ui.screens.settings.aiRowNote
import wordperch.ui.screens.settings.aiSurface

/** The words of Settings → Intelligence's AI accounts and their Connect sheet (#101). */
class AiConnectTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    private val now = 1_800_000_000L
    private fun row(state: String, method: String = "device_code", lastUsedAt: Long? = null) =
        AiConnection("claude", "Claude", "claude.ai", state, method, lastUsedAt)

    @Test fun eachRowSaysWhereTheAccountStands() {
        assertEquals("Not connected. You sign in at claude.ai.", aiRowNote(row("signed_out"), now, tv = false))
        assertEquals("Not connected. Uses your own API key.", aiRowNote(row("signed_out", "api_key"), now, tv = false))
        assertEquals("Connected · last used today", aiRowNote(row("connected", lastUsedAt = now - 60), now, tv = false))
        assertEquals("Connected · last used yesterday", aiRowNote(row("connected", lastUsedAt = now - 86_400), now, tv = false))
        assertEquals("Connected · last used 3 weeks ago", aiRowNote(row("connected", lastUsedAt = now - 21 * 86_400), now, tv = false))
        assertEquals("Connected · not used yet", aiRowNote(row("connected"), now, tv = true))
        assertEquals("Needs sign-in again. claude.ai stopped accepting your sign-in.", aiRowNote(row("needs_sign_in"), now, tv = false))
        assertTrue(aiRowNote(row("needs_sign_in", "api_key"), now, tv = false).startsWith("Needs a new key."))
        // A TV never signs in: it sends the reader to their phone or the web.
        assertEquals("Connect from your phone or the web.", aiRowNote(row("signed_out"), now, tv = true))
    }

    @Test fun everyEndingSaysNothingWasSavedAndOffersAWayOn() {
        for (step in listOf(AiStep.EXPIRED, AiStep.REFUSED, AiStep.CANCELLED)) {
            val (words, again) = aiEnding(step, "claude.ai")
            assertTrue("Nothing was saved." in words, words)
            assertTrue(again.isNotBlank())
        }
        assertEquals("claude.ai didn’t allow the sign-in. Nothing was saved.", aiEnding(AiStep.REFUSED, "claude.ai").first)
        assertEquals("Get a new code", aiEnding(AiStep.EXPIRED, "claude.ai").second)
    }

    @Test fun theServersRefusalsReadAsPlainWords() {
        assertEquals("That QR code was already used or has expired. Show a new one and scan again.", aiProblem("claude_handoff_invalid"))
        assertEquals("Your server’s owner turned this provider off.", aiProblem("ai_provider_not_found"))
        assertNull(aiProblem("something_else"))
        assertEquals("phone", aiSurface(phone = true, tablet = false))
        assertEquals("tablet", aiSurface(phone = false, tablet = true))
        assertEquals("web", aiSurface(phone = false, tablet = false))
    }

    /** #170: ChatGPT through Codex is the operator's alone, and an account without device code sign-in is told where. */
    @Test fun anotherReadersChatGptRowSaysWhyAndTheSettingSaysWhereToTurnItOn() {
        val reason = "Not available for your account yet. Only the person who runs this server can use their ChatGPT plan here."
        val other = AiConnection("codex", "ChatGPT", "auth.openai.com", "not_for_you", "device_code", reason = reason)
        assertEquals(reason, aiRowNote(other, now, tv = false))
        assertEquals("Not available for your account yet.", aiRowNote(other.copy(reason = null), now, tv = true))
        val setting = assertNotNull(aiProblem("codex_sign_in_setting"))
        assertTrue("Security" in setting && "device code" in setting && "workspace" in setting, setting)
        assertTrue("person who runs this server" in assertNotNull(aiProblem("codex_operator_only")))
    }
}
