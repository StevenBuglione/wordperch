@file:OptIn(kotlin.js.ExperimentalWasmJsInterop::class)
package wordperch.ui.catalog.preview

import androidx.compose.foundation.background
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
private fun ready(): Unit = js("window.design.ready()")
private fun status(paired: Boolean, phone: Boolean, step: String, playing: Boolean): Unit =
    js("window.design.status(paired, phone, step, playing)")

/** Only the catalog's fictional data is linked. Switching frames retains the current conversation. */
private class BrowserReview {
    var frame by mutableStateOf(Viewport.PHONE)
    var sample by mutableStateOf(sampleAt(Place.FOCUS))
    var paper by mutableStateOf(false)
    var still by mutableStateOf(false)
    var illustrated by mutableStateOf(true)
    var phone by mutableStateOf(false)
    var route = "FOCUS"

    fun start(id: String) {
        val scene = Scene.entries.firstOrNull { "scene-" + it.name == id }
        val place = Place.entries.firstOrNull { it.name == id }
        if (scene == null && place == null) return
        route = id
        phone = false
        sample = if (scene != null) Conversation(scene).startScene(frame, scene) else sampleAt(checkNotNull(place))
    }

    fun command(action: String, value: String) {
        val c = sample
        when (action) {
            "frame" -> {
                frame = Viewport.valueOf(value)
                phone = false
                if (frame == Viewport.TV) c.forDisplay() else c.typing = false
            }
            "scene" -> start(value)
            "reset" -> start(route)
            "paper" -> paper = value == "true"
            "still" -> still = value == "true"
            "illustrated" -> illustrated = value == "true"
            "phone" -> phone = !phone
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
    install(session::command)
    ComposeViewport("app") {
        if (!rememberKitFontsLoaded()) return@ComposeViewport
        val c = session.sample
        val frame = session.frame
        val paired = frame == Viewport.TV && (if (c.lab.visible) c.lab.paired else c.link != PhoneLink.OFF)
        val phone = paired && session.phone
        val display = if (phone) Viewport.PHONE else frame
        val walk = c.walk
        val lab = c.lab
        LaunchedEffect(paired) { if (!paired) session.phone = false }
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
        SideEffect { status(paired, phone, step, walk.playing || lab.touring) }
        BoxWithConstraints(Modifier.fillMaxSize().background(Color(0xff050506)), contentAlignment = Alignment.Center) {
            if (constraints.maxWidth < 1 || constraints.maxHeight < 1) return@BoxWithConstraints
            val scale = minOf(maxWidth.value / display.w, maxHeight.value / display.h)
            val density = LocalDensity.current
            Box(Modifier.size((display.w * scale).dp, (display.h * scale).dp).clipToBounds()) {
                CompositionLocalProvider(LocalDensity provides Density(density.density * scale), LocalFocusVisible provides true) {
                    key(c) {
                        if (phone) Companion(c, session.still)
                        else Review(c, display, session.paper, session.still, session.illustrated)
                    }
                }
                LaunchedEffect(Unit) { withFrameNanos { }; ready() }
            }
        }
    }
}
