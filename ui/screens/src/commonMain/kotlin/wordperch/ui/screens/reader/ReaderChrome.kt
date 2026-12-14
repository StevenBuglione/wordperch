package wordperch.ui.screens.reader

import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.foundation.border
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.focusGroup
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
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.*
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.pullToDismiss
import wordperch.ui.kit.rememberAmbient
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpGlass
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Route
import wordperch.ui.screens.rememberCover
import wordperch.ui.tokens.Motion
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_back
import wordperch.ui.screens.resources.reader_chrome_ahead_in_chapter
import wordperch.ui.screens.resources.reader_chrome_ahead_sentence
import wordperch.ui.screens.resources.reader_chrome_another_device
import wordperch.ui.screens.resources.reader_chrome_back_sentence
import wordperch.ui.screens.resources.reader_chrome_further_ahead
import wordperch.ui.screens.resources.reader_chrome_go_there
import wordperch.ui.screens.resources.reader_chrome_mode_focus
import wordperch.ui.screens.resources.reader_chrome_mode_listen
import wordperch.ui.screens.resources.reader_chrome_mode_page
import wordperch.ui.screens.resources.reader_chrome_more
import wordperch.ui.screens.resources.reader_chrome_play
import wordperch.ui.screens.resources.reader_chrome_settings
import wordperch.ui.screens.resources.reader_chrome_stay
import wordperch.ui.screens.resources.reader_display
import wordperch.ui.screens.resources.reader_playback_pause

/** The reader's three ways to read, in the order WordPerch puts them: one word at a time, read aloud, and the page. */
internal enum class ReadMode(private val text: StringResource) {
    FOCUS(Res.string.reader_chrome_mode_focus), LISTEN(Res.string.reader_chrome_mode_listen), PAGE(Res.string.reader_chrome_mode_page);

    /** The mode's name in the interface's language. */
    val label: String get() = tr(text)
}

/** Play, and a sentence back or ahead: the middle of the control layer in Focus and Listen. */
internal class Transport(val playing: Boolean, val onPlay: () -> Unit, val onBack: () -> Unit, val onAhead: () -> Unit)

/** A row of the compact settings menu: tapped, it does [onClick], or slides to its [choices]. */
internal class MenuRow(val label: String, val value: String? = null, val icon: WpIcon? = null,
    val choices: (@Composable () -> List<MenuChoice>)? = null, val onClick: (() -> Unit)? = null)

/** One choice in a menu row's list; a [header] is a small group title, not a choice. */
internal class MenuChoice(val label: String, val on: Boolean = false, val header: Boolean = false, val pick: () -> Unit = {})

/** One of the Page mode's bottom actions. */
internal class PageAction(val icon: WpIcon, val label: String, val focus: FocusRequester? = null, val onClick: () -> Unit)

/** A newer checkpoint belongs in the controls so it cannot cover a word or a sentence. */
internal class PlaceOffer(val device: String?, val chapter: Int?, val goThere: () -> Unit, val stay: () -> Unit)
internal val LocalPlaceOffer = androidx.compose.runtime.compositionLocalOf<PlaceOffer?> { null }

@Composable
internal fun PlaceOfferBar(offer: PlaceOffer, modifier: Modifier = Modifier) {
    val c = wp.colors
    Row(modifier.widthIn(max = 590.dp).fillMaxWidth().pullToDismiss(offer.stay).wpGlass(RoundedCornerShape(30.dp))
        .pointerInput(Unit) { detectTapGestures { } }.padding(start = 18.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            WpText(offer.chapter?.let { stringResource(Res.string.reader_chrome_ahead_in_chapter, number(it)) } ?: stringResource(Res.string.reader_chrome_further_ahead), 15f, c.text1,
                weight = FontWeight.SemiBold, maxLines = 2, lineHeight = 1.12f)
            WpText(offer.device?.takeIf { it.isNotBlank() } ?: stringResource(Res.string.reader_chrome_another_device), 13f, c.text2, maxLines = 1)
        }
        WpButton(stringResource(Res.string.reader_chrome_stay), offer.stay, kind = ButtonKind.SECONDARY, compact = true)
        WpButton(stringResource(Res.string.reader_chrome_go_there), offer.goThere, compact = true)
    }
}

/** Give the position line a head start. Keep its hit area fixed throughout reveal and scrubbing. */
private class PlayerLayers(val top: Modifier, val bottom: Modifier, val timeline: Modifier)

