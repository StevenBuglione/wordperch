package wordperch.ui.catalog.preview

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import kotlin.test.*
import wordperch.ui.catalog.ReviewFrame
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class BrainstormTest {
    @Test fun tourVisitsBothExamplesAndNeverStartsPlayback() {
        val c=sampleAt(IDEAS)
        val b=c.lab
        demoTurns.forEachIndexed { i,beat ->
            b.playTurn(i)
            assertEquals(beat.page,b.page)
            assertFalse(b.voiceRunning)
            assertFalse(c.journey.playing)
        }
        assertEquals(5,b.frame.loss)
        assertTrue(b.draft.text.contains("5%"))
        b.playTurn(demoTurns.size)
        assertFalse(b.touring)
        assertTrue(b.saved.isEmpty())
    }

    @Test fun savedVersionKeepsItsInputsAndDraftAfterClosing() {
        val b=sampleAt(SIMULATE).lab
        assertEquals(53,b.frame.subscribers(6))
        assertEquals(636,b.frame.revenue)
        b.ask("What if churn drops to 5%?")
        assertEquals(74,b.frame.subscribers(6))
        b.go(MANUSCRIPT)
        b.draft.setTextAndPlaceCursorAtEnd("My plan")
        b.proposeSave()
        assertTrue(b.saved.isEmpty())
        b.save()
        b.draft.setTextAndPlaceCursorAtEnd("Another plan")
        b.close()
        b.start(DISCOVERIES,BOOK,PASSAGE)
        b.reopen(b.saved.single())
        assertEquals("My plan",b.draft.text.toString())
        b.back()
        assertEquals(5,b.frame.loss)
        b.back()
        assertEquals(10,b.frame.loss)
    }

    @Test fun branchingAndCitationsDoNotChangeReadingPosition() {
        val c=sampleAt(FOCUS)
        c.journey.playing=true
        c.journey.beat=4
        c.brainstorm()
        assertFalse(c.journey.playing)
        c.lab.ask("Who is her mother?")
        c.lab.ask("Show a timeline")
        c.lab.ask("What if he had left?")
        assertEquals(FORK,c.lab.page)
        c.lab.ask("Show the source")
        assertEquals(1,c.lab.frame.proof)
        c.back()
        assertEquals(FORK,c.lab.page)
        c.lab.ask("Look up the local tide tables")
        assertEquals(RESEARCH,c.lab.page)
        c.back()
        assertEquals(FORK,c.lab.page)
        c.lab.close()
        assertEquals(FOCUS,c.journey.current)
        assertEquals(4,c.journey.beat)
        assertFalse(c.journey.playing)
    }

    @Test fun liveExplorationKeepsTheSameTurnAcrossFrames() = runDesktopComposeUiTest(1194,834) {
        val c=sampleAt(IDEAS)
        val wide=mutableStateOf(false)
        setContent {
            if (wide.value) Review(c,Viewport.TABLET,false,true)
            else Box(Modifier.size(360.dp,800.dp)) { Review(c,Viewport.SMALL,false,true) }
        }
        fun press(label: String) = onNodeWithContentDescription(label).performScrollTo().performClick()
        press("Her mother")
        press("Timeline")
        runOnIdle { wide.value=true }
        press(moments[0].title)
        onNodeWithText(moments[0].passage).assertIsDisplayed()
        press("Return")
        press("What if?")
        runOnIdle { assertEquals(FORK,c.lab.page) }
        press("Compare books")
        runOnIdle { assertEquals(CONTRAST, c.lab.page) }
        press("Look it up")
        press("Preview one search")
        runOnIdle { assertEquals(FINDINGS,c.lab.page) }
    }

    @Test fun tvHandsOffDraftWithoutDisplayingIt() = runDesktopComposeUiTest(1920,1080) {
        val c=sampleAt(MANUSCRIPT)
        c.lab.draft.setTextAndPlaceCursorAtEnd("Private draft")
        setContent { Review(c,Viewport.TV,false,true) }
        onNodeWithContentDescription("Use phone").assertIsFocused()
        onRoot().performKeyInput { pressKey(Key.Enter) }
        onNodeWithText("Continue on your phone").assertIsDisplayed()
        onNodeWithText("Private draft").assertDoesNotExist()
        onRoot().performKeyInput { pressKey(Key.Escape) }
        onNodeWithText("Who stays?").assertIsDisplayed()
    }

    @Test fun emptyWindowWaitsForSpaceBeforeLayingOutText() = runDesktopComposeUiTest(1000,660) {
        val size = mutableStateOf(0.dp)
        val c = sampleAt(IDEAS)
        setContent {
            ReviewFrame(Viewport.TV, Modifier.width(size.value), false) {
                Review(c, Viewport.TV, false, true)
            }
        }
        onNodeWithText("Who does Mara trust?").assertDoesNotExist()
        runOnIdle { size.value = 1000.dp }
        onNodeWithText("Who does Mara trust?").assertIsDisplayed()
        runOnIdle { size.value = 24.dp }
        onNodeWithText("Who does Mara trust?").assertDoesNotExist()
    }

    @Test fun landscapeActionsFitAboveTheComposer() = runDesktopComposeUiTest(874,402) {
        val selection=mutableStateOf(IDEAS)
        setContent {
            androidx.compose.runtime.key(selection.value) {
                val c=androidx.compose.runtime.remember { sampleAt(selection.value) }
                Review(c,Viewport.LANDSCAPE,false,true)
            }
        }
        for ((page,action) in listOf(IDEAS to "Her mother", KINSHIP to "Timeline",
            FORK to "Compare books", SIMULATE to "Increase Price", PROOF to "Return")) {
            runOnIdle { selection.value=page }
            val control=onNodeWithContentDescription(action).assertIsDisplayed()
            val visible=control.fetchSemanticsNode().boundsInRoot
            val full=control.getUnclippedBoundsInRoot()
            assertEquals(full.bottom.value - full.top.value, visible.height, 1f, action)
        }
    }

    @Test fun selectedCoversAreCenteredOnEveryFrame() = runDesktopComposeUiTest(1920,1200) {
        val frame=mutableStateOf(Viewport.TV)
        val selection=mutableStateOf(DETAIL)
        setContent {
            val v=frame.value
            androidx.compose.runtime.key(v,selection.value) {
                val c=androidx.compose.runtime.remember { sampleAt(selection.value) }
                Box(Modifier.size(v.w.dp,v.h.dp)) { Review(c,v,false,true) }
            }
        }
        for (device in Viewport.entries) for (p in listOf(DETAIL,AUDIO,PODCAST)) {
            runOnIdle { frame.value=device; selection.value=p }
            val bounds=onNodeWithContentDescription("Selected cover").getUnclippedBoundsInRoot()
            assertEquals(device.w*.5f,(bounds.left.value+bounds.right.value)/2,1f,device.name+" "+p.name)
        }
    }

    @Test fun phoneCanTuneAndSaveAnIdeaAndCancelVoice() = runDesktopComposeUiTest(402,874) {
        val c=sampleAt(SIMULATE)
        setContent { Review(c,Viewport.PHONE,false,true) }
        onNodeWithContentDescription("Increase Monthly loss").performClick()
        runOnIdle { assertEquals(11,c.lab.frame.loss) }
        onNodeWithContentDescription("Voice preview").performClick()
        onNodeWithContentDescription("Play sample").performClick()
        onNodeWithContentDescription("Stop").performClick()
        onNodeWithContentDescription("Exit voice preview").performClick()
        onNodeWithContentDescription("Save discovery").performClick()
        onNodeWithContentDescription("Save").performClick()
        runOnIdle { assertEquals(11,c.lab.saved.single().path.last().loss) }
    }
}
