package wordperch.ui.screens

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpGlass
import wordperch.ui.kit.wpTap

/** The reader's three ways to read, in the order WordPerch puts them: one word at a time, read aloud, and the page. */
internal enum class ReadMode(val label: String) { FOCUS("Focus"), LISTEN("Listen"), PAGE("Page") }

/** Play, and a sentence back or ahead: the middle of the control layer in Focus and Listen. */
internal class Transport(val playing: Boolean, val onPlay: () -> Unit, val onBack: () -> Unit, val onAhead: () -> Unit)

/** A row of the compact settings menu: tapped, it does [onClick], or slides to its [choices]. */
internal class MenuRow(val label: String, val value: String? = null, val icon: WpIcon? = null,
    val choices: (@Composable () -> List<MenuChoice>)? = null, val onClick: (() -> Unit)? = null)

/** One choice in a menu row's list; a [header] is a small group title, not a choice. */
internal class MenuChoice(val label: String, val on: Boolean = false, val header: Boolean = false, val pick: () -> Unit = {})

/** One of the Page mode's bottom actions. */
internal class PageAction(val icon: WpIcon, val label: String, val onClick: () -> Unit)

/**
 * The one control layer every reading mode shares, built like Apple's player: back and the mode switch at the top;
 * at the bottom one glass card with the book and chapter, the speed and settings, a scrubber, and either play with a
 * sentence back and ahead (Focus, Listen) or the page's few actions (Page). Settings open as a small glass menu that
 * grows from its button and never covers the middle of the screen.
 */
