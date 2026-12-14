package wordperch.ui.kit

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class BackLayersTest {
    @Test fun eachBackClosesOnlyTheInnermostOpenLayer() {
        val layers = BackLayers()
        val closed = mutableListOf<String>()
        var page = true
        val sheet = layers.open { closed += "sheet"; true }
        val inside = layers.open { if (page) { page = false; closed += "page"; true } else false }
        assertTrue(layers.back())
        assertEquals(listOf("page"), closed)
        // The page has closed, so it lets the next press through to the sheet.
        assertTrue(layers.back())
        assertEquals(listOf("page", "sheet"), closed)
        inside()
        sheet()
        assertFalse(layers.back())
    }

    @Test fun aHeldLayerTakesThePressWithoutLettingItFallThrough() {
        val layers = BackLayers()
        var screen = 0
        layers.open { screen++; true }
        // An approval under way: the sheet keeps the press and nothing beneath it moves.
        layers.open { true }
        assertTrue(layers.back())
        assertEquals(0, screen)
    }
}
