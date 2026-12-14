package wordperch.ui.screens

import wordperch.client.HomeShelf
import wordperch.reader.ReaderShelf
import wordperch.reader.ShelfLibrary
import wordperch.reader.ShelfRules
import wordperch.ui.screens.library.ShelfDraft
import wordperch.ui.screens.library.homeRowOrder
import wordperch.ui.screens.library.hoursOf
import wordperch.ui.screens.library.hoursText
import wordperch.ui.screens.library.rulesSummary
import wordperch.ui.screens.library.shelfMeta
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The words and values of collections and smart shelves (#135): the rule editor, its summaries and Home's rows. */
class ShelvesTextTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    @Test fun theEditorSavesOnlyTheRulesChosenInTheirShownOrder() {
        val draft = ShelfDraft(ReaderShelf.SMART, name = "  Short mysteries ", genres = listOf("Mystery"), formats = setOf("comic", "epub"),
            states = setOf("finished", "unread"), ratings = setOf("unrated", "loved"), addedWithinDays = 30, minHours = "", maxHours = "4,5",
            libraries = setOf("2", "1"))
        assertEquals(ShelfRules(genres = listOf("Mystery"), formats = listOf("epub", "comic"), states = listOf("unread", "finished"),
            ratings = listOf("loved", "unrated"), addedWithinDays = 30, maxHours = 4.5, libraries = listOf("1", "2")), draft.rules())
        val input = draft.input()
        assertEquals("Short mysteries", input.name)
        assertNull(input.description)
        assertTrue(input.valid)
        // A collection has no rules, and is never shared as a smart shelf.
        val collection = ShelfDraft(ReaderShelf.COLLECTION, name = "Summer", shared = true)
        assertNull(collection.rules())
        assertEquals("manual", collection.input().sort)
        assertTrue(collection.input().shared && collection.input().valid)
        assertEquals(false, ShelfDraft(ReaderShelf.SMART, name = "x", shared = true).input().shared)
    }

    @Test fun theEditorSaysWhatStopsAShelfBeingSaved() {
        assertEquals("Give it a name.", ShelfDraft(ReaderShelf.COLLECTION).problem())
        assertEquals("Write a length in hours, such as 2 or 1.5.", ShelfDraft(ReaderShelf.SMART, name = "a", minHours = "two").problem())
        assertEquals("The shortest length is longer than the longest.", ShelfDraft(ReaderShelf.SMART, name = "a", minHours = "5", maxHours = "2").problem())
        assertNull(ShelfDraft(ReaderShelf.SMART, name = "a", minHours = "1.5", maxHours = "2").problem())
        assertEquals(1.5, hoursOf(" 1,5 "))
        assertNull(hoursOf(""))
        assertNull(hoursOf("-1"))
        assertEquals("2", hoursText(2.0))
        assertEquals("1.5", hoursText(1.5))
    }

    @Test fun aSavedShelfOpensInTheEditorAsItWasSaved() {
        val shelf = ReaderShelf("shelf-aaaaaaaa", ReaderShelf.SMART, "Quick reads", "Under two hours",
            ShelfRules(states = listOf("unread"), maxHours = 2.0, authors = listOf("7")), sort = "title", home = true)
        val draft = ShelfDraft.of(shelf)
        assertEquals("2", draft.maxHours)
        assertEquals(setOf("unread"), draft.states)
        assertEquals(shelf.rules, draft.rules())
        assertEquals("Under two hours", draft.input().description)
    }

    @Test fun rulesReadAsOneLine() = runTest {
        val libraries = listOf(ShelfLibrary("1", "Books"), ShelfLibrary("2", "Comics"))
        assertEquals("Every book", rulesSummary(ShelfRules()))
        assertEquals("Mystery or Fantasy · 2 authors · EPUB · Not started · Loved it · Last month · Under 4 hours · Comics",
            rulesSummary(ShelfRules(genres = listOf("Mystery", "Fantasy"), authors = listOf("1", "2"), formats = listOf("epub"), states = listOf("unread"),
                ratings = listOf("loved"), addedWithinDays = 30, maxHours = 4.0, libraries = listOf("2")), libraries))
        assertEquals("Added in the last 45 days · 1 to 3 hours", rulesSummary(ShelfRules(addedWithinDays = 45, minHours = 1.0, maxHours = 3.0)))
        assertEquals("3 books · Shared by Sam", shelfMeta(ReaderShelf("s", "collection", "Family", books = 3, mine = false, owner = "Sam", shared = true)))
        assertEquals("1 book · Shared with your household", shelfMeta(ReaderShelf("s", "collection", "Mine", books = 1, shared = true)))
        assertEquals("Smart shelf · Over 10 hours", shelfMeta(ReaderShelf("s", "smart", "Long", rules = ShelfRules(minHours = 10.0))))
    }

    @Test fun theReadersShelvesFollowUpNextOnHome() {
        val shelves = listOf(HomeShelf("series", "Next in your series"))
        assertEquals(listOf("catchup", "also", "upnext", "mine:a", "mine:b", "recent", "shelf:series"),
            homeRowOrder(HomeRow.read(null), shelves, listOf("a", "b")))
        // With Up next hidden they come before Recently added, and with both hidden, last.
        assertEquals(listOf("catchup", "also", "mine:a", "recent", "shelf:series"), homeRowOrder(HomeRow.read("-upnext"), shelves, listOf("a")))
        assertEquals(listOf("catchup", "also", "shelf:series", "mine:a"), homeRowOrder(HomeRow.read("-upnext,-recent"), shelves, listOf("a")))
        // None put on Home leaves Home as it was.
        assertEquals(homeRowOrder(HomeRow.read(null), shelves), homeRowOrder(HomeRow.read(null), shelves, emptyList()))
    }
}