@Composable
private fun playerLayers(seeking: Boolean): PlayerLayers {
    val still = wp.reduceMotion
    val track = remember { Animatable(if (still) 1f else 0f) }
    val tools = remember { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(still) {
        if (still) track.snapTo(1f) else track.animateTo(1f, tween(Motion.TRACK_IN))
    }
    LaunchedEffect(still) {
        if (still) tools.snapTo(1f) else tools.animateTo(1f, tween(Motion.TOOLS_IN, Motion.TOOLS_DELAY))
    }
    val emphasis by animateFloatAsState(if (seeking) 0f else 1f,
        if (still) snap() else tween(if (seeking) Motion.EXIT else Motion.FOCUS))
    fun layer(dy: Int) = Modifier.graphicsLayer {
        alpha = tools.value * emphasis
        translationY = dy.dp.toPx() * (1f - tools.value)
    }
    return PlayerLayers(layer(-8), layer(14), Modifier.graphicsLayer { alpha = track.value })
}

/** Keep the reading surface visible between directly drawn controls, including during a seek. */
@Composable
internal fun ReaderControlLayer(
    model: AppModel,
    mode: ReadMode,
    book: String,
    chapter: String?,
    onBack: () -> Unit,
    onMode: (ReadMode) -> Unit,
    fraction: Float,
    ticks: List<Float>,
    /** The chapter's share and time left, then the book's: in the popover a tap on the line opens, never on the bar (#73). */
    leftLabel: String?,
    rightLabel: String?,
    target: SeekTarget?,
    /** How the text looks, under Display, unless [onDisplay] opens a fuller sheet of its own (#73). */
    display: List<MenuRow>,
    modifier: Modifier = Modifier,
    onDisplay: (() -> Unit)? = null,
    transport: Transport? = null,
    pace: PaceSteps? = null,
    actions: List<PageAction> = emptyList(),
    /** How the mode reads, and the book's other places, under More (#73). */
    more: List<MenuRow> = emptyList(),
    context: String? = null,
    pendingAction: PageAction? = null,
    /** A short line above the controls, such as why Listen can't read aloud. */
    note: String? = null,
    onHide: (() -> Unit)? = null,
    /** Whether what's under the controls dims; Focus keeps its word bright. */
    dim: Boolean = true,
    /** How much of the screen's foot the bar covers, in pixels, so the page can step its own controls aside. */
    onCover: (Float) -> Unit = {},
    /** "42% · 6 min": the chapter only, beside the line when "Show progress in the player" is on. */
    brief: String? = null,
    /** A state the bar always shows beside the line, such as the sleep timer. */
    status: String? = null,
) {
    val c = wp.colors
    var menu by remember { mutableStateOf<String?>(null) }
    var progress by remember { mutableStateOf(false) }
    LaunchedEffect(progress) { if (progress) { kotlinx.coroutines.delay(PROGRESS_SHOWN); progress = false } }
    var seeking by remember { mutableStateOf(false) }
    val layers = playerLayers(seeking)
    val still = wp.reduceMotion
    val density = androidx.compose.ui.platform.LocalDensity.current
    var depth by remember { mutableStateOf(0) }
    BoxWithConstraints(modifier.fillMaxSize().testTag("reader-player")) {
        val style = model.style.value
        val short = maxHeight < 510.dp
        val compact = maxWidth < 660.dp
        val height = maxHeight
        val width = maxWidth
        val stacked = width < 520.dp || !short && height > width && width < 820.dp
        val slim = short || style.compactPlayer || height < 620.dp
        val margin = when { short -> 22.dp; compact -> 24.dp; else -> (width * 0.052f).coerceAtMost(100.dp) }
        val side = if (compact) 12.dp else margin - 10.dp
        val bottom = when { short -> 8.dp; compact -> 16.dp; else -> (height * 0.055f).coerceAtMost(62.dp) }
        val cover by androidx.compose.runtime.rememberUpdatedState(onCover)
        LaunchedEffect(depth, bottom) { cover(depth + with(density) { bottom.toPx() }) }
        // Fade the page into the controls. The timeline and text are drawn straight onto the scene.
        if (dim) {
            val top = ((if (short) 52.dp else 72.dp) / height).coerceIn(0.04f, 0.2f)
            val base = if (stacked && !slim) 0.68f else 0.76f
            Box(Modifier.fillMaxSize().background(Brush.verticalGradient(
                0f to c.canvas, top to c.canvas.copy(alpha = 0.95f),
                top * 1.6f to Color.Transparent, 0.44f to Color.Transparent,
                base to c.canvas.copy(alpha = 0.97f), 1f to c.canvas)))
        }
        if (style.ambient) PlayerLight(model)
        val offer = LocalPlaceOffer.current
        if (offer != null) PlaceOfferBar(offer, Modifier.align(Alignment.TopCenter)
            .padding(horizontal = side, vertical = if (short || compact) 6.dp else 16.dp).then(layers.top))
        else Row(Modifier.align(Alignment.TopCenter).fillMaxWidth()
            .padding(horizontal = side, vertical = if (compact || short) 8.dp else 20.dp)
            .then(layers.top).pullToDismiss(onHide), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween) {
            // Every mode keeps the same three places: leave, change mode, and the mode's other options (#73).
            PlayerTool(WpIcons.chevronLeft, stringResource(Res.string.common_back), onBack)
            ModeSwitch(mode, onMode, narrow = width < 360.dp, room = width - side * 2 - 44.dp * 2 - 16.dp)
            if (more.isNotEmpty()) PlayerTool(WpIcons.ellipsis, stringResource(Res.string.reader_chrome_more), { menu = "more" }) else Spacer(Modifier.size(44.dp))
        }
        val heading: @Composable (Modifier) -> Unit = { area ->
            Row(area, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                if (style.playerArt && !slim && width >= 356.dp) PlayerArt(model, if (compact) 34 else 45)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(if (slim) 2.dp else 4.dp)) {
                    chapter?.let { WpText(it, if (slim || compact) 13f else 16f, c.text2, weight = FontWeight.Medium, maxLines = 1) }
                    WpText(book, when { slim -> 18f; stacked -> 24f; width < 1100.dp -> 25f; else -> 30f }, c.text1,
                        weight = FontWeight.Bold, maxLines = if (stacked && !slim) 2 else 1, lineHeight = 1.1f, letterSpacing = -0.65f)
                }
            }
        }
        val tools: @Composable () -> Unit = {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                pace?.let { PaceChip(it) }
                PlayerTool(WpIcons.type, stringResource(Res.string.reader_display), onDisplay ?: { menu = "display" })
            }
        }
        val lowerTransport = stacked && !short
        Column(Modifier.align(Alignment.BottomCenter).padding(horizontal = margin).padding(bottom = bottom)
            .fillMaxWidth().onSizeChanged { depth = it.height }.pullToDismiss(onHide).pointerInput(Unit) { detectTapGestures { progress = false } },
            horizontalAlignment = Alignment.CenterHorizontally) {
            if (style.sentence && context != null && height >= (if (stacked) 740.dp else 620.dp)) {
                WpText(context, if (compact) 17f else 21f, c.text2,
                    layers.bottom.widthIn(max = 610.dp).padding(bottom = if (compact) 20.dp else 32.dp),
                    book = true, italic = true, align = TextAlign.Center, lineHeight = 1.35f, maxLines = 2)
            }
            val inlinePending = !lowerTransport && width >= 730.dp
            if (!inlinePending) pendingAction?.let {
                ActionPill(it, layers.bottom.padding(bottom = if (short) 6.dp else 14.dp)
                    .background(c.raised, CircleShape))
            }
            note?.let { WpText(it, 15f, c.text2, layers.bottom.fillMaxWidth().padding(bottom = 12.dp), maxLines = 2, lineHeight = 1.35f) }
            if (transport != null && !lowerTransport) Row(layers.bottom.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(if (slim) 6.dp else 12.dp)) {
                heading(Modifier.weight(1f))
                TransportRow(transport, small = slim || width < 820.dp)
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) { tools() }
            } else HeadingOrStack(layers.bottom.fillMaxWidth(), if (slim) 6.dp else 12.dp, { heading(Modifier) }) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (slim) 6.dp else 12.dp)) {
                    if (inlinePending) pendingAction?.let { ActionPill(it, Modifier) }
                    if (!lowerTransport) actions.forEach { ActionPill(it, Modifier) }
                    tools()
                }
            }
            Column(layers.timeline) {
                TouchTimeline(model, fraction, ticks, target, status ?: if (style.playerProgress) brief ?: percent(fraction) else null,
                    leftLabel, { progress = !progress }) { seeking = it; if (it) progress = false }
            }
            if (lowerTransport) {
                Column(layers.bottom.fillMaxWidth().padding(top = if (slim) 6.dp else 16.dp),
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    if (transport != null) TransportRow(transport, small = slim)
                    if (actions.isNotEmpty()) ShareOrStack(10.dp) { actions.forEach { ActionPill(it, Modifier) } }
                }
            }
        }
        AnimatedVisibility(progress && menu == null, Modifier.align(Alignment.BottomStart)
            .padding(start = margin, end = margin, bottom = with(density) { depth.toDp() } + bottom + 10.dp),
            enter = fadeIn(tween(if (still) Motion.MICRO else Motion.QUICK)), exit = fadeOut(tween(if (still) Motion.MICRO else Motion.EXIT))) {
            ProgressPopover(leftLabel, rightLabel, side = short) { progress = false }
        }
        if (menu != null) Box(Modifier.fillMaxSize().background(c.canvas.copy(alpha = 0.42f))
            .pointerInput(Unit) { detectTapGestures { menu = null } })
        // Display opens above the bar it belongs to; More drops from the top row.
        val fromTop = false
        val above = (with(density) { depth.toDp() } + bottom + 12.dp).coerceAtMost(height * 0.43f)
        val menuEdge = if (fromTop) side else margin
        AnimatedVisibility(menu == "display", Modifier.align(if (fromTop) Alignment.TopEnd else Alignment.BottomEnd)
            .padding(end = menuEdge, top = if (fromTop) 72.dp else 0.dp, bottom = if (fromTop) 0.dp else if (short) 14.dp else above),
            enter = if (still) fadeIn(tween(Motion.MICRO)) else fadeIn(tween(Motion.QUICK)) + scaleIn(spring(Motion.SETTLE, Motion.SELECTION), 0.78f, TransformOrigin(1f, if (fromTop) 0f else 1f)),
            exit = if (still) fadeOut(tween(Motion.MICRO)) else fadeOut(tween(Motion.EXIT)) + scaleOut(tween(Motion.EXIT), 0.88f, TransformOrigin(1f, if (fromTop) 0f else 1f))) {
            GlassMenu(model, display, { menu = null }, if (fromTop) minOf(490.dp, height - 84.dp) else if (short) height - 28.dp else minOf(490.dp, height - above - 12.dp))
        }
        if (more.isNotEmpty()) AnimatedVisibility(menu == "more", Modifier.align(Alignment.TopEnd).padding(end = side, top = if (compact || short) 68.dp else 82.dp),
            enter = if (still) fadeIn(tween(Motion.MICRO)) else fadeIn(tween(Motion.QUICK)) + scaleIn(spring(Motion.SETTLE, Motion.SELECTION), 0.78f, TransformOrigin(1f, 0f)),
            exit = fadeOut(tween(Motion.EXIT))) {
            GlassMenu(model, more, { menu = null }, height - 94.dp)
        }
    }
}

