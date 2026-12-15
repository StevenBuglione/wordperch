@file:OptIn(kotlin.js.ExperimentalWasmJsInterop::class)
package wordperch.ui.catalog.preview

import androidx.compose.foundation.background
import androidx.compose.ui.text.TextRange
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.*
import androidx.compose.ui.window.ComposeViewport
import kotlinx.coroutines.delay
import wordperch.ui.kit.*

private fun imageData(name: String): String = js("window.designImages[name]")
internal fun fixtureBytes(name: String): ByteArray = kotlin.io.encoding.Base64.decode(imageData(name))

private fun add(group: String, id: String, label: String): Unit = js("window.design.add(group,id,label)")
private fun install(change: (String, String) -> Unit): Unit = js("window.design.install(change)")
private fun installProse(write: (String) -> Boolean): Unit = js("window.design.prose(write)")
private fun installKeys(handle: (String) -> Boolean): Unit = js("window.design.keys(handle)")
private fun ready(): Unit = js("window.design.ready()")
private fun setChapters(labels: String): Unit = js("window.design.chapters(labels)")
private fun tourStatus(mode: String, base: String, frame: String, position: Int, count: Int,
                       caption: String, playing: Boolean, finished: Boolean): Unit =
    js("window.design.tour(mode,base,frame,position,count,caption,playing,finished)")
private fun status(paired: Boolean, phone: Boolean, step: String, playing: Boolean): Unit =
    js("window.design.status(paired, phone, step, playing)")

/** Only the catalog's fictional data is linked. Switching frames retains the current conversation. */
private class BrowserReview {
    val tour = ReviewTour()
    var frame by mutableStateOf(Viewport.PHONE)
    var sample by mutableStateOf(sampleAt(Place.HOME))
    var paper by mutableStateOf(false)
    var still by mutableStateOf(false)
    var phone by mutableStateOf(false)
    var route = "HOME"

    private fun takeOver() {
        if (!tour.active) return
        sample = checkNotNull(tour.current)
        frame = checkNotNull(tour.step).frame
        tour.stop()
    }

    fun start(id: String) {
        tour.stop()
        val scene = Scene.entries.firstOrNull { "scene-" + it.name == id }
        val place = Place.entries.firstOrNull { it.name == id }
        if (scene == null && place == null) return
        route = id
        phone = false
        sample = if (scene != null) Conversation(scene).startScene(frame, scene) else sampleAt(checkNotNull(place))
    }

    // Keep insertions in the same event order as the native Compose Return handler.
    fun writeProse(value: String): Boolean {
        val c=tour.current ?: sample
        val j=c.journey
        val n=j.journal
        if (c.study.active || c.lab.visible || j.profileOpen || j.privateTask!=null || phone ||
            j.current !in listOf(Place.EDITOR,Place.BOOKS) || n.panel!=null) return false
        val draft=n.current.draft
        val block=draft.active
        val field=block.text
        if (draft.continuous!=null || !draft.typing || !block.writable || field.composition!=null) return false
        if (value=="\n") {
            n.current.breakLine(block)
            return true
        }
        field.edit {
            val at=selection.min
            replace(at,selection.max,value)
            selection=TextRange(at+value.length)
        }
        return true
    }

    // The canvas can lose its key target when a matched title replaces the input.
    fun shortcut(key: String): Boolean {
        val c = tour.current ?: sample
        val display = tour.step?.frame ?: frame
        val j = c.journey
        if (c.study.active || c.lab.visible || j.profileOpen || j.privateTask != null || phone) return false
        if (key == "back") {
            if (j.current !in listOf(Place.FIND, Place.DETAIL, Place.AUTHOR, Place.SERIES, Place.AUDIO, Place.PODCAST)) return false
            tour.pause(interacting = true)
            c.back()
        } else {
            if (display == Viewport.TV || j.current !in listOf(Place.HOME, Place.LIBRARY, Place.MIX)) return false
            tour.pause(interacting = true)
            j.search(focus = true, quick = display.web)
        }
        return true
    }

