package wordperch.ui.screens.notebook

import wordperch.client.Highlight
import wordperch.client.HighlightBook
import wordperch.client.HighlightPage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** The Highlights view's rules (#143): its filter, its pages, and how a highlight reads. */
class HighlightsDataTest {
    private fun h(id: String, book: String = "b1", note: String = "", chapter: Int? = 3, at: Long = 86_400L * 20_000) =
        Highlight(id, book, "Book $book", chapter, "c.xhtml#1", "Quote $id", note, emptyList(), at, at)

    @Test fun theFilterLooksBackFromNowAndTrimsTheSearch() {
        val now = 1_000_000L
        assertEquals(wordperch.client.HighlightFilter("tide", "b1", "maps", now - 7 * 86_400L),
            highlightFilter("  tide ", "b1", "maps", HighlightWhen.WEEK, now))
        assertNull(highlightFilter("", null, null, HighlightWhen.ANY, now).from)
        assertEquals(now - 365 * 86_400L, HighlightWhen.YEAR.from(now))
    }

    @Test fun laterPagesFollowWithoutRepeatsAndKeepTheFirstPagesFacets() {
        val first = HighlightList.first(HighlightPage(listOf(h("1"), h("2")), next = "c", total = 3,
            books = listOf(HighlightBook("b1", "Book b1", 3)), tags = listOf("maps")))
        val all = first.plus(HighlightPage(listOf(h("2"), h("3")), next = null, total = 3))
        assertEquals(listOf("1", "2", "3"), all.highlights.map { it.id })
        assertNull(all.next)
        assertEquals(listOf("maps"), all.tags)
        assertEquals(1, all.books.size)
    }

    @Test fun aHighlightsNoteShowsWithoutItsTags() {
        assertEquals("Good line for the essay.", withoutTags("Good line for the essay. #maps #essay"))
        assertEquals("", withoutTags("#maps"))
        assertEquals("First thought.\n\nSecond, about R&#38;D.", withoutTags("First thought. #a\n\n\n#b\nSecond, about R&#38;D."))
    }
}