@Composable
private fun PlayerArt(model: AppModel, width: Int) {
    val id = (model.route as? Route.Reader)?.id ?: return
    val image = rememberCover(model, id) ?: return
    androidx.compose.foundation.Image(image, contentDescription = null,
        modifier = Modifier.size(width.dp, (width * 1.42f).dp).clip(RoundedCornerShape((width * 0.11f).dp)),
        contentScale = androidx.compose.ui.layout.ContentScale.FillBounds)
}

/** A quiet pool of light from this edition's cover. Never painted over a playing Focus word. */
@Composable
private fun PlayerLight(model: AppModel) {
    if (wp.a11y.solid) return
    val id = (model.route as? Route.Reader)?.id ?: return
    val art = rememberAmbient(rememberCover(model, id)) ?: return
    val dark = wp.mode == wordperch.ui.tokens.Mode.DARK
    Canvas(Modifier.fillMaxSize()) {
        val opacity = if (dark) 0.25f else 0.11f
        val tint = art.tint
        // Let the wash continue under status bars and the home indicator.
        val edge = 96.dp.toPx()
        val origin = Offset(-edge, -edge)
        val bounds = Size(size.width + 2 * edge, size.height + 2 * edge)
        drawRect(Brush.radialGradient(
            0f to tint.copy(alpha = opacity), 0.55f to tint.copy(alpha = opacity * 0.46f), 1f to tint.copy(alpha = 0f),
            center = Offset(size.width * 0.12f, size.height * 1.08f), radius = size.minDimension * 0.72f), topLeft = origin, size = bounds)
        drawRect(Brush.radialGradient(
            0f to tint.copy(alpha = opacity * 0.48f), 1f to tint.copy(alpha = 0f),
            center = Offset(size.width * 0.84f, 0f), radius = size.minDimension * 0.49f), topLeft = origin, size = bounds)
    }
}

