package wordperch.ui.kit

import org.jetbrains.compose.resources.stringResource
import wordperch.ui.kit.resources.Res
import wordperch.ui.kit.resources.kit_discard
import androidx.compose.foundation.background
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/**
 * The layers open above a screen: a sheet, a page inside a sheet, an unsaved-changes prompt. Back,
 * Escape, a tap on the scrim and a downward swipe each close one of them, the innermost first.
 * The app consults these before a screen's own Back step.
 */
class BackLayers {
    private class Layer(val take: () -> Boolean, val wants: () -> Boolean)

    private val layers = ArrayList<Layer>()

    /**
     * Opens a layer above the others. [take] returns false to let the press through; call the result to remove it.
     * [wants] says, without acting, whether [take] would take a press now.
     */
    fun open(wants: () -> Boolean = { true }, take: () -> Boolean): () -> Unit {
        val layer = Layer(take, wants)
        layers += layer
        return { layers -= layer }
    }

    /** Lets the innermost layer that wants the press take it. False when none does. */
    fun back(): Boolean = layers.toList().asReversed().any { it.take() }

    /** Whether Back would close a layer now rather than leave the screen, as a back swipe needs to know first. */
    fun wantsBack(): Boolean = layers.any { it.wants() }

    /** How many sheets ([WpModal]) are open. While any is, nothing outside them takes a touch or focus. */
    var sheets by mutableIntStateOf(0)
        internal set

    /** The control activated last ([wpTap]): the one a sheet opening now was opened from. */
    internal var launcher: FocusRequester? = null

    /** The screen showing, as the app names it. A sheet closed by leaving it returns focus nowhere. */
    var place: Any? = null

    /** Where focus goes once the sheet that just closed has gone, and the screen it was opened on ([ReturnFocus]). */
    internal var returnTo by mutableStateOf<Pair<FocusRequester, Any?>?>(null)
}

/**
 * On a remote, focus returns to the control a sheet was opened from once the sheet closes, as tvOS
 * and Google TV do. Composed once by the app, beside its [LocalBackLayers].
 */
@Composable
fun ReturnFocus(layers: BackLayers, place: Any?) {
    SideEffect { layers.place = place }
    val target = layers.returnTo ?: return
    LaunchedEffect(target) {
        // The sheet leaves the composition first; the screen beneath takes focus a frame later.
        withFrameNanos { }
        // A row that closed the sheet by opening another screen keeps the focus that screen gives.
        if (layers.place == target.second) runCatching { target.first.requestFocus() }
        if (layers.returnTo === target) layers.returnTo = null
    }
}

/** The app's [BackLayers]. Null outside the app, where a sheet's own callbacks are the only way out. */
val LocalBackLayers = staticCompositionLocalOf<BackLayers?> { null }

/**
 * One layer for as long as this is composed, registered at the first composition so a page inside a
 * sheet always sits above the sheet. While [active] is false, presses pass to the layer below. A null
 * [onBack] holds the press without closing anything, as while an approval is under way.
 */
@Composable
fun BackLayer(active: Boolean = true, onBack: (() -> Unit)?) {
    val layers = LocalBackLayers.current ?: return
    val on by rememberUpdatedState(active)
    val step by rememberUpdatedState(onBack)
    DisposableEffect(layers) {
        val close = layers.open({ on }) { if (on) { step?.invoke(); true } else false }
        onDispose(close)
    }
}

/** Where every sheet sits: docked to a phone's bottom edge, at the right of a TV, centred elsewhere. */
val sheetAlignment: Alignment
    @Composable get() = when { wp.isPhone -> Alignment.BottomCenter; wp.isTv -> Alignment.CenterEnd; else -> Alignment.Center }

