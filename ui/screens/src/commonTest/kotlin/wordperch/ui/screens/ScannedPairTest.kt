package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** A TV's scanned QR code survives the provider's sign-in, which reloads the page, for ten minutes (#138). */
class ScannedPairTest {
    @Test fun theScannedCodeIsKeptAcrossTheProviderRedirect() = runTest {
        val platform = TestPlatform()
        AppModel(platform, backgroundScope).pairFromLink("Q5P7SQT3", now = 1_000)
        // The page comes back from the provider without the code in its address.
        val back = AppModel(platform, backgroundScope)
        back.pairFromLink(null, now = 1_300)
        assertEquals("Q5P7SQT3", back.pendingPair)
        // Once looked up, it isn't offered again.
        back.pairTaken()
        val again = AppModel(platform, backgroundScope)
        again.pairFromLink(null, now = 1_310)
        assertNull(again.pendingPair)
    }

    @Test fun aStaleOrMalformedCodeIsDropped() = runTest {
        val platform = TestPlatform()
        AppModel(platform, backgroundScope).pairFromLink("Q5P7SQT3", now = 1_000)
        val late = AppModel(platform, backgroundScope)
        late.pairFromLink(null, now = 1_601)
        assertNull(late.pendingPair)
        val odd = AppModel(platform, backgroundScope)
        odd.pairFromLink("<script>", now = 2_000)
        assertNull(odd.pendingPair)
    }
}