@Composable
internal fun ReaderControlLayer(
    mode: ReadMode,
    book: String,
    chapter: String?,
    onBack: () -> Unit,
    onMode: (ReadMode) -> Unit,
    fraction: Float,
    ticks: List<Float>,
    leftLabel: String?,
    rightLabel: String?,
    onScrub: ((Float) -> Unit)?,
    settings: List<MenuRow>,
    modifier: Modifier = Modifier,
    transport: Transport? = null,
    speed: String? = null,
    onSpeed: (() -> Unit)? = null,
    actions: List<PageAction> = emptyList(),
    more: List<MenuRow>? = null,
    context: String? = null,
    /** A short line in the card, such as why Listen can't read aloud. */
    note: String? = null,
    /** Whether what's under the controls dims; Focus keeps its word bright. */
    dim: Boolean = true,
) {
    val c = wp.colors
    var menu by remember { mutableStateOf<String?>(null) }
    // The card's height, so the settings menu opens just above it.
    var card by remember { mutableStateOf(0) }
    val density = androidx.compose.ui.platform.LocalDensity.current
    BoxWithConstraints(modifier.fillMaxSize()) {
        // What's under the controls dims, as a film does under Apple's player controls.
        if (dim) Box(Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Brush.verticalGradient(
            0f to c.canvas.copy(alpha = 0.7f), 0.14f to c.canvas.copy(alpha = 0.25f), 0.6f to c.canvas.copy(alpha = 0.25f), 1f to c.canvas.copy(alpha = 0.8f))))
        // A phone on its side: the card is one line of controls over the scrubber, so the middle stays clear.
        val short = maxHeight < 560.dp
        val phone = wp.isPhone && !short
        Row(Modifier.align(Alignment.TopCenter).fillMaxWidth().padding(horizontal = 14.dp, vertical = if (phone) 6.dp else 14.dp),
            verticalAlignment = Alignment.CenterVertically) {
            GlassCircle(WpIcons.chevronLeft, "Back", onBack)
            Spacer(Modifier.weight(1f))
            ModeSwitch(mode, onMode)
            Spacer(Modifier.weight(1f))
            if (more != null) GlassCircle(WpIcons.ellipsis, "More", { menu = if (menu == "more") null else "more" }) else Spacer(Modifier.size(44.dp))
        }
        Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(horizontal = 12.dp, vertical = if (short) 10.dp else 12.dp),
            horizontalAlignment = Alignment.CenterHorizontally) {
            if (context != null && !short) WpText(context, 17f, c.text2, Modifier.widthIn(max = 520.dp).padding(horizontal = 12.dp).padding(bottom = 22.dp),
                book = true, italic = true, align = TextAlign.Center, lineHeight = 26f / 17f, maxLines = 4)
            Column(Modifier.widthIn(max = 680.dp).fillMaxWidth().onSizeChanged { card = it.height }.wpGlass(RoundedCornerShape(28.dp)).padding(horizontal = 18.dp, vertical = if (short) 10.dp else 16.dp),
                verticalArrangement = Arrangement.spacedBy(if (short) 6.dp else 12.dp)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Column(Modifier.weight(1f)) {
                        WpText(book, 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                        chapter?.let { WpText(it, 13f, c.text3, maxLines = 1) }
                    }
                    if (short && transport != null) TransportRow(transport, small = true)
                    if (speed != null) SpeedChip(speed, onSpeed)
                    GlassCircle(if (mode == ReadMode.PAGE) WpIcons.type else WpIcons.settings, if (mode == ReadMode.PAGE) "Display" else "Settings",
                        { menu = if (menu == "settings") null else "settings" }, size = 36, on = menu == "settings")
                }
                note?.let { WpText(it, 13f, c.text2, maxLines = 2, lineHeight = 1.35f) }
                Scrubber(fraction, ticks, onScrub)
                if (leftLabel != null || rightLabel != null) Row(Modifier.fillMaxWidth().offset(y = (-4).dp)) {
                    WpText(leftLabel.orEmpty(), 12f, c.text3, maxLines = 1)
                    Spacer(Modifier.weight(1f))
                    WpText(rightLabel.orEmpty(), 12f, c.text3, maxLines = 1)
                }
                if (!short && transport != null) Box(Modifier.fillMaxWidth().padding(top = 2.dp, bottom = 4.dp), contentAlignment = Alignment.Center) { TransportRow(transport) }
                if (transport == null && actions.isNotEmpty()) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (a in actions) ActionPill(a, Modifier.weight(1f))
                }
            }
        }
        // Menus sit over a catcher that closes them on a tap anywhere else.
        if (menu != null) Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { menu = null } })
        AnimatedVisibility(menu == "settings", Modifier.align(Alignment.BottomEnd).padding(end = (maxWidth - 680.dp).coerceAtLeast(0.dp) / 2 + 16.dp, bottom = with(density) { card.toDp() } + (if (short) 18.dp else 22.dp)),
            enter = fadeIn(tween(140)) + scaleIn(spring(0.82f, Spring.StiffnessMediumLow), 0.6f, TransformOrigin(1f, 1f)),
            exit = fadeOut(tween(120)) + scaleOut(tween(140), 0.85f, TransformOrigin(1f, 1f))) {
            GlassMenu(settings, { menu = null }, maxHeight = if (short) 300.dp else 460.dp)
        }
        if (more != null) AnimatedVisibility(menu == "more", Modifier.align(Alignment.TopEnd).padding(end = 14.dp, top = 64.dp),
            enter = fadeIn(tween(140)) + scaleIn(spring(0.82f, Spring.StiffnessMediumLow), 0.6f, TransformOrigin(1f, 0f)),
            exit = fadeOut(tween(120)) + scaleOut(tween(140), 0.85f, TransformOrigin(1f, 0f))) {
            GlassMenu(more, { menu = null }, maxHeight = if (short) 300.dp else 460.dp)
        }
    }
}

