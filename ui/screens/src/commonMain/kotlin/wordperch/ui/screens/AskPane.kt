package wordperch.ui.screens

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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.getValue
import androidx.compose.foundation.layout.size
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpCompact
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.tokens.Device

/**
 * Ask beside an open book (F-16). On a wide screen it docks beside the page (right on the web, left on a tablet,
 * where the hand that holds it is) or floats over it; on a phone it is a sheet over the lower page. Any of them
 * can shrink to a bar that keeps the conversation, and Close or Back ends it.
 */
@Composable
internal fun ReaderWithAsk(model: AppModel, readerNow: @Composable () -> Unit) {
    // The page keeps its place as Ask docks, floats or shrinks around it.
    val current by rememberUpdatedState(readerNow)
    val reader = remember { movableContentOf { current() } }
    // Leaving the book ends the conversation beside it.
    DisposableEffect(Unit) { onDispose { model.askPane = null } }
    val pane = model.askPane
    if (pane == null || model.isTv) { reader(); return }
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
        val host = AskPaneHost(close = { model.askPane = null }, mode = mode, setMode = model::askPaneMode, canDock = canDock)
        // The conversation moves between the layouts, and stays composed but out of sight while minimised,
        // so docking, floating or shrinking it never loses the answer.
        val conversation = remember(pane) {
            movableContentOf { h: AskPaneHost ->
                CompositionLocalProvider(LocalAskPane provides h) {
                    WpCompact { AskBookScreen(model, AskBook(pane.bookId, pane.title), pane.question) }
                }
            }
        }
        val ask: @Composable () -> Unit = { conversation(host) }
        val edge = Modifier.semantics { paneTitle = "Ask about ${pane.title.ifBlank { "this book" }}" }
        when (mode) {
            "docked" -> {
                val left = device == Device.TABLET
                Row(Modifier.fillMaxSize()) {
                    if (left) Box(edge.width(400.dp).fillMaxHeight().background(c.canvas)) { ask() }
                    if (left) Box(Modifier.width(1.dp).fillMaxHeight().background(c.hairline))
                    Box(Modifier.weight(1f).fillMaxHeight()) { reader() }
                    if (!left) Box(Modifier.width(1.dp).fillMaxHeight().background(c.hairline))
                    if (!left) Box(edge.width(400.dp).fillMaxHeight().background(c.canvas)) { ask() }
                }
            }
            "floating" -> Box(Modifier.fillMaxSize()) {
                reader()
                // Under the reader's header and clear of its controls at the bottom.
                Box(edge.align(Alignment.TopEnd).padding(top = 80.dp, end = 24.dp).width(420.dp).height((tall - 240.dp).coerceIn(320.dp, 720.dp))
                    .shadow(24.dp, RoundedCornerShape(20.dp)).clip(RoundedCornerShape(20.dp)).background(c.canvas)
                    .border(1.dp, c.hairline, RoundedCornerShape(20.dp))) { ask() }
            }
            "sheet" -> Box(Modifier.fillMaxSize()) {
                reader()
                Box(edge.align(Alignment.BottomCenter).fillMaxWidth().height(tall * 0.72f)
                    .shadow(24.dp, RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp))
                    .clip(RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp)).background(c.canvas)) { ask() }
            }
            else -> Box(Modifier.fillMaxSize()) {
                reader()
                Box(Modifier.size(0.dp).clipToBounds().clearAndSetSemantics { }) { ask() }
                Row(
                    edge.align(Alignment.TopCenter).padding(top = 80.dp, start = 16.dp, end = 16.dp).widthIn(max = 520.dp).fillMaxWidth()
                        .shadow(12.dp, RoundedCornerShape(28.dp)).clip(RoundedCornerShape(28.dp)).background(c.glassNav)
                        .padding(start = 20.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    WpText("Ask about ${pane.title.ifBlank { "this book" }}", 15f, c.text1, Modifier.weight(1f), maxLines = 1)
                    WpButton("Open", { model.askPaneMode(if (canDock) (model.platform.store.get("ask.pane") ?: "docked") else "docked") },
                        kind = ButtonKind.SECONDARY, compact = true)
                    WpButton("Close", { model.askPane = null }, kind = ButtonKind.DIMMED, compact = true)
                }
            }
        }
    }
}
