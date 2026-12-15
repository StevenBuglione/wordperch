package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.jetbrains.compose.resources.ExperimentalResourceApi
import org.jetbrains.compose.resources.decodeToImageBitmap
import wordperch.ui.kit.*
import wordperch.ui.tokens.Mode

internal val gold @Composable get() = if (wp.mode == Mode.PAPER) Color(0xff904609) else Color(0xffffcb78)
internal val ink @Composable get() = wp.colors.text1
internal val dim @Composable get() = if (wp.mode == Mode.PAPER) Color(0xff6e655d) else Color(0xffb3b2b6)
internal val canvas @Composable get() = if (wp.mode == Mode.PAPER) Color(0xfffcf9f5) else Color(0xff09090b)
internal val sheet @Composable get() = if (wp.mode == Mode.PAPER) Color(0xfff5f1eb) else Color(0xff19191b)
internal val tile @Composable get() = if (wp.mode == Mode.PAPER) Color(0xffece6df) else Color(0xff242426)
internal val hairline @Composable get() = ink.copy(alpha = .12f)
internal val pill = RoundedCornerShape(50)
internal val menu = WpIcon("chats", listOf("M3 8h18", "M3 16h11"))
internal val adjust = WpIcon("voice-settings", listOf("M2 7h10m6 0h4M2 17h4m6 0h10", "M18 7a3 3 0 1 1-6 0 3 3 0 1 1 6 0", "M12 17a3 3 0 1 1-6 0 3 3 0 1 1 6 0"))
internal val expand = WpIcon("expand", listOf("M14 4h6v6M10 20H4v-6M20 4l-6 6M4 20l6-6"))
internal val keyboard = WpIcon("keyboard", listOf("M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2", "M6 9h.1M10 9h.1M14 9h.1M18 9h.1M6 12h.1M10 12h.1M14 12h.1M18 12h.1M9 15h6"))

/** Use the kit's press spring and TV focus scale for both small targets and rows. */
@Composable
internal fun Modifier.action(label: String, shape: Shape = pill, initial: Boolean = false, click: () -> Unit): Modifier {
    val interaction = rememberInteraction()
    val focus = remember { FocusRequester() }
    val target = LocalTarget.current
    if (initial && target) LaunchedEffect(target) { focus.requestFocus() }
    return semantics { contentDescription = label }.focusRequester(focus)
        .wpTap(interaction, click)
        .then(if (interaction.focused) Modifier.border(2.dp, gold, shape) else Modifier)
        .clip(shape).background(ink.copy(alpha = if (interaction.hovered) .065f else 0f))
}

internal val LocalTarget = compositionLocalOf { false }

@Composable
internal fun Modifier.glass(shape: Shape = pill): Modifier {
    val edge = listOf(ink.copy(alpha = .24f), hairline, ink.copy(alpha = .06f))
    return clip(shape).background(Brush.verticalGradient(listOf(tile, sheet, tile)))
        .border(1.dp, Brush.linearGradient(edge), shape)
}

@Composable
internal fun Button(icon: WpIcon, label: String, solid: Boolean = false, flat: Boolean = false,
                    size: Int = 44, glyph: Int = 21, initial: Boolean = false, click: () -> Unit) {
    Box(Modifier.size(size.coerceAtLeast(44).dp).action(label, initial = initial, click = click), Alignment.Center) {
        Box(Modifier.size(size.dp).then(when {
            solid -> Modifier.background(ink, pill)
            flat -> Modifier
            else -> Modifier.glass()
        }), Alignment.Center) {
            WpIconView(icon, glyph.toFloat(), if (solid) canvas else ink)
        }
    }
}

@Composable
internal fun Link(icon: WpIcon, text: String, accent: Boolean = true, initial: Boolean = false, click: () -> Unit) {
    Row(Modifier.heightIn(min = 44.dp).action(text, initial = initial, click = click).padding(horizontal = 6.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(9.dp)) {
        val color = if (accent) gold else ink
        WpIconView(icon, 19f, color)
        WpText(text, 16f, color, Modifier.weight(1f, fill = false))
        if (accent) WpIconView(WpIcons.chevronRight, 15f, color)
    }
}

@OptIn(ExperimentalResourceApi::class)
private val cover by lazy {
    checkNotNull(Conversation::class.java.getResourceAsStream("/river-gate.jpg"))
        .use { it.readBytes() }.decodeToImageBitmap()
}

@Composable
internal fun Cover(width: Int, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape((width / 22f).dp)
    Box(modifier.width(width.dp).aspectRatio(.71f).shadow(if (width > 60) 18.dp else 2.dp, shape)
        .clip(shape).border(1.dp, Color.White.copy(.16f), shape)) {
        Image(cover, BOOK, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        Box(Modifier.fillMaxSize().background(Brush.horizontalGradient(
            0f to Color.Black.copy(.5f), .02f to Color.White.copy(.18f),
            .045f to Color.Black.copy(.5f), .065f to Color.Transparent, 1f to Color.Transparent)))
    }
}