/**
 * Kit "Modal": the one way a sheet opens over a screen.
 *
 * - A scrim keeps touches off the screen beneath. Tapping it, swiping the sheet down, Back and Escape
 *   all take the same single step back ([LocalSheetDismiss]), so a page inside the sheet or an
 *   unsaved-changes prompt is closed before the sheet.
 * - On a phone the sheet reaches the bottom and side edges and pads its own controls clear of the home
 *   indicator and cutouts ([WpSheet]); only the status bar is kept clear here. Elsewhere the whole
 *   sheet stays inside the safe area. The keyboard pushes the sheet up on every device.
 *
 * [onClose] closes the sheet and is registered as its Back layer. Leave it null when the screen's own
 * Back step already closes it. [hold] keeps the sheet open through every gesture and key, for an
 * approval or request that is under way. [dim] lightens the scrim where the screen beneath should stay
 * readable (the page behind the reader's sheets); Reduce Transparency still makes it solid.
 */
@Composable
fun WpModal(
    onClose: (() -> Unit)?,
    modifier: Modifier = Modifier,
    hold: Boolean = false,
    dim: Float? = null,
    content: @Composable BoxScope.() -> Unit,
) {
    // A clear scrim (0) still catches taps, as while a sheet is about to appear.
    val scrim = wp.colors.scrim.let { if (dim == null || dim > 0f && wp.a11y.solid) it else it.copy(alpha = dim) }
    val outer = LocalSheetDismiss.current
    val close by rememberUpdatedState(onClose)
    // Without the app's Back (a catalog card, a test), a gesture closes the sheet directly.
    val step: (() -> Unit)? = if (hold) null else outer ?: onClose
    if (onClose != null || hold) BackLayer { if (!hold) close?.invoke() }
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    val tap by rememberUpdatedState(step)
    val layers = LocalBackLayers.current
    val tv = wp.isTv
    DisposableEffect(layers) {
        if (layers == null) return@DisposableEffect onDispose { }
        layers.sheets++
        // Taken once, as the sheet opens: the control that was just activated opened it.
        val from = layers.launcher.also { layers.launcher = null }
        val at = layers.place
        onDispose {
            layers.sheets--
            if (tv && from != null) layers.returnTo = from to at
        }
    }
    Box(Modifier.fillMaxSize().background(scrim).pointerInput(Unit) {
        // Every touch stops here. TV has no pointer; its remote's Back is the way out.
        detectTapGestures { tap?.invoke() }
    })
    // On a remote, focus moves into the sheet as it opens (a sheet that focuses its own first row wins).
    val entry = remember { FocusRequester() }
    if (wp.isTv) LaunchedEffect(Unit) { runCatching { entry.requestFocus() } }
    Box(
        Modifier.fillMaxSize()
            .windowInsetsPadding(if (wp.isPhone) safe.only(WindowInsetsSides.Top) else safe)
            .imePadding().then(modifier)
            // Focus stays in the sheet: a remote or Tab never lands on the screen behind it.
            .focusRequester(entry).focusProperties { onExit = { cancelFocusChange() } }.focusGroup(),
        contentAlignment = sheetAlignment,
    ) {
        CompositionLocalProvider(LocalSheetDismiss provides step) { content() }
    }
}

/** Unsaved writing in a sheet: while there is some, Back asks before the sheet can close. */
class DraftGuard internal constructor() {
    /** The discard question is showing. */
    var asking by mutableStateOf(false)
}

/**
 * Guards a draft for as long as [dirty]. The first Back (or Escape, scrim tap or swipe) shows the
 * question from [DraftPrompt]; another Back keeps writing. Only Discard throws the draft away.
 */
@Composable
fun rememberDraftGuard(dirty: Boolean): DraftGuard {
    val guard = remember { DraftGuard() }
    LaunchedEffect(dirty) { if (!dirty) guard.asking = false }
    BackLayer(active = dirty) { guard.asking = !guard.asking }
    return guard
}

/** The question a [DraftGuard] asks, at the top of its sheet. */
@Composable
fun DraftPrompt(guard: DraftGuard, question: String, keep: String, onDiscard: () -> Unit) {
    if (!guard.asking) return
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    Column(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(question, if (wp.isTv) 26f else 17f, wp.colors.text1, weight = FontWeight.SemiBold)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            WpButton(keep, { guard.asking = false }, Modifier.focusRequester(focus), compact = true)
            WpButton(stringResource(Res.string.kit_discard), onDiscard, kind = ButtonKind.SECONDARY, compact = true)
        }
    }
}