@Composable
internal fun PositionLabels(left: String?, right: String?, tv: Boolean = false) {
    if (left == null && right == null) return
    PositionRow(left, right, tv)
}

/** How long the progress popover stays before it goes on its own. */
internal const val PROGRESS_SHOWN = 3_000L

/** One short label at the line's end: the optional chapter progress, or a state such as the sleep timer. */
@Composable
internal fun ProgressLabel(text: String?, tv: Boolean = false) {
    if (text == null) return
    PositionRow(null, text, tv)
}

/**
 * The chapter's and the book's share and time left, which the bar no longer spells out (#73):
 * "Chapter 42%" over "6 min left", then "Book 31%" over "4 h 10 m left". Each part keeps to one short line.
 */
@Composable
internal fun ProgressPopover(
    chapter: String?, book: String?, modifier: Modifier = Modifier, tv: Boolean = false,
    /** Chapter and book side by side, for a screen too short to stack them above the bar, such as a phone on its side. */
    side: Boolean = false,
    onDismiss: () -> Unit = {},
) {
    val lines = listOfNotNull(chapter, book)
    if (lines.isEmpty()) return
    val c = wp.colors
    val shape = RoundedCornerShape(if (tv) 24.dp else 16.dp)
    val frame = modifier.testTag("reader-progress").clip(shape).background(c.popover.compositeOver(c.raised)).border(1.dp, c.popoverEdge, shape)
        .pointerInput(Unit) { detectTapGestures { onDismiss() } }
        .semantics(mergeDescendants = true) { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite }
        .padding(horizontal = if (tv) 28.dp else 16.dp, vertical = if (tv) 22.dp else 12.dp)
    val parts: @Composable () -> Unit = {
        for (line in lines) {
            val part = line.split(" · ", limit = 2)
            Column(verticalArrangement = Arrangement.spacedBy(if (tv) 4.dp else 2.dp)) {
                WpText(part[0], if (tv) 26f else 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                part.getOrNull(1)?.let { WpText(if (it.endsWith(" left")) it else "$it left", if (tv) 22f else 13f, c.text2, maxLines = 1) }
            }
        }
    }
    if (side) Row(frame, horizontalArrangement = Arrangement.spacedBy(24.dp)) { parts() }
    else Column(frame, verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) { parts() }
}

/** The head of Contents: "Chapter 42% · 6 min left" over "Book 31% · 4 h 10 m" (#73). */
@Composable
internal fun ProgressSummary(chapter: String, book: String, tv: Boolean = false) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth().testTag("contents-progress").semantics(mergeDescendants = true) { },
        verticalArrangement = Arrangement.spacedBy(if (tv) 6.dp else 2.dp)) {
        WpText(chapter, if (tv) 24f else 15f, c.text1, weight = FontWeight.Medium, maxLines = 2)
        WpText(book, if (tv) 21f else 13f, c.text2, maxLines = 2)
    }
}

@Composable
private fun PositionRow(left: String?, right: String?, tv: Boolean) {
    if (left == null && right == null) return
    val c = wp.colors
    val size = if (tv) 25f else if (wp.isPhone) 13f else 15f
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        if (left != null) WpText(left, size, c.text2, weight = FontWeight.Medium, maxLines = 1)
        WpText(right.orEmpty(), size, c.text2, Modifier.weight(1f), align = TextAlign.End, weight = FontWeight.Medium, maxLines = 1)
    }
}

/** Focus · Listen · Page: a glass capsule whose lit segment slides to the chosen mode. */
@Composable
internal fun ModeSwitch(mode: ReadMode, onMode: (ReadMode) -> Unit, modifier: Modifier = Modifier, narrow: Boolean = false, room: Dp = Dp.Infinity) {
    val c = wp.colors
    val base = if (narrow) 56.dp else if (wp.isPhone) 72.dp else 86.dp
    // Larger text widens each segment, as far as the space between Back and Settings allows.
    // Past that the label stops growing, so a mode always reads in full instead of "Lis…".
    val scale = androidx.compose.ui.platform.LocalDensity.current.fontScale.coerceAtLeast(1f)
    val w = maxOf(base, minOf(base * scale, room / 3))
    val labelSize = 14f * minOf(1f, w / base / scale)
    var hover by remember { mutableStateOf<Int?>(null) }
    val active = hover ?: mode.ordinal
    val x by animateDpAsState(w * active, if (wp.reduceMotion) snap() else spring(Motion.RESPONSIVE, Motion.SELECTION), label = "mode")
    Box(modifier
        .slideSelection(ReadMode.entries.size, { hover = it }) { if (it != mode.ordinal) onMode(ReadMode.entries[it]) }) {
        Box(Modifier.offset(x = x, y = 5.dp).width(w).height(34.dp).clip(CircleShape).background(c.fill1))
        Row {
            for (m in ReadMode.entries) {
                val i = rememberInteraction()
                Box(Modifier.width(w).height(44.dp).clip(CircleShape).wpTap(i, { onMode(m) }, role = Role.Tab)
                    .semantics { selected = m == mode }, contentAlignment = Alignment.Center) {
                    WpText(m.label, labelSize, if (m.ordinal == active || i.hovered || i.focused) c.text1 else c.text3, weight = FontWeight.SemiBold, maxLines = 1)
                }
            }
        }
    }
}

