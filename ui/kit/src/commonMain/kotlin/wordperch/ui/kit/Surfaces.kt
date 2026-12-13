package wordperch.ui.kit

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.LinearEasing
import androidx.compose.foundation.Canvas
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import wordperch.ui.tokens.Motion
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import wordperch.ui.tokens.Tokens

/** Kit "Card": a labelled block of reading-related content. */
@Composable
fun WpCard(modifier: Modifier = Modifier, label: String? = null, content: @Composable ColumnScope.() -> Unit) {
    val m = wp.metrics
    Column(
        modifier = modifier.clip(RoundedCornerShape(wp.sizes.radiusCard.dp)).background(wp.colors.fill2).padding(m.cardPadding.dp),
        verticalArrangement = Arrangement.spacedBy(m.cardGap.dp),
    ) {
        if (label != null) WpText(label, wp.sizes.typeSmallSize, wp.colors.text3, Modifier.semantics { heading() })
        content()
    }
}

/** Kit "Banner": one short line about the connection or a pending action. */
@Composable
fun WpBanner(message: String, modifier: Modifier = Modifier, icon: WpIcon = WpIcons.wifiOff) {
    val m = wp.metrics
    Row(
        modifier = modifier.height(m.bannerHeight.dp).clip(RoundedCornerShape(m.bannerRadius.dp)).background(wp.colors.high)
            .padding(horizontal = m.bannerPadX.dp),
        horizontalArrangement = Arrangement.spacedBy(m.bannerGap.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        WpIconView(icon, m.bannerIcon, wp.colors.text2)
        WpText(message, wp.sizes.typeSmallSize, wp.colors.text1, weight = FontWeight.Medium, maxLines = 1)
    }
}

class StateAction(val label: String, val onClick: () -> Unit, val icon: WpIcon? = null)

/** Kit "State block": empty, offline and error states. Says what happened and what to do. */
@Composable
fun WpStateBlock(
    icon: WpIcon,
    title: String,
    body: String,
    modifier: Modifier = Modifier,
    primary: StateAction? = null,
    secondary: StateAction? = null,
    footnote: String? = null,
) {
    val m = wp.metrics
    val c = wp.colors
    Column(
        modifier = modifier.padding(vertical = m.statePadY.dp),
        verticalArrangement = Arrangement.spacedBy(m.stateGap.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.size(m.stateWell.dp).clip(RoundedCornerShape(wp.sizes.wellRadius.dp)).background(c.fill2), contentAlignment = Alignment.Center) {
            WpIconView(icon, m.stateIcon, c.text2)
        }
        WpText(title, wp.sizes.typeEchoSize, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold, align = TextAlign.Center)
        WpText(body, wp.sizes.typeBodySize, c.text3, Modifier.widthIn(max = m.stateBodyWidth.dp), align = TextAlign.Center)
        if (primary != null || secondary != null) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                primary?.let { WpButton(it.label, it.onClick, icon = it.icon) }
                secondary?.let { WpButton(it.label, it.onClick, kind = ButtonKind.SECONDARY, icon = it.icon) }
            }
        }
        if (footnote != null) WpText(footnote, wp.sizes.typeFootnoteSize, c.text4, align = TextAlign.Center)
    }
}

enum class CoverSize { SMALL, HERO }

/**
 * Kit "Cover". Shows [image] over a typeset placeholder, so a book without art, or one still
 * loading, still reads as that book.
 */
