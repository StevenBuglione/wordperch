package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.client.DisplayDevice
import wordperch.client.ReaderPermissions
import wordperch.client.ReaderProfile
import wordperch.ui.tokens.Device
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** What the owner turned off for a reader is out of sight, and a shortcut that reaches Ask anyway says why. */
class ReaderPermissionsTest {
    private val off = ReaderPermissions(download = false, upload = false, metadata = false, intelligence = false)

    @Test fun everythingIsOnUntilTheServerSaysOtherwise() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        assertTrue(model.canAsk)
        assertEquals(ReaderPermissions(), model.permissions)
        model.signedIn(ReaderProfile("reader", "Reader", "reader"))
        assertTrue(model.canAsk)
        model.ask("What happened?", "book", "Book")
        assertEquals(Route.Ask("book", "Book", "What happened?"), model.route)
    }

    @Test fun aReaderWithIntelligenceOffIsToldInsteadOfOpeningAsk() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        model.signedIn(ReaderProfile("reader", "Reader", "reader", off))
        assertFalse(model.canAsk)
        assertFalse(model.permissions.download)
        assertFalse(model.permissions.upload)
        model.ask("What happened?", "book", "Book")
        assertEquals(Route.Home(), model.route)
        assertEquals(INTELLIGENCE_OFF, model.notice)
        model.notice = null
        model.voice()
        assertEquals(Route.Home(), model.route)
        assertEquals(INTELLIGENCE_OFF, model.notice)
        assertNull(model.askPane)
    }

    @Test fun aTvFollowsTheLimitsOfTheReaderWhoPairedIt() = runTest {
        val tv = AppModel(TestPlatform(device = Device.TV), backgroundScope)
        tv.paired(DisplayDevice("tv", "Living room", 2_000_000_000, off))
        assertFalse(tv.canAsk)
        tv.ask(bookId = "book", title = "Book")
        assertEquals(Route.Home(), tv.route)
        assertEquals(INTELLIGENCE_OFF, tv.notice)

        val open = AppModel(TestPlatform(device = Device.TV), backgroundScope)
        open.paired(DisplayDevice("tv", "Living room", 2_000_000_000))
        assertTrue(open.canAsk, "a TV whose server sent no limits keeps everything")
    }
}
