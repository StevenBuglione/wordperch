package wordperch.ui.catalog.preview

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*

/** One book, two levels of contrast. Keep the cover light mounted as a question becomes an answer. */
@Composable
internal fun BookStage(c: Conversation, content: @Composable () -> Unit) {
    val glass = rememberWpGlass()
    val landing = !c.lab.visible && c.surface == Surface.ASK && c.panel == null && !c.typing
    val light by animateFloatAsState(if (landing) 1f else if (wp.isTv) .083f else .052f,
        tween(if (wp.reduceMotion) 0 else 540), label = "Book light")
    Box(Modifier.fillMaxSize()) {
        Box(Modifier.fillMaxSize().wpGlassSource(glass).background(canvas)) {
            Box(Modifier.fillMaxSize().graphicsLayer { alpha = light }) {
                CoverLight(c.journey.book, false)
            }
        }
        CompositionLocalProvider(LocalGlass provides glass) { content() }
    }
}

private val destinations = listOf(
    NavTab("home", "Home", WpIcons.house) to Panel.HOME,
    NavTab("library", "Library", WpIcons.bookOpen) to Panel.LIBRARY,
    NavTab("chats", "Chats", WpIcons.messageCircle) to Panel.HISTORY,
    NavTab("notes", "Notebook", WpIcons.notebookPen) to Panel.NOTE,
)

@Composable
internal fun StageNav(c: Conversation) {
    WpNavPill(destinations.map { it.first }, "chats", { id ->
        c.goToTab(destinations.first { it.first.id == id }.second)
    }, Modifier.wpGlass(pill, GlassTint.CLEAR))
}

@Composable
internal fun BookIdentity(c: Conversation, modifier: Modifier = Modifier) {
    val tv = wp.isTv
    Row(modifier, verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (tv) 22.dp else 12.dp)) {
        Jacket(c.journey.book, if (tv) 65 else 34)
        Column {
            WpText(titles[c.journey.book], if (tv) 38f else 22f, ink, book = true, weight = FontWeight.Medium)
            WpText(c.scope, if (tv) 25f else 14f, wp.colors.text2)
        }
    }
}

@Composable
internal fun StageTitle(c: Conversation) {
    val tv = wp.isTv
    val title = if (tv) 112f else if (view.wide) 74f else 57f
    WpText(titles[c.journey.book], title, ink, weight = FontWeight.Medium, book = true, letterSpacing = -1.5f)
    val label = if (tv) 30f else 19f
    val target = if (tv) Modifier else Modifier.action("Reading context") { c.panel = Panel.SCOPE }
    Row(target.heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        WpIconView(WpIcons.bookOpen, label, gold)
        WpText(c.scope, label, wp.colors.text2)
        if (!tv) WpIconView(WpIcons.chevronDown, 17f, dim)
    }
}
