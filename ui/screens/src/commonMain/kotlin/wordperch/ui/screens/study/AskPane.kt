package wordperch.ui.screens.study

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpCompact
import wordperch.ui.kit.WpText
import wordperch.ui.kit.pullToDismiss
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import wordperch.ui.kit.LocalBackLayers
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.kit.LocalSheetDismiss
import wordperch.ui.kit.WpModal
import wordperch.ui.screens.AppModel
import wordperch.ui.tokens.Device
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_close
import wordperch.ui.screens.resources.study_ask_about
import wordperch.ui.screens.resources.study_ask_about_this_book
import wordperch.ui.screens.resources.study_open
import wordperch.ui.screens.i18n.stringResource

/**
 * Ask beside an open book (F-16). On a wide screen it docks beside the page (right on the web, left on a tablet,
 * where the hand that holds it is) or floats over it; on a phone it is a sheet over the lower page. Any of them
 * can shrink to a bar that keeps the conversation, and Close or Back ends it.
 */
@Composable
internal fun ReaderWithAsk(model: AppModel, readerNow: @Composable () -> Unit) {
    // Leaving the book ends the conversation beside it.
    DisposableEffect(Unit) { onDispose { model.askPane = null } }
    val pane = model.askPane
    if (model.isTv) { readerNow(); return }
    val c = wp.colors
    val device = wp.device
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val canDock = maxWidth >= 840.dp
        val tall = maxHeight
        val mode = when {
            model.askPaneMode == "bar" -> "bar"
            !canDock -> "sheet"
            else -> model.askPaneMode
        }
        // A single composition slot owns the reader in every layout. Moving the reader
        // into a new subcomposition here restarts the opening mode and loses its anchor.
        val docked = pane != null && mode == "docked"
        val leading = device == Device.TABLET
        val panelWidth = (maxWidth * 0.37f).coerceIn(340.dp, 440.dp)
        val inset = if (docked) panelWidth + 1.dp else 0.dp
        Box(Modifier.fillMaxSize().padding(
            start = if (leading) inset else 0.dp,
            end = if (leading) 0.dp else inset,
        )) { readerNow() }
        if (pane == null) return@BoxWithConstraints
        val host = AskPaneHost(close = { model.askPane = null }, mode = mode, setMode = model::askPaneMode, canDock = canDock)
        // The conversation moves between the layouts, and stays composed but out of sight while minimised,
        // so docking, floating or shrinking it never loses the answer.
        val conversation = remember(pane) {
            movableContentOf { h: AskPaneHost ->
                CompositionLocalProvider(LocalAskPane provides h) {
                    val chats = model.aiChats
                    if (chats != null) WpCompact { wordperch.ui.screens.ai.PaneChat(model, chats, pane, h) }
                    else WpCompact { AskBookScreen(model, AskBook(pane.bookId, pane.title), pane.question) }
                }
            }
        }
        val ask: @Composable () -> Unit = { conversation(host) }
        val about = if (pane.title.isBlank()) stringResource(Res.string.study_ask_about_this_book) else stringResource(Res.string.study_ask_about, pane.title)
        val edge = Modifier.pullToDismiss { model.askPane = null }.semantics { paneTitle = about }
        val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
        when (mode) {
            "docked" -> {
                val side = if (leading) Alignment.CenterStart else Alignment.CenterEnd
                Box(Modifier.align(side).width(inset).fillMaxHeight().background(c.hairline)) {
                    // The pane's background runs edge to edge; the conversation and its field stay clear of
                    // the status bar, the screen edge and the keyboard.
                    Box(edge.align(side).width(panelWidth).fillMaxHeight().background(c.canvas)
                        .windowInsetsPadding(safe.only(WindowInsetsSides.Vertical + if (leading) WindowInsetsSides.Start else WindowInsetsSides.End))
                        .imePadding()) { ask() }
                }
            }
            "floating" -> Box(Modifier.fillMaxSize()) {
                // Under the reader's header and clear of its controls at the bottom.
                Box(edge.align(Alignment.TopEnd).padding(top = 80.dp, end = 24.dp).width(420.dp).height((tall - 240.dp).coerceIn(320.dp, 720.dp))
                    .shadow(24.dp, RoundedCornerShape(20.dp)).clip(RoundedCornerShape(20.dp)).background(c.canvas)
                    .border(1.dp, c.hairline, RoundedCornerShape(20.dp))) { ask() }
            }
            // The phone's sheet follows the kit's modal: the same scrim, swipe and Back, its background down to the
            // bottom edge and the follow-up field above the home indicator and the keyboard.
            "sheet" -> WpModal(host.close) {
                Box(Modifier.pullToDismiss(LocalSheetDismiss.current).semantics { paneTitle = about }
                    .fillMaxWidth().height(tall * 0.72f)
                    .shadow(24.dp, RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp))
                    .clip(RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp)).background(c.canvas)
                    .windowInsetsPadding(safe.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom))) { ask() }
            }
            else -> Box(Modifier.fillMaxSize()) {
                // Out of sight, the conversation holds no Back step: Back reaches what is on screen.
                Box(Modifier.size(0.dp).clipToBounds().clearAndSetSemantics { }) {
                    CompositionLocalProvider(LocalBackLayers provides null) { ask() }
                }
                Row(
                    edge.align(Alignment.TopCenter).padding(top = 80.dp, start = 16.dp, end = 16.dp).widthIn(max = 520.dp).fillMaxWidth()
                        .shadow(12.dp, RoundedCornerShape(28.dp)).clip(RoundedCornerShape(28.dp)).background(c.glassNav)
                        .padding(start = 20.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    WpText(about, 15f, c.text1, Modifier.weight(1f), maxLines = 1)
                    WpButton(stringResource(Res.string.study_open), { model.askPaneMode(if (canDock) (model.platform.store.get("ask.pane") ?: "docked") else "docked") },
                        kind = ButtonKind.SECONDARY, compact = true)
                    WpButton(stringResource(Res.string.common_close), { model.askPane = null }, kind = ButtonKind.DIMMED, compact = true)
                }
            }
        }
    }
}
