package wordperch.ui.screens.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.study.*
import wordperch.study.providers.supports
import wordperch.study.providers.supportsDefault
import wordperch.ui.kit.*
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.LocalUiLocale
import wordperch.ui.screens.i18n.decimal
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.options_automatic
import wordperch.ui.screens.resources.options_duration_ms
import wordperch.ui.screens.resources.options_duration_s
import wordperch.ui.screens.resources.options_guide_score
import wordperch.ui.screens.resources.options_guide_speed
import wordperch.ui.screens.resources.options_guide_tested
import wordperch.ui.screens.resources.options_guide_use
import wordperch.ui.screens.resources.options_priority_balanced
import wordperch.ui.screens.resources.options_priority_fast
import wordperch.ui.screens.resources.options_priority_quality
import wordperch.ui.screens.resources.options_sources_only
import wordperch.ui.screens.resources.options_use_default

/** The destination is already filtered by the active grant. A missing saved model
 * stays unavailable, even if a different model with the same label is online. */
internal fun IntelligenceState.resolvedId(task: String, once: String?): String {
    val requested = once ?: settings.selection(task)
    if (requested != "auto") return requested
    // Older servers return the automatic choice first.
    return automaticModelId ?: models.firstOrNull()?.id ?: "source"
}

internal fun IntelligenceState.taskChoices(task: String?): List<Pair<String, String>> = buildList {
    if (task != null) add("inherit" to tr(Res.string.options_use_default))
    add("source" to tr(Res.string.options_sources_only))
    val eligible = models.filter { if (task == null) it.supportsDefault() else it.supports(task) }
    val automatic = automaticModelId ?: models.firstOrNull()?.id
    if (eligible.any { it.id == automatic }) add("auto" to tr(Res.string.options_automatic))
    for (item in eligible.sortedBy { settings.rank(it.id) }) add(item.id to item.label)
}

internal fun IntelligencePreferences.selectModel(task: String?, id: String) = when {
    task == null -> copy(defaultModel = id)
    id == "inherit" -> copy(tasks = tasks - task)
    else -> copy(tasks = tasks + (task to id))
}

internal fun IntelligenceState.missingFavorites() =
    settings.favorites.filter { id -> models.none { it.id == id } }

internal val sourceSettings = IntelligencePreferences(defaultModel = "source")

@Composable
internal fun ModelGuide(state: IntelligenceState, task: String, enabled: Boolean, choose: (String) -> Unit) {
    val suggestions = remember(state, task) {
        ModelPriority.entries.mapNotNull { priority -> state.suggestion(task, priority)?.let { priority to it } }
    }
    if (suggestions.isEmpty()) return
    val c = wp.colors
    var index by remember(state, task) { mutableIntStateOf(0) }
    val selected = suggestions[index].second
    val score = selected.review
    val labels = suggestions.map { (priority, _) ->
        stringResource(when (priority) {
            ModelPriority.BALANCED -> Res.string.options_priority_balanced
            ModelPriority.FAST -> Res.string.options_priority_fast
            ModelPriority.QUALITY -> Res.string.options_priority_quality
        })
    }
    Column(Modifier.fillMaxWidth().background(c.control, RoundedCornerShape(18.dp)).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpText(stringResource(Res.string.options_guide_tested, taskName(task)), 14f, c.text2, weight = FontWeight.Medium)
        if (labels.size > 1) WpSegmented(labels, index, { index = it }, Modifier.fillMaxWidth())
        else WpText(labels.single(), 16f, c.text1, weight = FontWeight.SemiBold)
        Column(Modifier.fillMaxWidth().semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
            verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText(selected.model.label, 19f, c.text1, weight = FontWeight.SemiBold)
            WpText(stringResource(Res.string.options_guide_score, score.useful, score.answerable, score.abstained),
                14f, c.text2, lineHeight = 1.35f)
            WpText(stringResource(Res.string.options_guide_speed, duration(score.warmP95Ms), duration(score.coldP95Ms)),
                13f, c.text2, lineHeight = 1.35f)
        }
        WpButton(stringResource(Res.string.options_guide_use, selected.model.label), { choose(selected.model.id) }, Modifier.fillMaxWidth(),
            kind = ButtonKind.SECONDARY, enabled = enabled, compact = true)
    }
}

/** "800 ms", "1.6 s" or "2 s", with the decimal mark of the interface's language. */
@Composable
private fun duration(ms: Int): String {
    if (ms < 1000) return stringResource(Res.string.options_duration_ms, number(ms))
    val fraction = (ms % 1000).toString().padStart(3, '0').trimEnd('0')
    val seconds = if (fraction.isEmpty()) number(ms / 1000) else LocalUiLocale.current.decimal(ms / 1000.0, fraction.length)
    return stringResource(Res.string.options_duration_s, seconds)
}
