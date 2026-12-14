package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import wordperch.client.SeriesDetail
import wordperch.client.ShelfBook
import wordperch.ui.screens.library.SeriesVolume
import wordperch.ui.screens.library.readingLine
import wordperch.ui.screens.library.seriesVolumes
import wordperch.ui.screens.library.volumeStatus
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words

/** A series page's volumes and their words (#136), over a synthetic series numbered 1, 2, 2.5 and 4. */
class SeriesVolumesTextTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    private fun book(id: String, number: Double?, status: String = "unread", percent: Int = 0) =
        ShelfBook(id, id, "Stories", number = number, status = status, progressPercent = percent)

    private val books = listOf(book("one", 1.0, "finished"), book("two", 2.0, "reading", 34), book("interlude", 2.5), book("four", 4.0), book("extra", null))

    @Test fun missingVolumesFallBetweenTheBooksByNumber() {
        val volumes = seriesVolumes(books, listOf(6, 3, 5))
        assertEquals(listOf("one", "two", "interlude", "3", "four", "5", "6", "extra"), volumes.map {
            when (it) { is SeriesVolume.Owned -> it.book.id; is SeriesVolume.Missing -> "${it.number}" }
        })
        // A missing number before every book goes first.
        assertEquals(SeriesVolume.Missing(1), seriesVolumes(listOf(book("two", 2.0)), listOf(1)).first())
        assertEquals(books.size, seriesVolumes(books, emptyList()).size)
    }

    @Test fun eachVolumeSaysWhereTheReaderIs() {
        assertEquals(listOf("Read", "Reading · 34%", "Unread"), books.take(3).map(::volumeStatus))
    }

    @Test fun theProgressLineCountsEveryVolumeByItsOwnNumber() {
        val detail = SeriesDetail("s", "The Tide Atlas", books = books, missing = listOf(3, 5))
        assertEquals("Book 2 of 7, 34% into two", readingLine(detail, books[1]))
        assertEquals("Book 2.5 of 7, 0% into interlude", readingLine(detail, books[2]))
    }
}