/** Focus · Listen · Page: a glass capsule whose lit segment slides to the chosen mode. */
@Composable
internal fun ModeSwitch(mode: ReadMode, onMode: (ReadMode) -> Unit, modifier: Modifier = Modifier) {
    val c = wp.colors
    val w = 76.dp
    val x by animateDpAsState(w * mode.ordinal, spring(0.78f, Spring.StiffnessMediumLow), label = "mode")
    Box(modifier.wpGlass(CircleShape).padding(4.dp)) {
        Box(Modifier.offset(x = x).width(w).height(36.dp).clip(CircleShape).background(Color.White.copy(alpha = 0.16f)))
        Row {
            for (m in ReadMode.entries) {
                val i = rememberInteraction()
                Box(Modifier.width(w).height(36.dp).clip(CircleShape).wpTap(i, { onMode(m) }, role = Role.Tab)
                    .semantics { stateDescription = if (m == mode) "Selected" else "" }, contentAlignment = Alignment.Center) {
                    WpText(m.label, 14f, if (m == mode) c.text1 else c.text2, weight = FontWeight.SemiBold, maxLines = 1)
                }
            }
        }
    }
}

@Composable
internal fun GlassCircle(icon: WpIcon, label: String, onClick: () -> Unit, size: Int = 44, on: Boolean = false) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.size(size.dp).then(if (on) Modifier.clip(CircleShape).background(c.text1) else Modifier.wpGlass(CircleShape))
        .clip(CircleShape).semantics { contentDescription = label }.wpTap(i, onClick, role = Role.Button), contentAlignment = Alignment.Center) {
        WpIconView(icon, if (size >= 44) 20f else 17f, if (on) c.canvas else c.text1)
    }
}

@Composable
private fun SpeedChip(text: String, onClick: (() -> Unit)?) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.height(36.dp).clip(CircleShape).background(Color.White.copy(alpha = 0.10f))
        .then(if (onClick != null) Modifier.wpTap(i, onClick, role = Role.Button) else Modifier).padding(horizontal = 12.dp), contentAlignment = Alignment.Center) {
        WpText(text, 13f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
    }
}

@Composable
private fun TransportRow(t: Transport, small: Boolean = false) {
    val c = wp.colors
    Row(horizontalArrangement = Arrangement.spacedBy(if (small) 6.dp else 28.dp), verticalAlignment = Alignment.CenterVertically) {
        RoundButton(WpIcons.rotateCcw, "Back a sentence", if (small) 36 else 48, onClick = t.onBack)
        RoundButton(if (t.playing) WpIcons.pause else WpIcons.play, if (t.playing) "Pause" else "Play", if (small) 44 else 64, primary = true, onClick = t.onPlay)
        RoundButton(WpIcons.rotateCw, "Ahead a sentence", if (small) 36 else 48, onClick = t.onAhead)
    }
}

@Composable
private fun RoundButton(icon: WpIcon, label: String, size: Int, primary: Boolean = false, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.size(size.dp).clip(CircleShape).background(if (primary) c.text1 else Color.Transparent)
        .semantics { contentDescription = label }.wpTap(i, onClick, role = Role.Button), contentAlignment = Alignment.Center) {
        WpIconView(icon, size * (if (primary) 0.42f else 0.5f), if (primary) c.canvas else c.text1)
    }
}