@Composable
private fun PlayerTool(icon: WpIcon, label: String, action: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.size(44.dp).clip(CircleShape).semantics { contentDescription = label }.wpTap(i, action)
        .background(if (i.focused || i.hovered || i.pressed) c.selected else Color.Transparent), contentAlignment = Alignment.Center) {
        WpIconView(icon, 21f, c.text1)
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
private fun TransportRow(t: Transport, small: Boolean = false) {
    Row(horizontalArrangement = Arrangement.spacedBy(if (small) 12.dp else 24.dp), verticalAlignment = Alignment.CenterVertically) {
        RoundButton(WpIcons.rotateCcw, stringResource(Res.string.reader_chrome_back_sentence), if (small) 46 else 54, onClick = t.onBack)
        RoundButton(if (t.playing) WpIcons.pause else WpIcons.play, stringResource(if (t.playing) Res.string.reader_playback_pause else Res.string.reader_chrome_play),
            if (small) 54 else 68, primary = true, onClick = t.onPlay)
        RoundButton(WpIcons.rotateCw, stringResource(Res.string.reader_chrome_ahead_sentence), if (small) 46 else 54, onClick = t.onAhead)
    }
}

/** Filled play and pause symbols stay clear even at couch distance. */
@Composable
internal fun PlayerGlyph(icon: WpIcon, points: Float, ink: Color) {
    if (icon != WpIcons.play && icon != WpIcons.pause) {
        WpIconView(icon, points, ink)
        return
    }
    if (wp.reduceMotion) FilledGlyph(icon, points, ink)
    else AnimatedContent(icon, transitionSpec = {
        (fadeIn(tween(Motion.QUICK)) + scaleIn(spring(Motion.RESPONSIVE, Motion.SELECTION), 0.72f)) togetherWith
            (fadeOut(tween(Motion.MICRO)) + scaleOut(tween(Motion.MICRO), 0.7f))
    }, label = "Play and pause") { FilledGlyph(it, points, ink) } // i18n-ignore: the animation's debug name
}

@Composable
private fun FilledGlyph(icon: WpIcon, points: Float, ink: Color) {
    Canvas(Modifier.size(points.dp)) {
        val d = size.minDimension
        if (icon == WpIcons.pause) {
            for (x in listOf(0.14f, 0.57f)) drawRoundRect(ink, Offset(x * d, 0.07f * d),
                Size(d * 0.29f, d * 0.86f), CornerRadius(0.08f * d))
        } else {
            drawPath(Path().apply {
                moveTo(d * 0.18f, d * 0.16f)
                quadraticTo(d * 0.18f, 0f, d * 0.33f, d * 0.08f)
                lineTo(d * 0.91f, d * 0.41f)
                quadraticTo(d * 1.06f, d * 0.5f, d * 0.91f, d * 0.59f)
                lineTo(d * 0.33f, d * 0.92f)
                quadraticTo(d * 0.18f, d, d * 0.18f, d * 0.84f)
                close()
            }, ink)
        }
    }
}

@Composable
private fun RoundButton(icon: WpIcon, label: String, size: Int, primary: Boolean = false, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.size(size.dp).semantics { contentDescription = label }.wpTap(i, onClick)
        .background(if (i.hovered || i.focused || i.pressed) c.selected else Color.Transparent, CircleShape),
        contentAlignment = Alignment.Center) {
        PlayerGlyph(icon, size * (if (primary) 0.65f else 0.51f), c.text1)
    }
}

/**
 * The chapter and title beside the bar's tools while the title fits whole there; otherwise the tools take the
 * row below, at its end, so large text never breaks or cuts the title (#73).
 */
@Composable
private fun HeadingOrStack(modifier: Modifier, gap: Dp, heading: @Composable () -> Unit, trailing: @Composable () -> Unit) {
    androidx.compose.ui.layout.Layout(listOf(heading, trailing), modifier) { (head, tail), constraints ->
        val space = gap.roundToPx()
        val width = constraints.maxWidth
        val tools = tail.map { it.measure(androidx.compose.ui.unit.Constraints(maxWidth = width)) }
        val toolWidth = tools.maxOfOrNull { it.width } ?: 0
        val toolHeight = tools.maxOfOrNull { it.height } ?: 0
        val natural = head.maxOfOrNull { it.maxIntrinsicWidth(androidx.compose.ui.unit.Constraints.Infinity) } ?: 0
        val beside = natural + space + toolWidth <= width
        val titles = head.map { it.measure(androidx.compose.ui.unit.Constraints.fixedWidth(if (beside) width - toolWidth - space else width)) }
        val titleHeight = titles.maxOfOrNull { it.height } ?: 0
        val height = if (beside) maxOf(titleHeight, toolHeight) else titleHeight + space + toolHeight
        layout(width, height) {
            if (beside) {
                titles.forEach { it.place(0, (height - it.height) / 2) }
                tools.forEach { it.place(width - it.width, (height - it.height) / 2) }
            } else {
                titles.forEach { it.place(0, 0) }
                tools.forEach { it.place(width - it.width, titleHeight + space) }
            }
        }
    }
}

