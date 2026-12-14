package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import kotlin.test.*

class SheetBackTest {
    /** A sheet opened over the reader closes before a minimised Ask, the screen's own step or the route (#74). */
    @Test fun backClosesTheOpenSheetBeforeAnythingUnderIt() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        model.open(Route.Reader("75", "Dune"))
        model.askPane = AppModel.AskPane("75", "Dune", null)
        var screenStep = 0
        model.backStep = { screenStep++; true }
        var sheet = true
        val close = model.layers.open { if (sheet) { sheet = false; true } else false }
        assertTrue(model.back())
        assertFalse(sheet)
        assertNotNull(model.askPane)
        assertEquals(0, screenStep)
        close()
        assertTrue(model.back())
        assertNull(model.askPane)
        assertTrue(model.route is Route.Reader)
    }
}