@Composable
private fun ActionPill(a: PageAction, modifier: Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(modifier.height(44.dp).clip(CircleShape).background(Color.White.copy(alpha = 0.08f)).wpTap(i, a.onClick, role = Role.Button),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
        WpIconView(a.icon, 17f, c.text1)
        WpText(a.label, 14f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
    }
}

/** The place in the book, with a tick at each chapter's start; drag or tap to move to a chapter. */
@Composable
private fun Scrubber(fraction: Float, ticks: List<Float>, onScrub: ((Float) -> Unit)?) {
    val c = wp.colors
    var drag by remember { mutableStateOf<Float?>(null) }
    val shown = drag ?: fraction
    BoxWithConstraints(Modifier.fillMaxWidth().height(20.dp).semantics { contentDescription = "Place in book"; stateDescription = "${(shown * 100).toInt()} percent" }
        .then(if (onScrub == null) Modifier else Modifier
            .pointerInput(Unit) {
                detectHorizontalDragGestures(
                    onDragStart = { drag = (it.x / size.width).coerceIn(0f, 1f) },
                    onDragEnd = { drag?.let(onScrub); drag = null },
                    onDragCancel = { drag = null },
                ) { change, _ -> drag = (change.position.x / size.width).coerceIn(0f, 1f) }
            }
            .pointerInput(Unit) { detectTapGestures { onScrub((it.x / size.width).coerceIn(0f, 1f)) } })) {
        val w = maxWidth
        val thick = if (drag != null) 8.dp else 4.dp
        Box(Modifier.align(Alignment.CenterStart).fillMaxWidth().height(thick).clip(CircleShape).background(Color.White.copy(alpha = 0.16f))) {
            Box(Modifier.fillMaxWidth(shown).height(thick).background(c.position))
        }
        // A tick per chapter, unless there are so many they would read as a ruler.
        if (ticks.size <= 24) for (t in ticks) if (t > 0.001f) Box(Modifier.align(Alignment.CenterStart).offset(x = w * t).width(1.dp).height(10.dp).background(c.text1.copy(alpha = 0.28f)))
    }
}

/**
 * The compact glass menu, like tvOS's audio and subtitle menus: a few rows with their current values; a row with
 * choices slides to them in the same small menu, with a way back.
 */
@Composable
internal fun GlassMenu(rows: List<MenuRow>, onDismiss: () -> Unit, maxHeight: androidx.compose.ui.unit.Dp = 460.dp) {
    val c = wp.colors
    var sub by remember { mutableStateOf<MenuRow?>(null) }
    Box(Modifier.width(300.dp).heightIn(max = maxHeight).wpGlass(RoundedCornerShape(24.dp)).pointerInput(Unit) { detectTapGestures { } }) {
        AnimatedContent(sub, transitionSpec = {
            val forward = targetState != null
            (slideInHorizontally(spring(0.9f, Spring.StiffnessMediumLow)) { if (forward) it / 2 else -it / 2 } + fadeIn(tween(160))) togetherWith
                (slideOutHorizontally(tween(160)) { if (forward) -it / 3 else it / 3 } + fadeOut(tween(120)))
        }, label = "menu") { open ->
            Column(Modifier.verticalScroll(rememberScrollState()).padding(vertical = 6.dp)) {
                if (open == null) {
                    for (r in rows) MenuLine(r.label, r.value, r.icon, chevron = r.choices != null) {
                        if (r.choices != null) sub = r else { r.onClick?.invoke(); onDismiss() }
                    }
                } else {
                    MenuLine(open.label, null, WpIcons.chevronLeft, bold = true) { sub = null }
                    Box(Modifier.fillMaxWidth().padding(horizontal = 14.dp).height(1.dp).background(c.text1.copy(alpha = 0.1f)))
                    for (ch in open.choices!!()) {
                        if (ch.header) WpText(ch.label.uppercase(), 11f, c.text3, Modifier.padding(start = 18.dp, top = 12.dp, bottom = 2.dp), weight = FontWeight.SemiBold, maxLines = 1)
                        else MenuLine(ch.label, null, if (ch.on) WpIcons.check else null, check = true) { ch.pick() }
                    }
                }
            }
        }
    }
}

@Composable
private fun MenuLine(label: String, value: String?, icon: WpIcon?, chevron: Boolean = false, bold: Boolean = false, check: Boolean = false, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(Modifier.fillMaxWidth().padding(horizontal = 6.dp).clip(RoundedCornerShape(14.dp)).wpTap(i, onClick, role = Role.Button)
        .padding(horizontal = 12.dp, vertical = 11.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        // A choice keeps the space for its check, so the labels line up whether chosen or not.
        if (check) Box(Modifier.size(18.dp), contentAlignment = Alignment.Center) { icon?.let { WpIconView(it, 16f, c.text1) } }
        else icon?.let { WpIconView(it, 17f, c.text1) }
        WpText(label, 15f, c.text1, Modifier.weight(1f), weight = if (bold) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1)
        value?.let { WpText(it, 15f, c.text3, maxLines = 1) }
        if (chevron) WpIconView(WpIcons.chevronRight, 15f, c.text3)
    }
}
