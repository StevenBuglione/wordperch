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

/** The destination is already filtered by the active grant. A missing saved model
 * stays unavailable, even if a different model with the same label is online. */
internal fun IntelligenceState.resolvedId(task: String, once: String?): String {
    val requested = once ?: settings.selection(task)
    if (requested != "auto") return requested
    // Older servers return the automatic choice first.
    return automaticModelId ?: models.firstOrNull()?.id ?: "source"
}

internal fun IntelligenceState.taskChoices(task: String?): List<Pair<String, String>> = buildList {
    if (task != null) add("inherit" to "Use default")
    add("source" to "Sources only")
    val eligible = models.filter { if (task == null) it.supportsDefault() else it.supports(task) }
    val automatic = automaticModelId ?: models.firstOrNull()?.id
    if (eligible.any { it.id == automatic }) add("auto" to "Automatic")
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
        when (priority) {
            ModelPriority.BALANCED -> "Balanced"
            ModelPriority.FAST -> "Fast"
            ModelPriority.QUALITY -> "Quality"
        }
    }
    fun duration(ms: Int): String {
        if (ms < 1000) return "$ms ms"
        val fraction = (ms % 1000).toString().padStart(3, '0').trimEnd('0')
        val seconds = (ms / 1000).toString()
        return if (fraction.isEmpty()) "$seconds s" else "$seconds.$fraction s"
    }
    Column(Modifier.fillMaxWidth().background(c.control, RoundedCornerShape(18.dp)).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpText("Tested for " + taskName(task), 14f, c.text2, weight = FontWeight.Medium)
        if (labels.size > 1) WpSegmented(labels, index, { index = it }, Modifier.fillMaxWidth())
        else WpText(labels.single(), 16f, c.text1, weight = FontWeight.SemiBold)
        Column(Modifier.fillMaxWidth().semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
            verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText(selected.model.label, 19f, c.text1, weight = FontWeight.SemiBold)
            WpText("${score.useful} of ${score.answerable} answers useful · ${score.abstained} correct skips",
                14f, c.text2, lineHeight = 1.35f)
            WpText("95% within ${duration(score.warmP95Ms)} · ${duration(score.coldP95Ms)} on first use",
                13f, c.text2, lineHeight = 1.35f)
        }
        WpButton("Use ${selected.model.label}", { choose(selected.model.id) }, Modifier.fillMaxWidth(),
            kind = ButtonKind.SECONDARY, enabled = enabled, compact = true)
    }
}
