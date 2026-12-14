package wordperch.ui.screens

import kotlinx.coroutines.launch
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import kotlin.test.*
import wordperch.ui.screens.notebook.NotebookShortcut
import wordperch.ui.tokens.Device
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words

/** Each tab keeps its place; tapping the tab already showing returns to its root, then its top (#103). */
class TabStacksTest {
    private val series = Route.Shelf("series", "3", "Dune")
    private val book = Route.Book("12", "Dune")

    @Test fun switchingTabsKeepsEachTabsScreens() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        model.tab("library")
        model.open(series)
        model.open(book)
        model.tab("notebook")
        assertEquals(listOf(Route.Home("notebook")), model.stack.toList())
        model.tab("library")
        assertEquals(listOf(Route.Home("library"), series, book), model.stack.toList())
        // A tab never shown before opens at its root.
        model.tab("search")
        assertEquals(listOf(Route.Home("search")), model.stack.toList())
    }

    @Test fun tappingTheActiveTabReturnsToItsRootThenItsTop() = runTest {
        Words.load(UiLocale("en"))
        val model = AppModel(TestPlatform(), backgroundScope)
        val tops = mutableListOf<String>()
        backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { model.tabTops.collect { tops += it } }
        model.tab("library")
        model.open(series)
        model.open(book)
        model.tab("library")
        assertEquals(listOf(Route.Home("library")), model.stack.toList())
        assertEquals(emptyList(), tops, "The first tap only goes back to the root")
        assertEquals("Library", model.tabAnnouncement)
        model.tab("library")
        assertEquals(listOf("library"), tops)
        assertEquals("Library, top", model.tabAnnouncement)
        assertEquals(listOf(Route.Home("library")), model.stack.toList())
    }

    @Test fun backStaysInTheTabThenGoesHomeAsItWasLeft() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        model.tab("home")
        model.open(book)
        model.tab("library")
        model.open(series)
        assertTrue(model.back())
        assertEquals(listOf(Route.Home("library")), model.stack.toList())
        // Back from another tab's root goes to Home, where the reader left it, and never to a third tab.
        assertTrue(model.back())
        assertEquals(listOf(Route.Home(), book), model.stack.toList())
        assertTrue(model.back())
        assertEquals(listOf(Route.Home()), model.stack.toList())
        assertFalse(model.back())
        // Library kept its root.
        model.tab("library")
        assertEquals(listOf(Route.Home("library")), model.stack.toList())
    }

    @Test fun aPhoneOpensSeriesAndAuthorsAsPagesUnderTheLibrary() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        model.tab("notebook")
        model.tab("series")
        assertEquals(listOf(Route.Home("library"), Route.Shelf("series-list", "", "")), model.stack.toList())
        model.tab("notebook")
        model.tab("library")
        assertEquals(listOf(Route.Home("library"), Route.Shelf("series-list", "", "")), model.stack.toList())
        model.tab("authors")
        assertEquals(listOf(Route.Home("library"), Route.Shelf("author-list", "", "")), model.stack.toList())
        val tablet = AppModel(TestPlatform(device = Device.TABLET), backgroundScope)
        tablet.tab("series")
        assertEquals(listOf(Route.Home("series")), tablet.stack.toList())
    }

    @Test fun signingInOrOpeningALinkStartsEveryTabAfresh() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        model.tab("library")
        model.open(series)
        model.tab("notebook")
        model.reset(Route.Home())
        assertTrue(model.tabStacks.isEmpty())
        model.tab("library")
        assertEquals(listOf(Route.Home("library")), model.stack.toList())
    }

    @Test fun theNotebookShortcutIsClearedAndDetoursAreNotKept() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        model.tab("notebook")
        model.notebookShortcut = NotebookShortcut.Due
        model.tab("library")
        assertNull(model.notebookShortcut)
        // Settings opened from Notes is a detour to another tab's page: Notes comes back at its own screen.
        model.tab("notebook")
        model.open(Route.Home("settings"))
        model.tab("library")
        model.tab("notebook")
        assertEquals(listOf(Route.Home("notebook")), model.stack.toList())
    }

    @Test fun aKeptReaderComesBackAndEachScreenKeepsItsOwnStateKey() = runTest {
        val model = AppModel(TestPlatform(), backgroundScope)
        model.tab("home")
        model.open(book)
        val reader = Route.Reader("12", "Dune")
        model.open(reader)
        val bookKey = model.entryKey(model.stack[1])
        assertNotNull(bookKey)
        model.tab("notebook")
        assertTrue(bookKey in model.liveEntryKeys(), "A kept tab keeps its screens' saved state")
        model.tab("home")
        assertSame(reader, model.route, "The open book is kept, not discarded")
        assertEquals(bookKey, model.entryKey(model.stack[1]))
        model.tab("home")
        assertFalse(bookKey in model.liveEntryKeys(), "Going back to the root lets go of the screens above it")
    }
}
