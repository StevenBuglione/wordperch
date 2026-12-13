package wordperch.ui.kit

import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class PullToDismissTest {
    @Test fun shortPullReturnsButACommittedFlickCloses() {
        assertFalse(shouldDismiss(24f, 100f, 640f))
        assertTrue(shouldDismiss(30f, 950f, 640f))
        assertFalse(shouldDismiss(8f, 1650f, 640f))
    }

    @Test fun distanceScalesWithPanelAndReversingCancels() {
        assertTrue(shouldDismiss(52f, 30f, 180f))
        assertFalse(shouldDismiss(52f, 30f, 640f))
        assertTrue(shouldDismiss(110f, 0f, 1100f))
        assertFalse(shouldDismiss(140f, -540f, 640f))
    }
}
