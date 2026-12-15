package wordperch.ui.catalog.preview

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class DesignReviewTest {
    @Test fun allExamplesHaveReachableEntryPointsAndAdminRoutesRespectTheRole() {
        Place.entries.forEach { p ->
            val c = sampleAt(p)
            when {
                p.shelf == Shelf.LIVE -> assertEquals(p,c.lab.page)
                p == PROFILE -> assertTrue(c.journey.profileOpen)
                p == FRESH -> {
                    assertEquals(HOME, c.journey.current)
                    assertNull(c.journey.lastRead)
                }
                else -> assertEquals(p,c.journey.current)
            }
            if (p.adminOnly) {
                assertTrue(p.privateOnTv(),p.name)
                val reader = sampleAt(SETTINGS)
                reader.journey.choose("reader",1)
                reader.visit(p)
                reader.journey.selectSection(p)
                assertEquals(SETTINGS,reader.journey.current)
                assertEquals(ADMIN,reader.journey.adminPage)
            }
        }
    }

    @Test fun compactTabletModelMenuHasHeightAndAcceptsAChoice() = runDesktopComposeUiTest(1024,600) {
        val c = Conversation(Scene.MODELS).startScene(Viewport.MINI,Scene.MODELS)
        setContent { Review(c,Viewport.MINI,false,true) }
        onNodeWithContentDescription("Opus 5.5").assertIsDisplayed().performClick()
        runOnIdle { assertEquals(1,c.model);assertNull(c.panel) }
    }

    @Test fun aTabletCanKeepItsSelectionWhenRotatedAndResized() = runDesktopComposeUiTest(1366,1280) {
        val c = sampleAt(SETTINGS)
        val screen = mutableStateOf(Viewport.TABLET)
        setContent {
            val frame=screen.value
            Box(Modifier.size(frame.w.dp,frame.h.dp)) { Review(c,frame,false,true) }
        }
        onNodeWithContentDescription("Reading").assertIsDisplayed()
        onNodeWithContentDescription("Text size").performClick()
        onNodeWithContentDescription("Intelligence").performClick()
        for (v in reviewFrames("pad,tablet,android,slate,mini,large")) {
            runOnIdle { screen.value=v }
            onNodeWithContentDescription("AI accounts").assertIsDisplayed()
        }
        onNodeWithContentDescription("Reading").performClick()
        onNodeWithText("Large").assertIsDisplayed()
    }

    @Test fun adminCanCancelAndUndoWithoutLeavingThePage() = runDesktopComposeUiTest(1194,834) {
        val c=sampleAt(ADMIN)
        setContent { Review(c,Viewport.TABLET,false,true) }
        fun tap(label:String) = onNodeWithContentDescription(label).performScrollTo().performClick()
        tap("Reader access")
        tap("Suspend access")
        onNodeWithContentDescription("Back").assertIsDisplayed().performClick()
        runOnIdle { assertEquals(READERS,c.journey.current); assertNull(c.journey.confirmation) }
        tap("Suspend access")
        tap("Confirm")
        tap("Access suspended")
        runOnIdle { assertFalse(c.journey.enabled("done:Suspend access")) }
    }

    @Test fun laterRelationshipProofReturnsToTheSameBond() = runDesktopComposeUiTest(402,874) {
        val c = Conversation(Scene.BOND)
        setContent { Review(c,Viewport.PHONE,false,true) }
        fun tap(label:String) = onNodeWithContentDescription(label).performScrollTo().performClick()
        tap("Family")
        tap("Chapter 7")
        tap("Read Chapter 7 passage")
        tap("Return")
        onNodeWithText(bondFor(true).later).assertIsDisplayed()
        tap("How does Elin guide Mara?")
        runOnIdle { assertTrue(c.lab.frame.family); c.back() }
        onNodeWithText(bondFor(true).later).assertIsDisplayed()
    }

    @Test fun nestedApprovalCannotChangeAnotherSection() {
        val j=sampleAt(KEYS).journey
        j.confirmation="Revoke key"
        j.selectSection(READERS)
        assertNull(j.confirmation)
        assertEquals(READERS,j.current)
        j.back()
        assertEquals(ADMIN,j.current)
        assertFalse(j.enabled("done:Revoke key"))
    }
}
