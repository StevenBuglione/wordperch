package wordperch.ui.catalog.preview

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import org.jetbrains.compose.resources.ExperimentalResourceApi
import org.jetbrains.compose.resources.decodeToImageBitmap
import wordperch.ui.kit.*
import wordperch.ui.tokens.Mode

@OptIn(ExperimentalResourceApi::class)
internal val panorama by lazy {
    checkNotNull(Conversation::class.java.getResourceAsStream("/river-gate-wide.jpg"))
        .use { it.readBytes() }.decodeToImageBitmap()
}

/** One book, two levels of contrast. Keep the artwork mounted as a question becomes an answer. */
@Composable
internal fun BookStage(c: Conversation, illustrated: Boolean, content: @Composable () -> Unit) {
    val glass = rememberWpGlass()
    val landing = !c.lab.visible && c.surface == Surface.ASK && c.panel == null && !c.typing
    val paper = wp.mode == Mode.PAPER
    val useArt = illustrated && !paper
    val light by animateFloatAsState(if (landing) 1f else if (wp.isTv) .083f else .052f,
        tween(if (wp.reduceMotion) 0 else 540), label = "Book light")
    Box(Modifier.fillMaxSize()) {
        Box(Modifier.fillMaxSize().wpGlassSource(glass).background(canvas)) {
            Box(Modifier.fillMaxSize().graphicsLayer { alpha = light }) {
                if (useArt) {
                    val portrait = view == Viewport.PAD
                    Image(panorama, null, Modifier.fillMaxWidth().fillMaxHeight(if (portrait) .78f else 1f),
                        alignment = if (portrait) Alignment.Center else Alignment.CenterEnd, contentScale = ContentScale.Crop)
                    Box(Modifier.fillMaxSize().background(Brush.horizontalGradient(0f to canvas.copy(.80f),
                        .34f to canvas.copy(.48f), .70f to Color.Transparent)))
                    Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0f to canvas.copy(.32f),
                        .22f to Color.Transparent, .51f to canvas.copy(.11f), (if (portrait) .78f else .97f) to canvas)))
                } else {
                    WpAmbientBackdrop(rememberAmbient(cover), Modifier.fillMaxSize())
                    if (paper) Spacer(Modifier.fillMaxSize().background(canvas.copy(.28f)))
                    if (landing && c.link != PhoneLink.INVITED) Cover(when { wp.isTv -> 395; view.wide -> 242; else -> 182 },
                        Modifier.align(Alignment.CenterEnd).padding(end = if (wp.isTv) 205.dp else 80.dp, bottom = 86.dp))
                }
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
        Cover(if (tv) 65 else 34)
        Column {
            WpText(BOOK, if (tv) 38f else 22f, ink, book = true, weight = FontWeight.Medium)
            WpText(c.scope, if (tv) 25f else 14f, wp.colors.text2)
        }
    }
}

@Composable
internal fun StageTitle(c: Conversation) {
    val tv = wp.isTv
    val title = if (tv) 112f else if (view.wide) 74f else 57f
    WpText(BOOK, title, ink, weight = FontWeight.Medium, book = true, letterSpacing = -1.5f)
    val label = if (tv) 30f else 19f
    val target = if (tv) Modifier else Modifier.action("Reading context") { c.panel = Panel.SCOPE }
    Row(target.heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        WpIconView(WpIcons.bookOpen, label, gold)
        WpText(c.scope, label, wp.colors.text2)
        if (!tv) WpIconView(WpIcons.chevronDown, 17f, dim)
    }
}
