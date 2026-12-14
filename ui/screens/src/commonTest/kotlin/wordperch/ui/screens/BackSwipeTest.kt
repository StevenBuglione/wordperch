package wordperch.ui.screens

import androidx.compose.runtime.MonotonicFrameClock
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestCoroutineScheduler
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import wordperch.ui.tokens.Device
import kotlin.test.*

/** The back swipe (#102): its thresholds, where it starts, and that it takes the same single step as Back. */
class BackSwipeTest {
    private lateinit var frames: MonotonicFrameClock
    /** Runs after every frame of the motion, to watch it. */
    private var frame: () -> Unit = {}
    private suspend fun BackSwipe.let(commit: Boolean) = withContext(frames) { release(commit) }
    private fun TestScope.model(device: Device = Device.PHONE): AppModel {
        val clock = testScheduler
        frames = object : MonotonicFrameClock {
            override suspend fun <R> withFrameNanos(onFrame: (Long) -> R): R { delay(16); return onFrame(clock.currentTime * 1_000_000).also { frame() } }
        }
        // The model's own start-up never runs here: it would sign out to Connect once the motion's frames pass.
        return AppModel(TestPlatform(device = device), CoroutineScope(StandardTestDispatcher(TestCoroutineScheduler())))
    }

    @Test fun commitsPastAThirdOrOnAFling() {
        assertFalse(BackSwipe.commits(0.34f, 0f))
        assertTrue(BackSwipe.commits(0.35f, 0f))
        assertTrue(BackSwipe.commits(0.9f, 200f))
        assertTrue(BackSwipe.commits(0.1f, 900f), "a quick flick goes back from a short distance")
        assertFalse(BackSwipe.commits(0.6f, -900f), "a flick back toward the edge cancels")
        assertFalse(BackSwipe.commits(0.01f, 900f), "a flick that barely moved isn't a swipe")
    }

    @Test fun uncoversTheScreenBeneathAndGoesBackOneStep() = runTest {
        val model = model()
        model.reset(Route.Home())
        model.open(Route.Book("75", "Dune"))
        assertTrue(model.swipe.begin())
        assertEquals(Route.Home(), model.swipe.preview)
        model.swipe.drag(0.5f)
        model.swipe.let(commit = true)
        assertEquals(Route.Home(), model.route)
        assertFalse(model.swipe.active)
        assertNull(model.swipe.preview)
    }

    @Test fun reduceMotionCrossfadesOnCommitAndMovesNothingUnderTheFinger() = runTest {
        val model = model()
        model.reduceMotion(true)
        model.reset(Route.Home())
        model.open(Route.Book("75", "Dune"))
        assertTrue(model.swipe.begin())
        model.swipe.drag(0.5f)
        assertEquals(0f, model.swipe.fade, "nothing fades while the finger is down")
        var faded = 0f
        var moved = 0f
        frame = { faded = maxOf(faded, model.swipe.fade); moved = maxOf(moved, model.swipe.progress) }
        model.swipe.let(commit = true)
        assertEquals(Route.Home(), model.route)
        assertTrue(faded > 0.5f, "going back crossfades")
        assertEquals(0.5f, moved, "the screen doesn't slide on")
    }

    @Test fun aShortSwipeSpringsBackWithoutGoingBack() = runTest {
        val model = model()
        model.reset(Route.Home())
        model.open(Route.Book("75", "Dune"))
        assertTrue(model.swipe.begin())
        model.swipe.drag(0.2f)
        model.swipe.let(commit = false)
        assertTrue(model.route is Route.Book)
        assertEquals(0f, model.swipe.progress)
    }

    @Test fun neverInTheReaderOrOnTv() = runTest {
        val reading = model()
        reading.reset(Route.Home())
        reading.open(Route.Reader("75", "Dune"))
        assertFalse(reading.swipe.begin(), "a swipe in the reader turns the page")
        val tv = model(Device.TV)
        tv.reset(Route.Home())
        tv.open(Route.Book("75", "Dune"))
        assertFalse(tv.swipe.begin())
    }

    @Test fun nothingToGoBackToStartsNothing() = runTest {
        val model = model()
        model.reset(Route.Home())
        assertFalse(model.swipe.begin())
    }

    @Test fun aTabGoesBackToHome() = runTest {
        val model = model()
        model.reset(Route.Home())
        model.tab("library")
        assertTrue(model.swipe.begin())
        assertEquals(Route.Home(), model.swipe.preview)
    }

    @Test fun backInsideTheScreenUncoversNothingButStillTakesItsStep() = runTest {
        val model = model()
        model.reset(Route.Home())
        model.open(Route.Book("75", "Dune"))
        var panel = true
        model.backStep = { if (panel) { panel = false; true } else false }
        model.backStepWants = { panel }
        assertTrue(model.swipe.begin())
        assertNull(model.swipe.preview, "the panel closes in place")
        model.swipe.drag(0.6f)
        model.swipe.let(commit = true)
        assertFalse(panel)
        assertTrue(model.route is Route.Book)
        // With the panel closed, the next swipe leaves the screen.
        assertTrue(model.swipe.begin())
        assertEquals(Route.Home(), model.swipe.preview)
        model.swipe.let(commit = false)
    }

    @Test fun aLayerAboveTheScreenClosesFirst() = runTest {
        val model = model()
        model.reset(Route.Home())
        model.open(Route.Book("75", "Dune"))
        var open = true
        model.layers.open({ open }) { if (open) { open = false; true } else false }
        assertTrue(model.swipe.begin())
        assertNull(model.swipe.preview)
        model.swipe.let(commit = true)
        assertFalse(open)
        assertTrue(model.route is Route.Book)
    }

    @Test fun aBookBeingReadBeneathIsNotDrawnUnderTheFinger() = runTest {
        val model = model()
        model.reset(Route.Home())
        model.open(Route.Reader("75", "Dune"))
        model.open(Route.Book("75", "Dune"))
        assertTrue(model.swipe.begin())
        assertNull(model.swipe.preview)
        model.swipe.let(commit = true)
        assertTrue(model.route is Route.Reader)
    }
}