/**
 * Equal shares of one row while every label fits whole at that width; otherwise a full row each, as at large
 * text on a narrow phone (#73). Each child keeps its own height.
 */
@Composable
private fun ShareOrStack(gap: Dp, content: @Composable () -> Unit) {
    androidx.compose.ui.layout.Layout(content, Modifier.fillMaxWidth()) { measurables, constraints ->
        val space = gap.roundToPx()
        val width = constraints.maxWidth
        val count = measurables.size.coerceAtLeast(1)
        val share = (width - space * (count - 1)) / count
        val shared = measurables.all { it.maxIntrinsicWidth(androidx.compose.ui.unit.Constraints.Infinity) <= share }
        val placed = measurables.map { it.measure(androidx.compose.ui.unit.Constraints.fixedWidth(if (shared) share else width)) }
        val height = if (shared) placed.maxOf { it.height } else placed.sumOf { it.height } + space * (placed.size - 1)
        layout(width, height) {
            var x = 0
            var y = 0
            for (p in placed) {
                p.place(x, y)
                if (shared) x += p.width + space else y += p.height + space
            }
        }
    }
}

@Composable
private fun ActionPill(a: PageAction, modifier: Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(modifier.then(a.focus?.let { Modifier.focusRequester(it) } ?: Modifier).height(48.dp).wpTap(i, a.onClick, role = Role.Button).background(if (i.hovered || i.focused) c.selected else c.fill1, CircleShape).padding(horizontal = 9.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
        WpIconView(a.icon, 17f, c.text1)
        WpText(a.label, 14f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
    }
}

/**
 * The compact glass menu, like tvOS's audio and subtitle menus: a few rows with their current values; a row with
 * choices slides to them in the same small menu, with a way back.
 */
@Composable
internal fun GlassMenu(model: AppModel, rows: List<MenuRow>, onDismiss: () -> Unit, maxHeight: androidx.compose.ui.unit.Dp = 460.dp) {
    val c = wp.colors
    var sub by remember { mutableStateOf<MenuRow?>(null) }
    var lastRow by remember { mutableStateOf(rows.firstOrNull()?.label) }
    val close by rememberUpdatedState(onDismiss)
    val still = wp.reduceMotion
    val tv = wp.isTv
    DisposableEffect(model) {
        val handle: () -> Boolean = { if (sub == null) close() else sub = null; true }
        model.closeOverlay = handle
        onDispose { if (model.closeOverlay === handle) model.closeOverlay = null }
    }
    Box(Modifier.width(if (tv) 550.dp else 320.dp).heightIn(max = maxHeight).pullToDismiss(onDismiss).wpGlass(RoundedCornerShape(24.dp)).pointerInput(Unit) { detectTapGestures { } }) {
        AnimatedContent(sub, transitionSpec = {
            val forward = targetState != null
            if (still || tv) fadeIn(tween(Motion.MICRO)) togetherWith fadeOut(tween(Motion.MICRO))
            else (slideInHorizontally(spring(Motion.SETTLE, Motion.SELECTION)) { if (forward) it / 2 else -it / 2 } + fadeIn(tween(Motion.FADE))) togetherWith
                (slideOutHorizontally(tween(Motion.FADE)) { if (forward) -it / 3 else it / 3 } + fadeOut(tween(Motion.EXIT)))
        }, label = "menu") { open ->
            val anchor = remember { FocusRequester() }
            if (tv) LaunchedEffect(open) { anchor.requestFocus() }
            Column(Modifier.focusProperties {
                if (tv) { left = FocusRequester.Cancel; right = FocusRequester.Cancel }
            }.focusGroup().verticalScroll(rememberScrollState()).padding(vertical = 6.dp)) {
                if (open == null) {
                    for (r in rows) MenuLine(r.label, r.value, r.icon, chevron = r.choices != null, anchor = anchor.takeIf { r.label == lastRow }) {
                        lastRow = r.label
                        if (r.choices != null) sub = r else { r.onClick?.invoke(); onDismiss() }
                    }
                } else {
                    MenuLine(open.label, null, WpIcons.chevronLeft, bold = true, anchor = anchor) { sub = null }
                    Box(Modifier.fillMaxWidth().padding(horizontal = 14.dp).height(1.dp).background(c.text1.copy(alpha = 0.1f)))
                    val choices = rows.firstOrNull { it.label == open.label }?.choices ?: open.choices
                    for (ch in choices?.invoke().orEmpty()) {
                        if (ch.header) WpText(ch.label.uppercase(), if (tv) 20f else 12f, c.text3, Modifier.padding(start = 18.dp, top = 12.dp, bottom = 2.dp), weight = FontWeight.SemiBold, maxLines = 1)
                        else MenuLine(ch.label, null, if (ch.on) WpIcons.check else null, check = true) { ch.pick() }
                    }
                }
            }
        }
    }
}

@Composable
private fun MenuLine(label: String, value: String?, icon: WpIcon?, chevron: Boolean = false, bold: Boolean = false, check: Boolean = false, anchor: FocusRequester? = null, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val tv = wp.isTv
    val ink = if (i.focused) c.textOnPrimary else c.text1
    val secondary = if (i.focused) ink else c.text2
    val size = if (tv) 28f else 16f
    Row(Modifier.fillMaxWidth().padding(horizontal = if (tv) 14.dp else 6.dp, vertical = if (tv) 3.dp else 0.dp)
        .then(if (anchor != null) Modifier.focusRequester(anchor) else Modifier)
        .wpTap(i, onClick).clip(RoundedCornerShape(16.dp)).background(if (i.focused) c.primary else Color.Transparent)
        .heightIn(min = if (tv) 64.dp else 48.dp).padding(horizontal = if (tv) 22.dp else 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        if (check) Box(Modifier.size((size + 3).dp), contentAlignment = Alignment.Center) { icon?.let { WpIconView(it, size, ink) } }
        else icon?.let { WpIconView(it, size + 2, ink) }
        WpText(label, size, ink, Modifier.weight(1f), weight = if (bold || i.focused) FontWeight.SemiBold else FontWeight.Normal, maxLines = 2)
        value?.let { WpText(it, size, secondary, Modifier.widthIn(max = if (tv) 190.dp else 126.dp), maxLines = 1) }
        if (chevron) WpIconView(WpIcons.chevronRight, size, secondary)
    }
}

/** The same modes and commands at couch distance. Each row has a single unambiguous first target. */
@Composable
internal fun RemotePlayer(
    model: AppModel, mode: ReadMode, title: String, chapter: String?, choose: (ReadMode) -> Unit, progress: Float,
    left: String?, right: String?, display: List<MenuRow>, transport: Transport? = null, speed: String? = null,
    onSpeed: (() -> Unit)? = null, actions: List<PageAction> = emptyList(), more: List<MenuRow> = emptyList(), note: String? = null, target: SeekTarget? = null,
    onTransportFocus: (Boolean) -> Unit = {},
    /** The action that takes focus first, such as the one a closed panel was opened from. */
    focusAction: String? = null,
    /** "42% · 6 min": the chapter only, beside the line when "Show progress in the player" is on (#73). */
    brief: String? = null,
    /** A state the bar always shows beside the line, such as the sleep timer. */
    status: String? = null,
) {
    val c = wp.colors
    val main = remember { FocusRequester() }
    // Down to the line shows the chapter's and the book's progress for a moment (#73).
    var progressShown by remember { mutableStateOf(false) }
    LaunchedEffect(progressShown) { if (progressShown) { kotlinx.coroutines.delay(PROGRESS_SHOWN); progressShown = false } }
    var depth by remember { mutableStateOf(0) }
    val density = androidx.compose.ui.platform.LocalDensity.current
    val gear = remember { FocusRequester() }
    val options = remember { FocusRequester() }
    val lastAction = remember { FocusRequester() }
    val switch = remember { FocusRequester() }
    var menu by remember { mutableStateOf<String?>(null) }
    var restore by remember { mutableStateOf(main) }
    LaunchedEffect(menu) { if (menu == null) restore.requestFocus() }
    val locked = menu != null
    val rail = remember { FocusRequester() }
    var seeking by remember { mutableStateOf(false) }
    val layers = playerLayers(seeking)
    val still = wp.reduceMotion
    Box(Modifier.fillMaxSize().onPreviewKeyEvent { e ->
        if (e.type == KeyEventType.KeyDown && e.key == Key.MediaPlayPause && transport != null && !seeking) {
            if (locked) menu = null
            transport.onPlay()
            true
        } else false
    }) {
        // Page runs under the controls. Focus and Listen already reserve clear space for them.
        if (mode == ReadMode.PAGE) Box(Modifier.fillMaxSize().background(Brush.verticalGradient(
            0f to Color.Transparent, 0.40f to Color.Transparent, 0.61f to c.canvas.copy(alpha = 0.97f), 1f to c.canvas)))
        if (model.style.value.ambient) PlayerLight(model)
        Box(Modifier.fillMaxSize().padding(horizontal = 92.dp, vertical = 60.dp)) {
            val compact = model.style.value.compactPlayer
            AnimatedVisibility(progressShown && menu == null, Modifier.align(Alignment.BottomStart)
                .padding(bottom = with(density) { depth.toDp() } + 24.dp),
                enter = fadeIn(tween(if (still) Motion.MICRO else Motion.QUICK)), exit = fadeOut(tween(if (still) Motion.MICRO else Motion.EXIT))) {
                ProgressPopover(left, right, tv = true)
            }
            Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth().onSizeChanged { depth = it.height }) {
                // Title to the left, remote actions to the right, track below. Only focus gets a bright fill.
                val row = Modifier.focusProperties {
                    up = FocusRequester.Cancel
                    down = rail
                }
                Row(layers.bottom.fillMaxWidth().focusGroup(), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(if (compact) 14.dp else 20.dp)) {
                    Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(18.dp),
                        verticalAlignment = Alignment.CenterVertically) {
                        if (model.style.value.playerArt && !compact) PlayerArt(model, 70)
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            chapter?.let { WpText(it, if (compact) 23f else 26f, c.text2, weight = FontWeight.Medium, maxLines = 1) }
                            WpText(title, if (compact) 40f else 52f, c.text1, Modifier.fillMaxWidth(),
                                maxLines = if (compact) 1 else 2, lineHeight = 1.06f, weight = FontWeight.Bold, letterSpacing = -1.3f)
                        }
                    }
                    if (transport != null) {
                        RemoteKey(stringResource(Res.string.reader_chrome_back_sentence), WpIcons.rotateCcw, row, locked = locked, action = transport.onBack)
                        RemoteKey(stringResource(if (transport.playing) Res.string.reader_playback_pause else Res.string.reader_chrome_play), if (transport.playing) WpIcons.pause else WpIcons.play,
                            row.focusRequester(main).onFocusChanged { onTransportFocus(it.isFocused) }, locked = locked, large = true, action = transport.onPlay)
                        RemoteKey(stringResource(Res.string.reader_chrome_ahead_sentence), WpIcons.rotateCw, row, locked = locked, action = transport.onAhead)
                    }
                    Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(if (compact) 14.dp else 20.dp, Alignment.End),
                        verticalAlignment = Alignment.CenterVertically) {
                        if (speed != null && onSpeed != null) RemoteKey(speed, null, row, locked = locked, action = onSpeed)
                        // The same keys as on touch, in every mode: More, then Display (#73).
                        if (more.isNotEmpty()) RemoteKey(stringResource(Res.string.reader_chrome_more), WpIcons.ellipsis, row.focusRequester(options).focusProperties { this.left = lastAction }, locked = locked) {
                            restore = options; menu = "more"
                        }
                        RemoteKey(stringResource(Res.string.reader_display), WpIcons.type, row.focusRequester(gear), locked = locked) {
                            restore = gear; menu = "display"
                        }
                    }
                }
                Spacer(Modifier.height(if (compact) 10.dp else 20.dp))
                Box(layers.timeline) {
                    RemoteTimeline(model, progress, target, main, rail, locked,
                        note ?: status ?: if (model.style.value.playerProgress) brief ?: percent(progress) else null,
                        { progressShown = it }, above = if (transport != null) main else gear, below = if (transport != null) switch else main) { seeking = it }
                }
                Spacer(Modifier.height(if (compact) 12.dp else 24.dp))
                Row(layers.top.fillMaxWidth().focusGroup(), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    val lower = Modifier.focusProperties {
                        up = rail
                    }
                    for (m in ReadMode.entries) {
                        RemoteKey(m.label, null, lower.then(if (m == mode) Modifier.focusRequester(switch) else Modifier),
                            selected = m == mode, locked = locked) { if (m != mode) choose(m) }
                    }
                    if (actions.isNotEmpty()) Spacer(Modifier.weight(1f))
                    actions.forEachIndexed { index, item ->
                        RemoteKey(item.label, item.icon, lower
                            .then(if (index == actions.lastIndex) Modifier.focusRequester(lastAction)
                                .focusProperties { this.right = if (more.isNotEmpty()) options else gear } else Modifier)
                            .then(if (item.label == focusAction || focusAction == null && index == 0) Modifier.focusRequester(main) else Modifier),
                            locked = locked, showLabel = true, action = item.onClick)
                    }
                }
            }
            if (menu != null) {
                Box(Modifier.fillMaxSize().background(Brush.horizontalGradient(0f to c.canvas.copy(alpha = 0.12f), 0.62f to c.canvas.copy(alpha = 0.39f), 1f to c.canvas.copy(alpha = 0.52f))))
                val reveal = remember { Animatable(if (still) 1f else 0f) }
                LaunchedEffect(still) {
                    if (still) reveal.snapTo(1f) else reveal.animateTo(1f, spring(Motion.SETTLE, Motion.SELECTION))
                }
                Box(Modifier.align(Alignment.BottomEnd).padding(bottom = if (compact) 274.dp else 326.dp)
                    .graphicsLayer {
                        transformOrigin = TransformOrigin(1f, 1f)
                        alpha = reveal.value.coerceIn(0f, 1f)
                        scaleX = 0.86f + reveal.value * 0.14f
                        scaleY = scaleX
                    }) {
                    GlassMenu(model, if (menu == "more") more else display, { menu = null }, 610.dp)
                }
            }
        }
    }
}

