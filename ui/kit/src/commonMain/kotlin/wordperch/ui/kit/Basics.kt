package wordperch.ui.kit

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import wordperch.ui.tokens.Motion

/** An outline icon from [WpIcons]. */
class WpIcon(val name: String, private val paths: List<String>, private val filled: Boolean = false) {
    internal val vector: ImageVector by lazy {
        ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f).apply {
            for (path in paths) {
                addPath(
                    pathData = addPathNodes(path),
                    fill = if (filled) SolidColor(Color.Black) else null,
                    pathFillType = if (filled) androidx.compose.ui.graphics.PathFillType.EvenOdd else androidx.compose.ui.graphics.PathFillType.NonZero,
                    stroke = if (filled) null else SolidColor(Color.Black),
                    strokeLineWidth = 2f,
                    strokeLineCap = StrokeCap.Round,
                    strokeLineJoin = StrokeJoin.Round,
                )
            }
        }.build()
    }
}

@Composable
fun WpIconView(icon: WpIcon, size: Float, tint: Color, modifier: Modifier = Modifier) {
    Image(rememberVectorPainter(icon.vector), contentDescription = null, modifier = modifier.size(size.dp), colorFilter = ColorFilter.tint(tint))
}

@Composable
fun WpText(
    text: String,
    size: Float,
    color: Color,
    modifier: Modifier = Modifier,
    weight: FontWeight = FontWeight.Normal,
    book: Boolean = false,
    maxLines: Int = Int.MAX_VALUE,
    align: TextAlign = TextAlign.Start,
    lineHeight: Float? = null,
    letterSpacing: Float = 0f,
    italic: Boolean = false,
    /** Ranges of the text washed in [mark], as a reader's highlights are. */
    marks: List<IntRange> = emptyList(),
    mark: Color = Color.Transparent,
    /** Where each character landed, for a reader picking a word with a long press. */
    onLayout: ((androidx.compose.ui.text.TextLayoutResult) -> Unit)? = null,
    /** Styles for ranges of the text: a book's italics, bold, note numbers and first letter. */
    spans: List<Pair<IntRange, androidx.compose.ui.text.SpanStyle>> = emptyList(),
    /** A typeface of the reader's own, in place of the kit's book or interface face. */
    family: FontFamily? = null,
    /** The first line's indent, in em. */
    indent: Float = 0f,
    /** Words broken with hyphens at line ends, where the platform can. */
    hyphens: Boolean = false,
    /** Extra room after each space, in sp. */
    wordSpacing: Float = 0f,
) {
    val face: FontFamily = family ?: if (book) wp.book else wp.ui
    val overflowReport = LocalTextOverflow.current
    val heavier = if (!wp.bold) weight else when {
        weight.weight < 500 -> FontWeight.SemiBold
        weight.weight < 600 -> FontWeight.SemiBold
        else -> FontWeight.Bold
    }
    val styled = if (marks.isEmpty() && spans.isEmpty() && wordSpacing == 0f) androidx.compose.ui.text.AnnotatedString(text) else androidx.compose.ui.text.buildAnnotatedString {
        append(text)
        if (wordSpacing != 0f) for (i in text.indices) if (text[i] == ' ') addStyle(androidx.compose.ui.text.SpanStyle(letterSpacing = (letterSpacing + wordSpacing).sp), i, i + 1)
        for ((r, style) in spans) {
            val from = r.first.coerceIn(0, text.length); val to = (r.last + 1).coerceIn(0, text.length)
            if (to > from) addStyle(style, from, to)
        }
        for (r in marks) {
            val from = r.first.coerceIn(0, text.length); val to = (r.last + 1).coerceIn(0, text.length)
            if (to > from) addStyle(androidx.compose.ui.text.SpanStyle(background = mark), from, to)
        }
    }
    BasicText(
        text = styled,
        modifier = modifier,
        style = TextStyle(
            color = color, fontSize = size.sp, fontWeight = heavier, fontFamily = face, textAlign = align,
            textIndent = if (indent > 0f) androidx.compose.ui.text.style.TextIndent(firstLine = indent.em) else null,
            hyphens = if (hyphens) androidx.compose.ui.text.style.Hyphens.Auto else androidx.compose.ui.text.style.Hyphens.Unspecified,
            lineBreak = if (hyphens) androidx.compose.ui.text.style.LineBreak.Paragraph else androidx.compose.ui.text.style.LineBreak.Unspecified,
            fontStyle = if (italic) FontStyle.Italic else FontStyle.Normal,
            lineHeight = lineHeight?.em ?: TextStyle.Default.lineHeight,
            letterSpacing = letterSpacing.sp,
            // Keep the leading above the first line and below the last, as CSS does, so text sits
            // where the design put it.
            lineHeightStyle = if (lineHeight != null) LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None) else null,
        ),
        maxLines = maxLines,
        overflow = TextOverflow.Ellipsis,
        onTextLayout = {
            onLayout?.invoke(it)
            if (it.hasVisualOverflow) overflowReport?.invoke(text)
        },
    )
}

