package wordperch.server

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Denied combinations from the personal route decision (docs/v2.0/intelligence/personal-routes.md, #47). */
class PreviewSwitchTest {
    private val standalone = mapOf("WORDPERCH_BIND_ADDRESS" to "127.0.0.1", "WORDPERCH_PORT" to "18792",
        "WORDPERCH_LOCAL_PORT" to "18792")
    private val household = listOf(
        mapOf("WORDPERCH_PUBLIC_ORIGIN" to "https://library.example.test"),
        mapOf("WORDPERCH_BASE_PATH" to "/books"),
        mapOf("WORDPERCH_BIND_ADDRESS" to "0.0.0.0"),
        mapOf("WORDPERCH_BIND_ADDRESS" to "::1"),
        mapOf("WORDPERCH_LOCAL_PORT" to "8785"),
    )
    private val switches = listOf("WORDPERCH_PERSONAL_PASSAGES", "WORDPERCH_CONNECTOR_DEMO", "WORDPERCH_PLAN_TRIAL",
        "WORDPERCH_NOTES_TRIAL", "WORDPERCH_HIGHLIGHT_PRACTICE", "WORDPERCH_COMPANION_PRACTICE", "WORDPERCH_VOICE_TRIAL")

    @Test fun everyPreviewIsOffByDefault() {
        assertNull(previewRoutes(emptyMap()))
        assertNull(previewRoutes(standalone))
        assertFalse(voiceTrial(emptyMap()))
        assertFalse(voiceTrial(standalone))
        // A host CLI login is never a reader's route.
        assertNull(previewRoutes(standalone + ("WORDPERCH_CODEX_CLI_BIN" to "/usr/bin/codex")))
        // "true" or "yes" is not the reviewed switch value.
        assertNull(previewRoutes(standalone + ("WORDPERCH_PERSONAL_PASSAGES" to "true")))
        assertFalse(voiceTrial(standalone + ("WORDPERCH_VOICE_TRIAL" to "true")))
    }

    @Test fun aHouseholdServerCannotOpenAPersonalRoute() {
        val all = switches.associateWith { "1" } - "WORDPERCH_PERSONAL_PASSAGES"
        for (shape in household) {
            val env = standalone + shape
            assertFalse(standaloneLoopback(env), "$shape")
            assertFalse(voiceTrial(env + all), "$shape")
            val broker = requireNotNull(previewRoutes(env + all))
            assertFalse(broker.planTrials, "$shape")
            assertFalse(broker.noteTrials, "$shape")
            assertFalse(broker.highlightPractice, "$shape")
            assertFalse(broker.personalPassages, "$shape")
            assertEquals("Personal passages require a standalone local reader", assertFailsWith<IllegalArgumentException> {
                previewRoutes(env + ("WORDPERCH_PERSONAL_PASSAGES" to "1"))
            }.message, "$shape")
        }
    }

    @Test fun realPassagesAndPracticeNeverShareOneServer() {
        assertTrue(requireNotNull(previewRoutes(standalone + ("WORDPERCH_PERSONAL_PASSAGES" to "1"))).personalPassages)
        assertFailsWith<IllegalArgumentException> {
            previewRoutes(standalone + mapOf("WORDPERCH_PERSONAL_PASSAGES" to "1", "WORDPERCH_CONNECTOR_DEMO" to "1"))
        }
        val practice = requireNotNull(previewRoutes(standalone + mapOf("WORDPERCH_CONNECTOR_DEMO" to "1",
            "WORDPERCH_PLAN_TRIAL" to "1")))
        assertTrue(practice.planTrials)
        assertFalse(practice.personalPassages)
        // A trial switch without the connector switch opens nothing.
        assertNull(previewRoutes(standalone + mapOf("WORDPERCH_PLAN_TRIAL" to "1", "WORDPERCH_NOTES_TRIAL" to "1",
            "WORDPERCH_HIGHLIGHT_PRACTICE" to "1", "WORDPERCH_COMPANION_PRACTICE" to "1")))
    }

    @Test fun voiceNeedsItsOwnSwitchAndAnExplicitLoopbackBind() {
        assertTrue(voiceTrial(standalone + ("WORDPERCH_VOICE_TRIAL" to "1")))
        // The text plan switch never enables voice, and voice never enables the text route.
        assertFalse(voiceTrial(standalone + ("WORDPERCH_PERSONAL_PASSAGES" to "1")))
        assertNull(previewRoutes(standalone + ("WORDPERCH_VOICE_TRIAL" to "1")))
        // The default bind address is loopback, but voice still requires it to be stated.
        assertFalse(voiceTrial(standalone - "WORDPERCH_BIND_ADDRESS" + ("WORDPERCH_VOICE_TRIAL" to "1")))
    }
}