@Composable
fun WpCover(
    title: String,
    modifier: Modifier = Modifier,
    size: CoverSize = CoverSize.SMALL,
    onClick: (() -> Unit)? = null,
    dimensions: DpSize? = null,
    radius: Dp? = null,
    lifted: Boolean = false,
    /** Move the cover art independently of the focus target during a navigation transition. */
    motion: Modifier = Modifier,
    image: (@Composable BoxScope.() -> Unit)? = null,
) {
    val m = wp.metrics
    val c = wp.colors
    val i = rememberInteraction()
    val hero = size == CoverSize.HERO
    val corner = radius ?: (if (hero) wp.sizes.radiusCoverHero else wp.sizes.radiusCoverSmall).dp
    val shape = RoundedCornerShape(corner)
    val width = dimensions?.width?.value ?: if (hero) m.coverHeroWidth else m.coverSmallWidth
    val height = dimensions?.height?.value ?: if (hero) m.coverHeroHeight else m.coverSmallHeight
    val inset = width * 0.1f
    // Shrink the typeset title until its longest word fits, so no word breaks across lines.
    val longest = title.split(' ').maxOfOrNull { it.length } ?: 1
    val titleSize = minOf(width * 0.16f, (width - 2 * inset) / (longest * 0.5f))
    Box(
        modifier = modifier
            .semantics { contentDescription = title }
            .wpTap(i, onClick)
            .then(motion)
            .width(width.dp)
            .height(height.dp)
            .then(if (lifted) Modifier.shadow((width * 0.08f).coerceAtMost(40f).dp, shape, ambientColor = Color.Black, spotColor = Color.Black) else Modifier)
            .clip(shape)
            .background(c.high)
            .then(if (i.focused) Modifier.border(3.dp, c.focusRing, shape) else if (lifted) Modifier else Modifier.border(1.dp, c.hairline, shape)),
    ) {
        WpText(title, titleSize, c.text2, Modifier.align(Alignment.BottomStart).padding(inset.dp).clearAndSetSemantics { }, book = true, maxLines = 5, lineHeight = 1.15f)
        if (image != null) Box(Modifier.fillMaxSize(), content = image)
        if (onClick != null && !wp.a11y.solid) {
            val shine by animateFloatAsState(when {
                i.focused -> 1f
                i.hovered -> 0.65f
                else -> 0f
            }, if (wp.reduceMotion) snap() else tween(Motion.FOCUS))
            Canvas(Modifier.fillMaxSize()) {
                val amount = shine
                if (amount > 0f) drawRect(Brush.radialGradient(
                    listOf(Color.White.copy(alpha = 0.26f * amount), Color.White.copy(alpha = 0f)),
                    center = Offset(this.size.width * (0.12f + amount * 0.56f), -this.size.height * 0.24f),
                    radius = this.size.width * 1.16f,
                ))
            }
        }
        // A thin crease and a reflected edge give a lifted cover the weight of a bound book.
        if (lifted && width >= 90f && !wp.a11y.solid) {
            val light = androidx.compose.ui.graphics.Color.White
            val shade = androidx.compose.ui.graphics.Color.Black
            Box(Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Brush.horizontalGradient(
                0f to shade.copy(alpha = 0.24f), 0.012f to light.copy(alpha = 0.18f),
                0.028f to shade.copy(alpha = 0.03f), 0.042f to shade.copy(alpha = 0.18f),
                0.054f to light.copy(alpha = 0.10f), 0.09f to light.copy(alpha = 0f),
                0.985f to light.copy(alpha = 0f), 1f to shade.copy(alpha = 0.16f)
            )).border(1.dp, light.copy(alpha = 0.12f), shape))
        }
    }
}

/** Kit "Progress": a reading position bar with a caption. */
@Composable
fun WpProgress(value: Float, caption: String?, modifier: Modifier = Modifier) {
    val m = wp.metrics
    Column(modifier, verticalArrangement = Arrangement.spacedBy(m.progressGap.dp)) {
        Box(Modifier.fillMaxWidth().height(m.progressTrack.dp).clip(CircleShape).background(wp.colors.control)) {
            Box(Modifier.fillMaxWidth(value.coerceIn(0f, 1f)).height(m.progressTrack.dp).clip(CircleShape).background(wp.colors.position))
        }
        if (caption != null) WpText(caption, wp.sizes.typeSmallSize, wp.colors.text3)
    }
}

/** Kit "Avatar": a reader's initials. */
@Composable
fun WpAvatar(name: String, modifier: Modifier = Modifier) {
    val m = wp.metrics
    val initials = name.split(' ', '-', '.').filter { it.isNotBlank() }.take(2).joinToString("") { it.take(1).uppercase() }.ifEmpty { "?" }
    Box(modifier.size(m.avatarSize.dp).clip(CircleShape).background(wp.colors.avatar), contentAlignment = Alignment.Center) {
        WpText(initials, m.avatarTextSize, wp.colors.text1, weight = FontWeight.Bold)
    }
}

