package wordperch.reader

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** Which volumes a series lacks, and how that's said (#136). */
class SeriesVolumesTest {
    @Test fun gapsInWholeNumbersAreMissingAndFractionsImplyNothing() {
        assertEquals(listOf(3), SeriesVolumes.missing(listOf(1.0, 2.0, 2.5, 4.0)))
        assertEquals(listOf(3, 5, 6), SeriesVolumes.missing(listOf(4.0, 1.0, 2.5, 2.0), expected = 6))
        // A count below the highest volume owned changes nothing.
        assertEquals(listOf(3), SeriesVolumes.missing(listOf(1.0, 2.0, 4.0), expected = 2))
        // Volumes before the first owned are missing too; a prologue numbered 0 is never asked for.
        assertEquals(listOf(1, 2), SeriesVolumes.missing(listOf(0.0, 3.0)))
        assertEquals(emptyList(), SeriesVolumes.missing(listOf(1.0, 2.0, 3.0)))
        assertEquals(emptyList(), SeriesVolumes.missing(listOf(0.5)))
    }

    @Test fun numberingThatIsntARunOfVolumesAddsNothing() {
        assertEquals(emptyList(), SeriesVolumes.missing(listOf(2019.0, 2021.0)), "years")
        assertEquals(emptyList(), SeriesVolumes.missing(listOf(1.0, 150.0)), "more than 100 gaps")
        assertEquals(emptyList(), SeriesVolumes.missing(listOf(null, null), expected = 4), "no numbers at all")
        assertEquals(emptyList(), SeriesVolumes.missing(emptyList(), expected = 4))
        assertEquals(listOf(2), SeriesVolumes.missing(listOf(1.0, 3.0), expected = 5000), "an impossible count is ignored")
    }

    @Test fun readingOnSkipsTheMissingVolumesBetween() {
        val missing = SeriesVolumes.missing(listOf(1.0, 2.0, 2.5, 5.0, 9.0))
        assertEquals(listOf(3, 4), SeriesVolumes.skipped(2.5, 5.0, missing))
        assertEquals(emptyList(), SeriesVolumes.skipped(2.0, 2.5, missing))
        assertEquals(emptyList(), SeriesVolumes.skipped(null, 5.0, missing))
        assertEquals(emptyList(), SeriesVolumes.skipped(5.0, 2.0, missing))
    }

    @Test fun whatsSkippedIsSaidPlainly() {
        assertEquals("Book 4 isn't in your library", SeriesVolumes.skippedText(listOf(4)))
        assertEquals("Issues 4 and 5 aren't in your library", SeriesVolumes.skippedText(listOf(5, 4), "Issue"))
        assertEquals("Books 4 to 7 aren't in your library", SeriesVolumes.skippedText(listOf(4, 5, 6, 7)))
        assertEquals("Books 2, 4 and 6 aren't in your library", SeriesVolumes.skippedText(listOf(2, 4, 6)))
        assertNull(SeriesVolumes.skippedText(emptyList()))
    }

    @Test fun theHeaderCountsOwnedAndRead() {
        assertEquals("7 of 9 owned · 5 read", SeriesVolumes.summary(7, 2, 5))
        assertEquals("9 books · 5 read", SeriesVolumes.summary(9, 0, 5))
        assertEquals("1 book", SeriesVolumes.summary(1, 0, 0))
        assertEquals("2 of 5 owned", SeriesVolumes.summary(2, 3, 0))
    }
}
