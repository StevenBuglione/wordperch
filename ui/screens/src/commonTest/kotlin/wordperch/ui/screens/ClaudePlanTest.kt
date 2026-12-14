package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import wordperch.client.AiConnection
import wordperch.ui.screens.settings.aiAccountCategory
import wordperch.ui.screens.settings.aiHandoffCheck
import wordperch.ui.screens.settings.aiProblem
import wordperch.ui.screens.setup.claudeReaderQuestions

/** The words of each reader's own Claude plan (#155): its page, the phone's check after a QR code, and the owner's switch. */
class ClaudePlanTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    private fun claude(state: String) = AiConnection("claude", "Claude", "claude.ai", state, "paste_code")

    @Test fun thePageNamesOnlyTheKindOfAccount() {
        assertEquals("Claude plan", aiAccountCategory(claude("connected")))
        assertEquals("Another kind of Claude account", aiAccountCategory(claude("other_account")))
        assertEquals("Not signed in", aiAccountCategory(claude("signed_out")))
        assertEquals("Needs sign-in again", aiAccountCategory(claude("needs_sign_in")))
        assertEquals("Can’t check right now", aiAccountCategory(claude("unavailable")))
        // A device-code account has no plan to name.
        assertEquals("Connected", aiAccountCategory(claude("connected").copy(method = "device_code")))
    }

    @Test fun aScannedCodeSaysWhoIsSigningInToWhatAndWhere() {
        val check = aiHandoffCheck(claude("signed_out"), "Sam")
        assertTrue(check.startsWith("You’re signing in to Claude as Sam, at claude.ai."), check)
        assertTrue("on your own screen" in check)
        assertFalse("Sam" in aiHandoffCheck(claude("signed_out"), null))
    }

    @Test fun refusalsSayWhatToDo() {
        assertTrue("someone else" in aiProblem("claude_handoff_other_reader")!!)
        assertTrue("already used or has expired" in aiProblem("claude_handoff_invalid")!!)
        assertTrue("Nothing was saved" in aiProblem("claude_sign_in_failed")!!)
        assertEquals("Your server’s owner turned this provider off.", aiProblem("ai_provider_not_found"))
    }

    @Test fun theOwnerSeesEveryOpenQuestionBeforeTurningItOn() = runTest {
        Words.load(UiLocale("en"))
        assertEquals(5, claudeReaderQuestions.size)
        assertTrue(claudeReaderQuestions.first().startsWith("Anthropic’s terms."))
        // WordPerch's own feature is never called by Anthropic's product name.
        assertTrue(claudeReaderQuestions.none { "Claude Code" in it })
    }
}

/** What a running request names (#155): the reader's own plan, or the server's own model as before. */
class StudyRouteTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    private fun plan(recipient: String, destination: String, billing: String, model: String? = null, task: String = "explain") =
        wordperch.study.PreparedStudy("op", "prep", 0, task, recipient, model, destination, billing)

    @Test fun aReadersPlanIsNamedAsTheirs() {
        assertEquals("Explain with Claude" to "Uses your Claude plan · 1 passage",
            wordperch.ui.screens.study.studyRoute(plan("Claude", "Anthropic", "claude-plan", "haiku"), "1 passage"))
        assertEquals("Claude · haiku" to "Uses your Claude plan · 2 passages",
            wordperch.ui.screens.study.studyRoute(plan("Claude", "Anthropic", "claude-plan", "haiku", task = "recap"), "2 passages"))
    }

    @Test fun theServersOwnModelReadsAsBefore() {
        assertEquals("Ollama · gemma3" to "Local · 1 passage · Free",
            wordperch.ui.screens.study.studyRoute(plan("Ollama", "local", "none", "gemma3"), "1 passage"))
        assertEquals("Preparing with AI…" to "Local · 1 passage · Free",
            wordperch.ui.screens.study.studyRoute(plan("WordPerch", "source", "none"), "1 passage"))
        assertEquals("Preparing with AI…" to "1 passage", wordperch.ui.screens.study.studyRoute(null, "1 passage"))
    }
}
