package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.input.key.*
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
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
    TABLET("Tablet landscape", Device.TABLET, 1194, 834, 32, 20),
    WEB("Web", Device.WEB, 1440, 900),
    COMPACT("Narrow web", Device.WEB, 600, 760),
    TV("TV", Device.TV, 1920, 1080, 24, 24, 42);

    val short get() = h < 500
    val wide get() = w >= 1000
    val split get() = w >= 820 && !short
    val safe get() = Modifier.padding(start = side.dp, end = side.dp, top = top.dp, bottom = bottom.dp)
}

internal val LocalView = staticCompositionLocalOf { Viewport.PHONE }
internal val view @Composable get() = LocalView.current

@Composable
internal fun Review(c: Conversation, frame: Viewport, paper: Boolean, still: Boolean) {
    val density = LocalDensity.current
    val voice = c.surface == Surface.VOICE
    val mode = if (paper && !voice) Mode.PAPER else Mode.DARK
    val sideSource = frame.split && c.panel == Panel.SOURCE && c.surface == Surface.CHAT
    val rail = frame.wide && (!sideSource || frame == Viewport.WEB) && !c.fromReader &&
        frame != Viewport.TV && (c.surface == Surface.ASK || c.surface == Surface.CHAT)
    val overlay = c.panel.takeUnless { sideSource || (rail && c.panel == Panel.HISTORY) }
    val tv = frame == Viewport.TV
    CompositionLocalProvider(LocalView provides frame, LocalDensity provides
        if (tv) Density(density.density * 1.65f, density.fontScale) else density) {
        WpTheme(frame.device, mode, reduceMotion = still) {
            Box(Modifier.fillMaxSize().onGloballyPositioned { c.origin = it.positionInRoot() }.background(canvas).onPreviewKeyEvent {
                if (it.type == KeyEventType.KeyDown && it.key == Key.Escape) { c.back(); true } else false
            }) {
                CompositionLocalProvider(LocalTarget provides (tv && overlay == null)) {
                    AnimatedContent(c.surface, modifier = Modifier.fillMaxSize(), transitionSpec = {
                        val ms = if (still) 0 else 220
                        (fadeIn(tween(ms)) + scaleIn(tween(ms), initialScale = .987f)) togetherWith fadeOut(tween(ms / 2))
                    }) { surface ->
                        when (surface) {
                            Surface.VOICE -> Voice(c)
                            Surface.READING, Surface.EXPLAIN -> Reader(c)
                            else -> Row(Modifier.fillMaxSize().then(frame.safe)) {
                                if (rail) {
                                    History(c, docked = true)
                                    Divider()
                                }
                                Chat(c, Modifier.weight(1f), rail)
                                if (sideSource) {
                                    Divider()
                                    Box(Modifier.fillMaxWidth(if (frame.wide) .35f else .45f).fillMaxHeight().background(sheet)) {
                                        PanelContent(c, Panel.SOURCE)
                                    }
                                }
                            }
                        }
                    }
                }
                CompositionLocalProvider(LocalTarget provides tv) {
                    AnimatedContent(overlay, transitionSpec = {
                        val ms = if (still) 0 else 210
                        (fadeIn(tween(ms)) + slideInVertically(tween(ms)) { it / 16 }) togetherWith fadeOut(tween(ms / 2))
                    }) { p -> if (p != null) Overlay(c, p) }
                }
            }
        }
    }
}

@Composable
private fun Divider() = Spacer(Modifier.fillMaxHeight().width(1.dp).background(hairline))