    fun command(action: String, value: String) {
        if (action in listOf("frame", "back", "explore", "blank")) takeOver()
        val c = tour.current ?: sample
        when (action) {
            "tour" -> {
                val mode = TourMode.entries.firstOrNull { it.name == value.substringBefore("/") } ?: TourMode.SHOWCASE
                val at = value.substringAfter("/", "").toIntOrNull()
                tour.start(mode, tour.step?.frame ?: frame, at ?: 0, play = at == null)
            }
            "play" -> tour.toggle(frame)
            "interrupt" -> tour.pause(interacting = true)
            "pause" -> {
                tour.pause()
                c.walk.playing = false
                c.lab.touring = false
            }
            "seek" -> tour.seek(value.toIntOrNull() ?: 0)
            "speed" -> tour.speed = value.toFloatOrNull()?.coerceIn(.75f, 2f) ?: 1f
            "frame" -> {
                frame = Viewport.valueOf(value)
                phone = false
                if (frame == Viewport.TV) c.forDisplay() else c.typing = false
            }
            "askFrame" -> tour.start(tour.mode, Viewport.valueOf(value), tour.index, play = false)
            "blank" -> {
                // The shared screen keeps the existing private handoff instead of showing a personal page.
                if (frame == Viewport.TV) c.phoneTab(Place.BOOKS)
                else c.newNote(loose = true)
            }
            "scene" -> start(value)
            "reset" -> start(route)
            "paper" -> paper = value == "true"
            "still" -> still = value == "true"
            "phone" -> { tour.pause(); phone = !phone }
            "back" -> {
                c.walk.playing = false
                c.lab.touring = false
                if (!phone && frame == Viewport.TV && c.journey.privateTask != null) c.endPersonalView()
                else c.back()
            }
            "read" -> {
                start("PAGE")
                sample.walk.next(sample)
                sample.walk.playing = true
            }
            "ideas" -> {
                start("IDEAS")
                sample.lab.playTurn(0)
            }
            "toggle", "next" -> {
                val walk = c.walk
                val lab = c.lab
                if (walk.step in 0 until walk.labels.lastIndex) {
                    if (action == "toggle") walk.playing = !walk.playing
                    else { walk.playing = false; walk.next(c) }
                } else if (lab.tourIndex in 0 until demoTurns.lastIndex) {
                    if (action == "toggle") lab.touring = !lab.touring
                    else { lab.playTurn(lab.tourIndex + 1); lab.touring = false }
                }
            }
        }
    }
}

@OptIn(ExperimentalComposeUiApi::class)
fun main() {
    val session = BrowserReview()
    Viewport.entries.forEach { add("Display", it.name, it.label) }
    Place.entries.forEach { add(it.shelf.label, it.name, it.label) }
    Scene.entries.forEach { add(if (it.ordinal < Scene.ASK.ordinal) "Story & characters" else "Chat & voice", "scene-" + it.name, it.title) }
    ComposeViewport("app") {
        if (!rememberKitFontsLoaded()) return@ComposeViewport
        // Install the deep link after Compose has a root and text input service, before showing the canvas.
        LaunchedEffect(Unit) {
            withFrameNanos { }
            install(session::command)
            installKeys(session::shortcut)
            installProse(session::writeProse)
            repeat(2) { withFrameNanos { } }
            ready()
        }
        val tour = session.tour
        TourClock(tour)
        val stop = tour.step
        val c = tour.current ?: session.sample
        val frame = stop?.frame ?: session.frame
        val paired = frame == Viewport.TV && (if (c.lab.visible) c.lab.paired else c.link != PhoneLink.OFF)
        val phone = paired && session.phone
        val display = if (phone) Viewport.PHONE else frame
        val walk = c.walk
        val lab = c.lab
        LaunchedEffect(paired, stop) { session.phone = paired && stop?.phone == true }
        LaunchedEffect(tour.steps) {
            setChapters(tour.steps.joinToString("\n") { it.chapter + " · " + it.caption })
        }
        LaunchedEffect(walk, walk.step, walk.playing) {
            if (walk.playing) {
                delay(if (walk.step == 0 || walk.step == 3) 2200L else 4200L)
                walk.next(c)
            }
        }
        LaunchedEffect(lab, lab.touring, lab.tourIndex, lab.tray) {
            if (lab.touring && lab.tray == null) {
                delay(5400)
                if (lab.input.text.isBlank()) lab.playTurn(lab.tourIndex + 1) else lab.touring = false
            }
        }
        val step = when {
            walk.step in 0 until walk.labels.lastIndex -> walk.labels[walk.step]
            lab.tourIndex in 0 until demoTurns.lastIndex -> lab.tourLabel
            else -> ""
        }
        // Sample state in composition so pauses and completion update the controls even when
        // the rendered step is unchanged. SideEffect alone does not subscribe to these reads.
        val running = tour.playing
        val finished = tour.finished
        val mode = tour.mode
        val base = tour.base
        val position = tour.index
        val count = tour.steps.size
        val demoPlaying = walk.playing || lab.touring
        SideEffect {
            status(paired, phone, if (stop == null) step else "", demoPlaying)
            tourStatus(mode.name, base.name, frame.name, position, count,
                stop?.caption.orEmpty(), running, finished)
        }
        BoxWithConstraints(Modifier.fillMaxSize().background(Color(0xff050506)), contentAlignment = Alignment.Center) {
            if (constraints.maxWidth < 1 || constraints.maxHeight < 1) return@BoxWithConstraints
            val scale = minOf(maxWidth.value / display.w, maxHeight.value / display.h)
            val density = LocalDensity.current
            Box(Modifier.size((display.w * scale).dp, (display.h * scale).dp).clipToBounds().pauseTour(tour)) {
                CompositionLocalProvider(LocalDensity provides Density(density.density * scale), LocalFocusVisible provides true) {
                    // The review controls change the canvas size, especially in landscape. Rebuild
                    // density-dependent controls when that happens, retaining the conversation above.
                    key(c, display, scale) {
                        if (phone) Companion(c, session.still)
                        else Review(c, display, session.paper, session.still)
                    }
                }
            }
        }
    }
}
