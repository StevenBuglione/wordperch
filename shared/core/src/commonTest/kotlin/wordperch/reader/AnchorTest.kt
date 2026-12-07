package wordperch.reader

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AnchorTest {
    @Test
    fun validatesUtf16RangesAndPointLocations() {
        val text = "A📖 red bird"
        assertEquals("red", anchorQuote(text, 4.0, 7.0))
        assertEquals("📖", anchorQuote(text, 1.0, 3.0))
        assertEquals("", anchorQuote(text, 4.0, 4.0))
        assertTrue(validOffsets(text, text.length, text.length))
        for ((start, end) in listOf(
            1.0 to 2.0, 2.0 to 3.0, 3.5 to 4.0, -1.0 to 0.0,
            10.0 to 4.0, 12.0 to 13.0, Double.NaN to 4.0, 0.0 to Double.POSITIVE_INFINITY
        )) {
            assertNull(anchorQuote(text, start, end), "Invalid offset pair [$start, $end)")
        }
    }
}
