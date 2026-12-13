package wordperch.study

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class VoiceUsageTest {
    @Test fun neverRoundASmallEstimateToFree() {
        assertEquals("0.000001", VoiceUsage.creditEstimate("1"))
        assertEquals("1.001", VoiceUsage.creditEstimate("1001000"))
        assertEquals("1", VoiceUsage.creditEstimate("1000000"))
        assertEquals("9223372036854.775807", VoiceUsage.creditEstimate(Long.MAX_VALUE.toString()))
    }

    @Test fun unavailableAndInvalidAmountsHaveNoDisplayValue() {
        for (input in listOf("", "0", "01", "-1", "+1", " 22", "2.1", "123E6", "unknown", "0123456",
            "9223372036854775808", "０", "١", "3\n", "8".repeat(300))) assertNull(VoiceUsage.creditEstimate(input))
    }
}
