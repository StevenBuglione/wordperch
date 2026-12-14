package wordperch.ui.screens.study

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import wordperch.study.StudyPage
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.study_evidence_contrast
import wordperch.ui.screens.resources.study_evidence_highlights
import wordperch.ui.screens.resources.study_evidence_people
import wordperch.ui.screens.resources.study_evidence_timeline
import wordperch.ui.screens.resources.study_evidence_together
import org.jetbrains.compose.resources.StringResource

internal enum class EvidenceKind(val label: StringResource) {
    Timeline(Res.string.study_evidence_timeline), Contrast(Res.string.study_evidence_contrast),
    Characters(Res.string.study_evidence_people), Connections(Res.string.study_evidence_together),
    Highlights(Res.string.study_evidence_highlights),
}

/** One approved result only. No names, passages or reading locations go in the navigation stack. */
internal data class EvidencePoint(
    val kind: EvidenceKind, val source: Int, val person: Int = 0, val fromPassage: Boolean = false,
)

/** Highlight whole names, including repeated mentions, using offsets into the displayed quote. */
internal fun nameRanges(quote: String, name: String): List<IntRange> = buildList {
    if (name.isBlank()) return@buildList
    var start = quote.indexOf(name)
    while (start >= 0) {
        val end = start + name.length
        if (quote.getOrNull(start - 1)?.isLetterOrDigit() != true && quote.getOrNull(end)?.isLetterOrDigit() != true)
            add(start until end)
        start = quote.indexOf(name, end)
    }
}

/** Browse only source indices offered by this layer. The original source order defines reading order. */
internal class StudyEvidenceState(page: StudyPage, restored: EvidencePoint? = null) {
    private val groups = buildMap<EvidenceKind, List<Int>> {
        for (block in page.blocks) {
            val kind = EvidenceKind.entries.firstOrNull { it.name == block.kind } ?: continue
            if (kind in this) continue
            val indices = block.sources.distinct().sorted().filter { it in page.sources.indices }
            if (indices.isNotEmpty()) put(kind, indices)
        }
    }
    private val people = buildMap<String, MutableList<Int>> {
        for (index in groups[EvidenceKind.Characters].orEmpty()) {
            val source = page.sources[index]
            for (name in source.names.distinct()) {
                if (nameRanges(source.quote, name).isNotEmpty()) getOrPut(name) { mutableListOf() }.add(index)
            }
        }
    }
    val names = people.keys.toList()
    val tabs = groups.keys.filter { it != EvidenceKind.Characters || names.isNotEmpty() }

    private fun entries(kind: EvidenceKind, person: Int): List<Int> = when (kind) {
        EvidenceKind.Characters -> names.getOrNull(person)?.let { people[it] }.orEmpty()
        else -> groups[kind].orEmpty()
    }

    private val initial = restored?.takeIf { it.source in entries(it.kind, it.person) }
    var position by mutableStateOf(initial?.copy(fromPassage = false))
        private set
    var restoreFocus = initial?.fromPassage == true
    var browsing = restoreFocus
        private set
    private val last = mutableMapOf<Pair<EvidenceKind, Int>, Int>()
    private var lastPerson = initial?.person ?: 0

    val kind get() = position?.kind
    val name get() = position?.takeIf { it.kind == EvidenceKind.Characters }?.let { names[it.person] }
    val passages get() = position?.let { entries(it.kind, it.person) }.orEmpty()
    val index get() = position?.let { passages.indexOf(it.source) } ?: -1
    fun count(person: Int) = entries(EvidenceKind.Characters, person).size

    fun select(kind: EvidenceKind?, person: Int = if (kind == EvidenceKind.Characters) lastPerson else 0) {
        position?.let { last[it.kind to it.person] = it.source }
        if (kind == null) {
            position = null
            return
        }
        val next = last[kind to person] ?: entries(kind, person).firstOrNull() ?: return
        browsing = true
        if (kind == EvidenceKind.Characters) lastPerson = person
        position = EvidencePoint(kind, next, person)
    }

    fun move(index: Int) {
        val source = passages.getOrNull(index) ?: return
        browsing = true
        position = position?.copy(source = source)
    }
}
