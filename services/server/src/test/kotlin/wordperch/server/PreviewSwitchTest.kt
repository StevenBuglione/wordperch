package wordperch.server

import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The voice preview opens only on a standalone numeric-loopback reader (docs/v2.0/intelligence/personal-routes.md). */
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

    @Test fun voiceIsOffByDefault() {
        assertFalse(voiceTrial(emptyMap()))
        assertFalse(voiceTrial(standalone))
        // "true" or "yes" is not the reviewed switch value.
        assertFalse(voiceTrial(standalone + ("WORDPERCH_VOICE_TRIAL" to "true")))
    }

    @Test fun aHouseholdServerCannotOpenTheVoicePreview() {
        for (shape in household) {
            val env = standalone + shape
            assertFalse(standaloneLoopback(env), "$shape")
            assertFalse(voiceTrial(env + ("WORDPERCH_VOICE_TRIAL" to "1")), "$shape")
        }
    }

    @Test fun voiceNeedsItsOwnSwitchAndAnExplicitLoopbackBind() {
        assertTrue(voiceTrial(standalone + ("WORDPERCH_VOICE_TRIAL" to "1")))
        assertFalse(voiceTrial(standalone + ("WORDPERCH_CODEX_CLI_BIN" to "/usr/bin/codex")))
        // The default bind address is loopback, but voice still requires it to be stated.
        assertFalse(voiceTrial(standalone - "WORDPERCH_BIND_ADDRESS" + ("WORDPERCH_VOICE_TRIAL" to "1")))
    }
}