@Composable
private fun RemoteKey(label: String, icon: WpIcon?, modifier: Modifier, locked: Boolean, selected: Boolean? = null,
                      large: Boolean = false, showLabel: Boolean = false, action: () -> Unit) {
    val i = rememberInteraction()
    val c = wp.colors
    val ink = if (i.focused) c.textOnPrimary else c.text1
    val dimension = if (large) 92.dp else 76.dp
    Row(modifier.focusProperties { canFocus = !locked }.semantics {
        if (!showLabel && icon != null) contentDescription = label
        if (selected != null) this.selected = selected
    }.wpTap(i, if (locked) null else action).height(if (selected != null) 70.dp else dimension)
        .then(when {
            i.focused -> Modifier.clip(CircleShape).background(c.primary)
            selected != null -> Modifier.clip(CircleShape).background(if (selected) c.selected else c.fill1)
            else -> Modifier.background(if (icon == null) Color.Transparent else c.fill1, CircleShape)
        })
        .then(if (showLabel || icon == null) Modifier.padding(horizontal = 32.dp) else Modifier.width(dimension)),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally)) {
        icon?.let { PlayerGlyph(it, if (large) 44f else if (showLabel) 30f else 34f, ink) }
        if (showLabel || icon == null) WpText(label, 29f, ink, weight = FontWeight.SemiBold, maxLines = 1)
    }
}

/**
 * A page control the player's bar has drawn over (#73). The bar takes the taps there and nearly hides it, so it
 * leaves the screen reader and keyboard too, and only while it is covered: nothing reachable lies under the bar.
 */
@Composable
internal fun Modifier.underBar(covered: Float): Modifier {
    var under by remember { mutableStateOf(false) }
    if (covered <= 0f) under = false
    return this.onGloballyPositioned { c ->
        val root = c.findRootCoordinates().size.height
        under = covered > 0f && c.boundsInRoot().bottom > root - covered
    }.then(if (under) Modifier.clearAndSetSemantics { }.focusProperties { onEnter = { cancelFocusChange() } } else Modifier)
}
