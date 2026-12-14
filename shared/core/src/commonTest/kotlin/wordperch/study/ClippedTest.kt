package wordperch.study

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A shortened quote always says so, so a card front never looks complete when it isn't. */
class ClippedTest {
    @Test fun shortTextIsUnchanged() {
        assertEquals("The tide bell rang twice.", "The tide bell rang twice.".clipped(40))
    }

    @Test fun longTextEndsAtAWordWithAnEllipsis() {
        val text = "Wren carried the ledger down to the quay, where the tide had already turned against the boats."
        val short = text.clipped(40)
        assertTrue(short.endsWith("…") && short.length <= 40, short)
        assertTrue(text.startsWith(short.removeSuffix("…")), short)
        assertEquals("Wren carried the ledger down to the…", short)
    }

    @Test fun neverSplitsASurrogatePairOrLeavesTrailingPunctuation() {
        val emoji = "🔔".repeat(30)
        val short = emoji.clipped(21)
        assertTrue(!short.removeSuffix("…").last().isHighSurrogate() && short.removeSuffix("…").length % 2 == 0, short)
        assertEquals("Wait, then…", "Wait, then, she said again and again.".clipped(12))
    }
}
