package wordperch.server

import wordperch.server.library.nearestSpelling
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class SearchSpellingTest {
    private val names = listOf("Dune", "Frank Herbert", "The Lantern Keeper", "The Lantern Books", "Small Hours", "June Okafor")

    @Test fun offersTheNearestNameOrWord() {
        assertEquals("Dune", nearestSpelling("Dnue", names))
        assertEquals("Frank Herbert", nearestSpelling("frank herbet", names))
        assertEquals("Lantern", nearestSpelling("lantren", names))
        assertEquals("Okafor", nearestSpelling("okafro", names))
    }

    @Test fun staysQuietWhenNothingIsClose() {
        assertNull(nearestSpelling("zebra", names))
        assertNull(nearestSpelling("du", names))
        // An exact word isn't a misspelling.
        assertNull(nearestSpelling("hours", listOf()))
    }
}