/**
 * Told each text that doesn't fit and is cut short, for the Playground's translation review (#139): a label that
 * fits in English but not in a longer language. Null, and free, everywhere else.
 */
val LocalTextOverflow = androidx.compose.runtime.staticCompositionLocalOf<((String) -> Unit)?> { null }

/** How a control looks right now: focused (remote or keyboard) or pressed (touch). */
class Interaction(val source: MutableInteractionSource, val focused: Boolean, val pressed: Boolean, val hovered: Boolean = false)

/**
 * Whether a focused control shows its focus. Always on TV, phones and tablets. A browser turns it
 * off after a mouse or touch press and on again at the next key, as CSS :focus-visible does, since
 * there a click also focuses what it clicked.
 */
val LocalFocusVisible = compositionLocalOf { true }

/** [keepFocus] keeps focus showing after a press too, as a text field's does. */
@Composable
fun rememberInteraction(source: MutableInteractionSource = remember { MutableInteractionSource() }, keepFocus: Boolean = false): Interaction {
    val focused by source.collectIsFocusedAsState()
    val pressed by source.collectIsPressedAsState()
    val hovered by source.collectIsHoveredAsState()
    // Read on every pass: read only while focused, a mouse press (which focuses) changed the
    // composition mid-click and the click was lost inside lazy lists on the web.
    val visible = LocalFocusVisible.current
    return Interaction(source, focused && (keepFocus || visible), pressed, hovered)
}

/**
 * Makes a control focusable and activatable. On TV a focused control grows by the device's focus
 * scale, the tvOS and Google TV convention; on touch screens a pressed control dims.
 */
@Composable
fun Modifier.wpTap(interaction: Interaction, onClick: (() -> Unit)?, role: Role = Role.Button, enabled: Boolean = true): Modifier {
    val target = when {
        interaction.pressed -> if (wp.isTv) 1f else 0.965f
        interaction.focused -> wp.sizes.focusScale
        interaction.hovered && !wp.isTv -> 1.035f
        else -> 1f
    }
    val scale by animateFloatAsState(if (wp.reduceMotion) 1f else target, if (wp.reduceMotion) androidx.compose.animation.core.snap()
        else androidx.compose.animation.core.spring(dampingRatio = Motion.RESPONSIVE, stiffness = if (interaction.pressed) Motion.PRESS else Motion.SELECTION))
    val dim = interaction.pressed && !wp.isTv
    val base = graphicsLayer {
        scaleX = scale
        scaleY = scale
        alpha = if (dim) 0.7f else if (!enabled) 0.45f else 1f
    }
    if (onClick == null) return base
    // A sheet this opens returns the remote's focus here when it closes ([ReturnFocus]).
    val layers = LocalBackLayers.current
    val self = remember { androidx.compose.ui.focus.FocusRequester() }
    return base.then(if (layers != null) Modifier.focusRequester(self) else Modifier)
        .clickable(interaction.source, indication = null, enabled = enabled, role = role) {
            layers?.launcher = self
            onClick()
        }
}
