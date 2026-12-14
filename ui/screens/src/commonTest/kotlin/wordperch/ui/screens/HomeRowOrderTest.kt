package wordperch.ui.screens

import wordperch.client.HomeShelf
import wordperch.ui.screens.library.homeRowOrder
import kotlin.test.Test
import kotlin.test.assertEquals

/** Home's rows in the device's order, with the household edition's themed rows (#99). */
class HomeRowOrderTest {
    private val rows = HomeRow.read(null)
    private val shelves = listOf(
        HomeShelf("series", "Next in your series"),
        HomeShelf("season", "For winter evenings", theme = "winter"),
        HomeShelf("season", "Holiday reads", theme = "holiday", lead = true),
        HomeShelf("season", "Book club", theme = "date-0000abcd"),
    )

    @Test fun aLeadingThemeFollowsContinueReadingAndTheRestKeepTheirPlace() {
        assertEquals(
            listOf("catchup", "also", "shelf:holiday", "upnext", "recent", "shelf:series", "shelf:winter", "shelf:date-0000abcd"),
            homeRowOrder(rows, shelves),
        )
    }

    @Test fun theDevicesOrderAndHiddenRowsStillRule() {
        val arranged = HomeRow.read("season,catchup,-also,upnext,recent,series")
        assertEquals(listOf("shelf:holiday", "shelf:winter", "shelf:date-0000abcd", "catchup", "upnext", "recent", "shelf:series"),
            homeRowOrder(arranged, shelves).take(7))
        // With Seasonal and themed off, no themed row shows, leading or not.
        val off = HomeRow.read("-season")
        assertEquals(listOf("catchup", "also", "upnext", "recent", "shelf:series"), homeRowOrder(off, shelves))
    }

    @Test fun borrowedBooksComeBeforeRecentlyAddedAndCanBeHidden() {
        val lent = listOf(HomeShelf("borrowed", "Borrowed")) + shelves
        assertEquals(listOf("catchup", "also", "shelf:holiday", "upnext", "shelf:borrowed", "recent"), homeRowOrder(rows, lent).take(6))
        assertEquals(false, "shelf:borrowed" in homeRowOrder(HomeRow.read("-borrowed"), lent))
    }
}
