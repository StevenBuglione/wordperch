package wordperch.server

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import wordperch.server.library.matching.BookMatching
import wordperch.server.library.matching.BookMatching.Confidence
import wordperch.server.library.matching.BookMatching.Entry

/** Which catalog entries are suggested as the same book (#137). All titles, writers and ISBNs are synthetic. */
class BookMatchingTest {
    @Test
    fun isbnsAreCheckedAndWrittenOneWay() {
        assertEquals("9780306406157", BookMatching.isbn13("978-0-306-40615-7"))
        assertEquals("9780306406157", BookMatching.isbn13("0-306-40615-2"))
        assertEquals("9780804429573", BookMatching.isbn13("0 8044 2957 x"), "an X check digit, in either case")
        assertNull(BookMatching.isbn13("978-0-306-40615-8"), "a wrong check digit decides nothing")
        assertNull(BookMatching.isbn13("0-306-40615-3"))
        assertNull(BookMatching.isbn13("12345"))
        assertNull(BookMatching.isbn13(null))
    }

    @Test
    fun titlesSetSpellingAside() {
        assertEquals(BookMatching.titleKey("Mara's Key"), BookMatching.titleKey("MARAS KEY"))
        assertEquals(BookMatching.titleKey("The Lantern Keeper"), BookMatching.titleKey("Lantern Keeper (EPUB)"))
        assertEquals(BookMatching.titleKey("Café by the Harbour"), BookMatching.titleKey("Cafe by the Harbour"))
        assertEquals(BookMatching.titleKey("Salt & Iron"), BookMatching.titleKey("Salt and Iron"))
        assert(BookMatching.titleKey("River Book 2") != BookMatching.titleKey("River Book 3")) { "series numbers stay" }
        assertEquals(setOf("guin"), BookMatching.familyNames(listOf("Ursula K. Le Guin", "Le Guin, Ursula")))
    }

    @Test
    fun pairsAreRankedAndSettledOnesStayAway() {
        val entries = listOf(
            Entry("w1", "Mara's Key", "978-0-306-40615-7", listOf("Ada Lowell")),
            Entry("w2", "Maras Key: A Novel", "0306406152", listOf("A. Lowell")),
            Entry("w3", "The Lantern Keeper", null, listOf("Robin Hale")),
            Entry("w4", "Lantern Keeper (PDF)", null, listOf("Robin Hale")),
            Entry("w5", "Lantern Keeper", null, emptyList()),
            Entry("w6", "Lantern Keeper", null, listOf("Someone Else")),
            // Two copies of one work are one book already.
            Entry("w7", "Quiet Harbour", "9780306406157", emptyList()),
            Entry("w7", "Quiet Harbour", "9780306406157", emptyList()),
        )
        val pairs = BookMatching.pairs(entries)
        assertEquals(Confidence.ISBN, pairs.first { it.a == "w1" && it.b == "w2" }.confidence)
        assertEquals(Confidence.TITLE_AND_AUTHOR, pairs.first { it.a == "w3" && it.b == "w4" }.confidence)
        assertEquals(Confidence.TITLE, pairs.first { it.a == "w3" && it.b == "w5" }.confidence)
        assert(pairs.none { it.a == "w3" && it.b == "w6" }) { "different writers under one title are different books" }
        assert(pairs.none { it.a == it.b }) { "a work never pairs with itself" }
        assertEquals(pairs.sortedBy { it.confidence }, pairs, "strongest first")
        val settled = BookMatching.pairs(entries, settled = setOf("w1" to "w2"))
        assert(settled.none { it.a == "w1" && it.b == "w2" }) { "a settled pair is never suggested again" }
    }
}
