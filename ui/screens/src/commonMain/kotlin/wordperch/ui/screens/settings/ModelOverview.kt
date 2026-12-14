package wordperch.ui.screens.settings

import wordperch.ui.tokens.Motion
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import wordperch.study.IntelligenceState
import wordperch.study.providers.supportsDefault
import wordperch.ui.kit.*
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.options_default_auto_local
import wordperch.ui.screens.resources.options_default_model
import wordperch.ui.screens.resources.options_default_no_model
import wordperch.ui.screens.resources.options_default_source_detail
import wordperch.ui.screens.resources.options_default_sources_available
import wordperch.ui.screens.resources.options_model_unavailable
import wordperch.ui.screens.resources.options_processing_local
import wordperch.ui.screens.resources.options_sources_only

/** Reflect the pinned default, even when another installed model happens to be online. */
internal data class DefaultModel(val name: String, val detail: String, val ready: Boolean)

internal fun IntelligenceState.defaultSummary(): DefaultModel {
    val selection = settings.defaultModel
    val automatic = selection == "auto"
    val id = if (automatic) automaticModelId ?: models.firstOrNull()?.id else selection
    val available = models.singleOrNull { it.id == id && it.supportsDefault() }
    return when {
        selection == "source" -> DefaultModel(tr(Res.string.options_sources_only), tr(Res.string.options_default_source_detail), false)
        available != null -> DefaultModel(available.label,
            tr(if (automatic) Res.string.options_default_auto_local else Res.string.options_processing_local), true)
        automatic && models.isEmpty() -> DefaultModel(tr(Res.string.options_sources_only), tr(Res.string.options_default_no_model), false)
        else -> DefaultModel(tr(Res.string.options_model_unavailable), tr(Res.string.options_default_sources_available), false)
    }
}

@Composable
internal fun ModelOverview(summary: DefaultModel, onChange: (() -> Unit)?) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val shape = RoundedCornerShape(if (tv) 28.dp else 22.dp)
    val lift by animateFloatAsState(if (i.pressed || i.focused || i.hovered) 1f else 0f,
        if (wp.reduceMotion) snap() else spring(Motion.SETTLE, Motion.SELECTION))
    val tint = if (summary.ready) c.position else c.text2
    Box(Modifier.fillMaxWidth().wpTap(i, onChange).clip(shape).background(c.raised)
        .border(if (i.focused) 2.dp else 1.dp, if (i.focused) c.focusRing else c.control, shape)
        .semantics(mergeDescendants = true) {}) {
        // A fan of page edges. Only the pressed or focused control moves.
        Canvas(Modifier.matchParentSize()) {
            val w = size.width
            val h = size.height
            val page = minOf(w * .43f, h * 1.7f)
            scale(if (layoutDirection == LayoutDirection.Rtl) -1f else 1f, 1f) {
                drawCircle(Brush.radialGradient(listOf(tint.copy(alpha = .23f + .08f * lift), Color.Transparent),
                    Offset(w - page * .36f, h * .6f), page), page, Offset(w - page * .36f, h * .6f))
                repeat(19) { n ->
                    val t = n / 18f
                    val x = w - page
                    val path = Path().apply {
                        moveTo(x, h * (1.08f - t * .22f))
                        cubicTo(x + page * .48f, h * (.9f - t * .84f - lift * .12f),
                            w - page * .48f, h * (-.06f + t * .98f), w + 4f, h * (.35f + .62f * t))
                    }
                    drawPath(path, Brush.horizontalGradient(listOf(Color.Transparent, tint.copy(alpha = .46f),
                        tint.copy(alpha = .09f)), x, w), style = Stroke(if (tv) 1.9.dp.toPx() else 1.dp.toPx()))
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(if (tv) 30.dp else 20.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(if (tv) 9.dp else 5.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                    WpIconView(if (summary.ready) WpIcons.sparkles else WpIcons.bookOpen, if (tv) 26f else 16f, tint)
                    WpText(stringResource(Res.string.options_default_model), if (tv) 23f else 14f, c.text2, weight = FontWeight.Medium)
                }
                WpText(summary.name, if (tv) 40f else 26f, c.text1, weight = FontWeight.SemiBold, maxLines = 2)
                WpText(summary.detail, if (tv) 24f else 15f, c.text2, lineHeight = 1.32f)
            }
            if (onChange != null) {
                Box(Modifier.size(32.dp).clip(RoundedCornerShape(50)).background(c.raised.copy(alpha = .82f)), Alignment.Center) {
                    WpIconView(WpIcons.chevronRight, 17f, c.text1)
                }
            }
        }
    }
}
