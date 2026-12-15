package wordperch.ui.catalog.preview

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class DiscoveryTest {
    @Test fun onlyReadingChangesTheHeroAndEachBookRetainsItsOwnPlace() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(HOME)
        val j = c.journey
        j.beat = 5
        setContent { Review(c,Viewport.PHONE,false,true) }
        fun tap(label: String) = onNodeWithContentDescription(label).performClick()
        onNodeWithContentDescription("Next book").assertDoesNotExist()
        onNodeWithContentDescription("Open " + BOOK).assertIsDisplayed()
        onNodeWithText("Continue Reading").assertIsDisplayed()
        tap(titles[1])
        tap("Save")
        tap("Back")
        onNodeWithContentDescription("Open " + BOOK).assertIsDisplayed()
        tap("Resume")
        runOnIdle { assertEquals(0,j.book); assertEquals(5,j.beat); assertEquals(7,j.chapter) }
        tap("Back")
        tap(titles[3])
        tap("Resume")
        runOnIdle { assertEquals(3,j.book); assertEquals(0,j.beat); assertEquals(1,j.chapter) }
        tap("Back")
        onNodeWithContentDescription("Open " + titles[3]).assertIsDisplayed()
        runOnIdle { assertEquals(listOf(0,1,northLine[2]), j.alsoReading) }
        tap(BOOK)
        tap("Resume")
        runOnIdle { assertEquals(5,j.beat); assertEquals(7,j.chapter); assertFalse(j.playing) }
    }

    @Test fun firstReadStartsWithOnlyCoversAndNoInventedHistory() = runDesktopComposeUiTest(360,800) {
        val c = sampleAt(FRESH)
        setContent { Review(c,Viewport.SMALL,false,true) }
        onNodeWithContentDescription("Resume").assertDoesNotExist()
        onNodeWithText("Continue Reading").assertDoesNotExist()
        titles.forEach { onNodeWithContentDescription(it).assertExists() }
        onNodeWithContentDescription(titles.last()).performScrollTo().performClick()
        onNodeWithText(titles.last()).assertIsDisplayed()
        onNodeWithContentDescription("Read").performClick()
        onNodeWithContentDescription("Back").performClick()
        onNodeWithContentDescription("Open " + titles.last()).assertIsDisplayed()
        onNodeWithText("Continue Reading").assertDoesNotExist()
        onNodeWithContentDescription("Resume").assertIsDisplayed()
    }

    @Test fun bookDetailsSeparateSourcesAndChapterSelectionFromResume() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(HOME)
        setContent { Review(c,Viewport.PHONE,false,true) }
        fun tap(label: String) = onNodeWithContentDescription(label).performScrollTo().performClick()
        onNodeWithContentDescription("Details").performClick()
        onNodeWithText(sampleBooks[0].summary).assertIsDisplayed()
        onNodeWithContentDescription("Relationships").assertDoesNotExist()
        tap("Discover")
        tap("Chapter 2")
        onNodeWithText(moments[0].passage).assertExists()
        runOnIdle { c.study.close(); assertEquals(7,c.journey.chapter) }
        tap("Chapters")
        onNodeWithContentDescription("Selected cover").assertDoesNotExist()
        tap(chapters[1])
        runOnIdle {
            assertEquals(PAGE,c.journey.current)
            assertEquals(2,c.journey.chapter)
            assertFalse(c.journey.playing)
        }
    }

    @Test fun browsingAndSortingNeverMoveTheReadingPosition() = runDesktopComposeUiTest(1194,834) {
        val c = sampleAt(LIBRARY)
        setContent { Review(c, Viewport.TABLET, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).performClick()
        tap("Sort by Recent")
        onNodeWithContentDescription("A Silver Key").assertIsDisplayed()
        tap("Sort by Title")
        tap("Library options")
        onNodeWithContentDescription("Audiobooks").assertIsDisplayed()
        onRoot().performKeyInput { pressKey(Key.Escape) }
        onNodeWithContentDescription("Library options").assertIsDisplayed()
        tap("Home")
        onNodeWithContentDescription("Open " + BOOK).assertIsDisplayed()
        onAllNodesWithContentDescription(BOOK).assertCountEquals(1)
        runOnIdle { assertEquals(0, c.journey.lastRead) }
    }

    @Test fun webShelvesStackAndArrowsMoveOnlyTheChosenRow() = runDesktopComposeUiTest(1440,900) {
        val c = sampleAt(HOME)
        setContent { Review(c, Viewport.WEB, false, true) }
        val right = onNodeWithContentDescription("Scroll Recently added right")
        val left = onNodeWithContentDescription("Scroll Recently added left")
        onNodeWithContentDescription("Scroll Continue Reading right").assertDoesNotExist()
        assertTrue(onNodeWithText("Recently added").getUnclippedBoundsInRoot().top >
            onNodeWithContentDescription(titles[1]).getUnclippedBoundsInRoot().bottom)
        left.assertIsNotEnabled()
        right.performScrollTo().performClick()
        right.assertIsNotEnabled()
        left.assertIsEnabled()
        runOnIdle {
            assertTrue(c.journey.shelfScroll("Recently added").value > 0)
            assertEquals(0, c.journey.shelfScroll("Continue Reading").value)
        }
        left.performClick()
        left.assertIsNotEnabled()
        runOnIdle { assertEquals(0, c.journey.shelfScroll("Recently added").value) }
    }

    @Test fun tvTabsAndMenuReturnFocusToTheRightControl() = runDesktopComposeUiTest(1920,1080) {
        val c = sampleAt(HOME)
        setContent { Review(c,Viewport.TV,false,true) }
        fun press(key: Key) = onRoot().performKeyInput { pressKey(key) }
        fun focused(name: String) = onNode(hasContentDescription(name) and isFocused()).assertIsDisplayed()
        focused("Resume")
        press(Key.DirectionUp)
        focused("Home")
        press(Key.DirectionDown)
        focused("Resume")
        press(Key.DirectionDown)
        focused(titles[1])
        press(Key.DirectionUp)
        focused("Resume")
        press(Key.DirectionUp)
        repeat(5) { press(Key.DirectionRight) }
        focused("Profile")
        press(Key.Enter)
        focused("Switch profile")
        press(Key.Escape)
        focused("Profile")
    }

    @Test fun profileMenuSeparatesReadersAndAdmins() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(HOME)
        setContent { Review(c,Viewport.PHONE,false,true) }
        fun press(label: String) = onNodeWithContentDescription(label).performClick()
        press("Profile")
        press("Settings")
        press("Admin")
        onNodeWithText("Reading server").assertIsDisplayed()
        press("Back")
        press("Back")
        press("Profile")
        press("Switch profile")
        press("Robin")
        press("Settings")
        onNodeWithText("Reader").assertIsDisplayed()
        onNodeWithContentDescription("Admin").assertDoesNotExist()
        runOnIdle {
            c.visit(ADMIN)
            assertEquals(SETTINGS,c.journey.current)
        }
    }

    @Test fun bookExplorerCanOpenFamilyEvidenceAndReuseAnAnswer() = runDesktopComposeUiTest(834,1194) {
        val c = sampleAt(LIBRARY)
        setContent { Review(c,Viewport.PAD,false,true) }
        fun press(label: String) = onNodeWithContentDescription(label).performClick()
        press("Library options")
        press("Book explorer")
        press("Mara")
        press("Relationships")
        press("Family")
        onNodeWithText("Mara & Elin").assertIsDisplayed()
        press("Read Chapter 2 passage")
        onNodeWithText(moments[0].passage).assertIsDisplayed()
        press("Return")
        press("Open Elin")
        repeat(2) {
            press("Ask")
            press("Back to Elin")
        }
        runOnIdle { assertEquals(listOf(2),c.study.insights.toList()) }
        press("Browse all")
        press("Objects")
        press("Gate key")
        press("Close explorer")
        runOnIdle { assertFalse(c.study.active);assertEquals(LIBRARY,c.journey.current) }
    }

    @Test fun scrollingLeavesTheTabletTabsInReach() = runDesktopComposeUiTest(1194,834) {
        val c = sampleAt(HOME)
        setContent { Review(c,Viewport.TABLET,false,true) }
        val home = onNodeWithContentDescription("Home")
        val before = home.getUnclippedBoundsInRoot().top
        onNodeWithContentDescription("Edit Home").performScrollTo().performClick()
        onNodeWithContentDescription("Next selection").performClick()
        onNodeWithContentDescription("See Home").performClick()
        onNodeWithText("Worlds after dark").assertIsDisplayed()
        onNodeWithContentDescription("See all").performScrollTo()
        assertEquals(before,home.getUnclippedBoundsInRoot().top)
        home.performClick()
        onNodeWithContentDescription("Resume").assertIsDisplayed()
    }

    @Test fun pickingAnEpisodeDoesNotAutoPlay() = runDesktopComposeUiTest(360,800) {
        val c = sampleAt(PODCAST)
        setContent { Review(c,Viewport.SMALL,false,true) }
        onNodeWithContentDescription("Play").performClick()
        runOnIdle { assertTrue(c.journey.listening) }
        onNodeWithContentDescription("Episodes").performClick()
        onNodeWithContentDescription("B sides").performScrollTo().performClick()
        runOnIdle { assertEquals(1,c.journey.episode); assertFalse(c.journey.listening) }
    }

    @Test fun rearrangingBlocksPreservesTheirStateAndRelatedPerson() = runDesktopComposeUiTest(1440,900) {
        val c = sampleAt(OUTLINE)
        setContent { Review(c,Viewport.WEB,false,true) }
        onNodeWithContentDescription("Check Checklist 2").performClick()
        onNodeWithContentDescription("Move up Checklist 2").performClick()
        onNodeWithContentDescription("Uncheck Checklist 1").assertExists()
        onNodeWithContentDescription("Mara’s biography").performClick()
        onNodeWithContentDescription("Close explorer").performClick()
        runOnIdle { assertTrue(c.journey.blocks.first().checked) }
    }

    @Test fun removingOneChatSourceKeepsTheRestAndTheDraft() = runDesktopComposeUiTest(1194,834) {
        val c = sampleAt(COMPOSE)
        c.draft = "Why did she wait?"
        setContent { Review(c,Viewport.TABLET,false,true) }
        onNodeWithContentDescription("Add to chat").performScrollTo().performClick()
        onNodeWithContentDescription("Remove Note · Trust").performClick()
        runOnIdle {
            assertEquals("Chapter 7 · Selection",c.context)
            assertEquals("Why did she wait?",c.draft)
        }
    }

    @Test fun tvChatStartsAtTheBookWithoutProjectingHistory() = runDesktopComposeUiTest(1920,1080) {
        val c = sampleAt(CHATS)
        setContent { Review(c,Viewport.TV,false,true) }
        onNodeWithContentDescription("Ask with phone").assertIsFocused()
        onNodeWithText(c.journey.history.first()).assertDoesNotExist()
        onNodeWithContentDescription("Open private history").performClick()
        onNodeWithText("Continue on your phone").assertIsDisplayed()
        onNodeWithText(c.journey.history.first()).assertDoesNotExist()
    }

    @Test fun phoneLandscapeKeepsTheMainTabsReachable() = runDesktopComposeUiTest(874,402) {
        val c=sampleAt(HOME)
        setContent { Review(c,Viewport.LANDSCAPE,false,true) }
        onNodeWithContentDescription("Library").performClick()
        onNodeWithContentDescription("Notebook").performClick()
        onNodeWithContentDescription("Chats").performClick()
        onNodeWithContentDescription("Home").performClick()
        onNodeWithContentDescription("Resume").assertIsDisplayed()
    }
}