/** Kit "Skeleton": a list row placeholder that shimmers while content loads. */
@Composable
fun WpSkeleton(modifier: Modifier = Modifier) {
    val m = wp.metrics
    val pulse by rememberInfiniteTransition().animateFloat(
        0.55f, 1f, infiniteRepeatable(tween(Tokens.motionShimmerMs / 2, easing = LinearEasing), RepeatMode.Reverse),
    )
    val tone = wp.colors.hairline
    val still = wp.reduceMotion
    Row(
        modifier = modifier.fillMaxWidth().height(m.listRowHeight.dp).graphicsLayer { alpha = if (still) 0.8f else pulse }.padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(m.listRowGap.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(m.listRowCoverWidth.dp, m.listRowCoverHeight.dp).clip(RoundedCornerShape(wp.sizes.radiusCoverSmall.dp)).background(tone))
        Column(verticalArrangement = Arrangement.spacedBy(m.skeletonLineGap.dp)) {
            Box(Modifier.fillMaxWidth(0.45f).height(m.skeletonLine1.dp).clip(CircleShape).background(tone))
            Box(Modifier.fillMaxWidth(0.3f).height(m.skeletonLine2.dp).clip(CircleShape).background(tone))
        }
    }
}

/** Kit "Catch-up card": one way back into a book (a recap, the cast, a quiz, new notes). */
@Composable
fun WpCatchUpCard(kind: String, body: String, modifier: Modifier = Modifier, quote: Boolean = false, onClick: (() -> Unit)? = null) {
    val c = wp.colors
    val i = rememberInteraction()
    val tv = wp.isTv
    val shape = RoundedCornerShape(wp.sizes.radiusCard.dp)
    val lit = tv && i.focused
    Column(
        modifier = modifier
            .wpTap(i, onClick)
            .height(if (tv) 206.dp else if (wp.isPhone) 118.dp else 116.dp)
            .then(if (tv) Modifier else Modifier.width(if (wp.isPhone) 230.dp else 266.dp))
            .clip(shape)
            .background(if (lit) c.primary else if (tv) c.fill2.copy(alpha = 0.08f) else c.fill2)
            .focusEdge(i, shape)
            .padding(horizontal = if (tv) 32.dp else 18.dp, vertical = if (tv) 30.dp else 16.dp),
        verticalArrangement = if (tv) Arrangement.SpaceBetween else Arrangement.spacedBy(10.dp),
    ) {
        WpText(kind, if (tv) 24f else 13f, if (lit) c.textOnPrimary.copy(alpha = 0.7f) else c.text3Soft,
            weight = if (tv) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
        val size = if (tv) 30f else if (wp.isPhone) 17f else 18f
        val line = if (tv) 38f else if (wp.isPhone) 22f else 23f
        WpText(body, size, if (lit) c.textOnPrimary else c.text1, book = true, maxLines = 3, lineHeight = line / size, italic = quote)
    }
}

/** Kit "Progress line": the reading position as a short gold track beside its caption. */
@Composable
fun WpProgressLine(
    value: Float,
    caption: String,
    modifier: Modifier = Modifier,
    track: Float? = null,
    gap: Float? = null,
    size: Float? = null,
    color: Color? = null,
) {
    val (t, g, z) = when (wp.device) {
        wordperch.ui.tokens.Device.TV -> Triple(280f, 20f, 26f)
        wordperch.ui.tokens.Device.PHONE -> Triple(90f, 10f, 14f)
        else -> Triple(130f, 14f, 16f)
    }
    val height = if (wp.isTv) 6.dp else 4.dp
    Row(modifier, horizontalArrangement = Arrangement.spacedBy((gap ?: g).dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.width((track ?: t).dp).height(height).clip(RoundedCornerShape(3.dp)).background(wp.colors.trackOnArt)) {
            Box(Modifier.fillMaxWidth(value.coerceIn(0f, 1f)).height(height).clip(RoundedCornerShape(3.dp)).background(wp.colors.position))
        }
        WpText(caption, size ?: z, color ?: wp.colors.textOnArt, weight = if (wp.isTv && size == null) FontWeight.Medium else FontWeight.Normal, maxLines = 1)
    }
}
