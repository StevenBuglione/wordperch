package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.input.key.*
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.tokens.Device
import wordperch.ui.tokens.Mode

internal enum class Viewport(val label: String, val device: Device, val w: Int, val h: Int,
                             val top: Int = 0, val bottom: Int = 0, val side: Int = 0) {
    PHONE("iPhone", Device.PHONE, 402, 874, 54, 34),
    SMALL("Android phone", Device.PHONE, 360, 800, 28, 22),
    LANDSCAPE("Phone landscape", Device.PHONE, 874, 402, 0, 21, 54),
    PAD("iPad portrait", Device.TABLET, 834, 1194, 32, 20),
    TABLET("iPad landscape", Device.TABLET, 1194, 834, 32, 20),
    ANDROID("Android tablet", Device.TABLET, 800, 1280, 26, 24),
    SLATE("Android landscape", Device.TABLET, 1280, 800, 26, 24),
    MINI("Small landscape", Device.TABLET, 1024, 600, 24, 20),
    LARGE("Large landscape", Device.TABLET, 1366, 1024, 32, 20),
    WEB("Web", Device.WEB, 1440, 900),
    COMPACT("Narrow web", Device.WEB, 600, 760),
    TV("TV", Device.TV, 1920, 1080, 62, 62, 96);

    val web get() = device == Device.WEB
    val portraitTablet get() = device == Device.TABLET && w < h
    val short get() = h < 500
    val wide get() = w >= 1000
    val split get() = w >= 800 && !short
    val safe get() = Modifier.padding(start = side.dp, end = side.dp, top = top.dp, bottom = bottom.dp)
}

// The paired preview shares one Desktop window. Return D-pad focus after a phone-only citation.
internal val LocalPhonePassage = compositionLocalOf<Int?> { null }

internal val LocalView = staticCompositionLocalOf { Viewport.PHONE }
internal val view @Composable get() = LocalView.current

@Composable
internal fun Review(c: Conversation, frame: Viewport, paper: Boolean, still: Boolean) {
    val voice = c.surface == Surface.VOICE
    val mode = if (paper && !voice) Mode.PAPER else Mode.DARK
    val sideSource = frame.split && c.panel == Panel.SOURCE && c.surface == Surface.CHAT
    val overlay = c.panel.takeUnless { sideSource }
    CompositionLocalProvider(LocalView provides frame) {
        WpTheme(frame.device, mode, reduceMotion = still || c.journey.enabled("Reduce motion")) {
            val focus = LocalFocusManager.current
            Box(Modifier.fillMaxSize().onGloballyPositioned { c.origin = it.positionInRoot() }.background(canvas)
                .onPreviewKeyEvent {
                    if (it.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                    c.walk.playing = false
                    if (c.lab.visible) c.lab.touring=false
                    if (frame != Viewport.TV && c.journey.current in listOf(Place.HOME, Place.LIBRARY, Place.MIX)
                        && !c.journey.profileOpen && !c.study.active && !c.lab.visible
                        && (it.key == Key.Slash || it.key == Key.K && (it.isCtrlPressed || it.isMetaPressed))) {
                        c.journey.search(focus = true, quick = frame.web)
                        return@onPreviewKeyEvent true
                    }
                    if (it.key == Key.Escape) {
                        if (!c.lab.visible && frame == Viewport.TV && c.journey.privateTask != null) c.endPersonalView()
                        else c.back()
                        return@onPreviewKeyEvent true
                    }
                    if (frame != Viewport.TV) return@onPreviewKeyEvent false
                    if (c.journey.profileOpen && it.key in listOf(Key.DirectionLeft, Key.DirectionRight)) return@onPreviewKeyEvent true
                    val direction = when (it.key) {
                        Key.DirectionDown -> FocusDirection.Down
                        Key.DirectionUp -> FocusDirection.Up
                        Key.DirectionLeft -> if (c.typing) null else FocusDirection.Left
                        Key.DirectionRight -> if (c.typing) null else FocusDirection.Right
                        else -> null
                    }
                    direction != null && (focus.moveFocus(direction) || c.journey.profileOpen)
                }) {
                val reading = c.journey.current?.takeIf { it in readingPlaces }
                // An ordinary chat keeps its existing header and input mounted as the answer changes.
                val inline = c.lab.visible && c.lab.inChat && c.surface == Surface.CHAT &&
                    frame != Viewport.TV && !c.journey.visible && !c.study.active
                if ((c.lab.visible && !inline) || (reading != null && !c.study.active)) {
                    BookConversation(c, reading)
                    if (!wp.isTv && c.lab.visible && overlay != null) Overlay(c, overlay)
                    return@Box
                }
                val held = c.journey.privateTask
                if (frame == Viewport.TV && held != null) {
                    Handoff(c, held)
                    return@Box
                }
                if (c.study.active) {
                    CompositionLocalProvider(LocalPhonePassage provides c.study.privatePassage.takeIf { frame == Viewport.TV }) {
                        Study(c)
                    }
                    return@Box
                }
                val place = c.journey.current
                if (c.journey.inAsk && !c.lab.visible && c.surface !in listOf(Surface.READING, Surface.EXPLAIN)) {
                    // Font resolution can replace both families during a cold Wasm launch. Mount
                    // fresh interaction slots for that change while keeping the session outside.
                    key(wp.ui, wp.book) { AskWorkspace(c) }
                    return@Box
                }
                if (frame.device == Device.PHONE && (place == Place.CHATS ||
                        (place == null && c.surface in listOf(Surface.ASK, Surface.CHAT)))) {
                    PhoneChat(c, inline)
                    return@Box
                }
                if (place != null) {
                    JourneyView(c, place)
                    return@Box
                }
                if (frame == Viewport.TV) {
                    BookStage(c) { Television(c) }
                    return@Box
                }
                val screens = @Composable {
                    AnimatedContent(c.surface, modifier = Modifier.fillMaxSize(), transitionSpec = {
                        val ms = if (still) 0 else 240
                        (fadeIn(tween(ms)) + scaleIn(tween(ms), initialScale = .987f)) togetherWith fadeOut(tween(ms / 2))
                    }) { surface ->
                        when (surface) {
                            Surface.VOICE -> Voice(c)
                            Surface.READING, Surface.EXPLAIN -> Reader(c)
                            else -> if (frame.split) WideChat(c, surface == Surface.ASK, inline)
                                else Chat(c, Modifier.fillMaxSize().then(frame.safe), inline)
                        }
                    }
                }
                if (frame.split) BookStage(c, screens) else screens()
                AnimatedContent(overlay, transitionSpec = {
                    val ms = if (still) 0 else 210
                    (fadeIn(tween(ms)) + slideInVertically(tween(ms)) { it / 16 }) togetherWith fadeOut(tween(ms / 2))
                }) { p -> if (p != null) Overlay(c, p) }
            }
        }
    }
}
