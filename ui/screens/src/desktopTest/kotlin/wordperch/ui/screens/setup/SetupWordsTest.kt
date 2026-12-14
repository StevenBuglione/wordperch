package wordperch.ui.screens.setup

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import wordperch.client.ApiException

/** Setup's Kavita errors in plain words (#76): each says what went wrong and what to try, and none is the same as another. */
class SetupWordsTest {
    @Test
    fun eachKavitaFailureSaysWhatToTry() {
        val failures = mapOf(
            "upstream_unavailable" to (503 to "Nothing answered"),
            "upstream_dns_error" to (503 to "can't find that name"),
            "upstream_tls_error" to (503 to "certificate"),
            "upstream_contract" to (502 to "isn't Kavita"),
            "upstream_not_found" to (502 to "isn't Kavita"),
            "upstream_version" to (502 to "too old"),
            "upstream_key_rejected" to (401 to "didn't accept that Auth Key"),
        )
        val words = failures.map { (code, expected) ->
            val text = kavitaProblem(ApiException(expected.first, code))
            assertTrue(expected.second in text, "$code: $text")
            text
        }
        // Two codes for "not Kavita" share their words; every other failure has its own.
        assertEquals(failures.size - 1, words.toSet().size)
    }
}
