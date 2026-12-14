package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.client.ApiException
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/** #31: an Intelligence failure on Ask, X-Ray, Word or a study says what happened in plain words, not a generic error. */
class IntelligenceFailureTest {
    @Test
    fun eachIntelligenceFailureSaysWhatHappenedAndWhatToDo() = runTest {
        Words.load(UiLocale("en"))
        val generic = failure(ApiException(500, "something_new")).message
        val codes = mapOf(
            "local_provider_busy" to 429, "shared_writer_busy" to 429, "provider_unavailable" to 503, "local_provider_unavailable" to 503,
            "provider_not_found" to 404, "ai_provider_not_found" to 404, "provider_grant_required" to 403,
            "remote_provider_consent_required" to 403, "intelligence_confirmation_required" to 409, "intelligence_conflict" to 409,
            "reading_place_required" to 409, "study_prompt_needs_reading" to 409, "invalid_question" to 422,
            "source_changed" to 409, "source_changed_reselect" to 409,
        )
        for ((code, status) in codes) {
            val message = failure(ApiException(status, code)).message
            assertNotEquals(generic, message, code)
            // A 503 from the model must not read as the whole server being down.
            assertFalse("restarting" in message, "$code: $message")
            assertFalse(Regex("[a-z]+_[a-z_]+|\\b[45]\\d\\d\\b").containsMatchIn(message), "$code shows a code: $message")
            assertTrue(message.endsWith("."), "$code: $message")
        }
        assertEquals("Read a little of this book in WordPerch first. Answers only use the pages you've read.",
            failure(ApiException(409, "reading_place_required")).message)
    }
}
