package wordperch.ui.screens.study

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.client.AskAnswer
import wordperch.client.AskMoment
import wordperch.ui.kit.*
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_try_again
import wordperch.ui.screens.resources.study_ch_short
import wordperch.ui.screens.resources.study_earlier
import wordperch.ui.screens.resources.study_fill_missing_word
import wordperch.ui.screens.resources.study_from_your_reading
import wordperch.ui.screens.resources.study_later
import wordperch.ui.screens.resources.study_practice_passage
import wordperch.ui.screens.resources.study_read_in_context
import wordperch.ui.screens.resources.study_read_passage
import wordperch.ui.screens.resources.study_recall_passage
import wordperch.ui.screens.resources.study_reveal_passage
import wordperch.ui.screens.resources.study_reveal_word
import wordperch.ui.screens.resources.study_when_chapter
import wordperch.ui.screens.i18n.stringResource

/**
 * A closed subset of OpenUI Lang. Components bind to the current server-checked answer, with no
 * string arguments, URL actions, markup or mutations. Reject the entire layout on any unknown call.
 * The same small catalog runs on Kotlin/Wasm, iOS, TV and desktop, without an Android view host.
 */
internal enum class AnswerBlock { Summary, Sources, Trail, Recall, Compare, Practice }
internal fun answerLayout(a: AskAnswer): List<AnswerBlock> {
    val plain = listOf(AnswerBlock.Summary, AnswerBlock.Sources)
    if (a.moments.isEmpty()) return plain
    // The server has evaluated the program with OpenUI's Kotlin runtime. Validate the component
    // vocabulary independently here so a newer server can safely talk to an older application.
    if (a.components.isNotEmpty()) {
        val plan = a.components.map { name -> AnswerBlock.entries.find { it.name == name } ?: return plain }
        if (plan.size !in 2..4 || plan.distinct() != plan || AnswerBlock.Summary !in plan ||
            plan.count { it == AnswerBlock.Sources || it == AnswerBlock.Trail || it == AnswerBlock.Compare } != 1 ||
            AnswerBlock.Recall in plan && plan.first() != AnswerBlock.Recall ||
            AnswerBlock.Practice in plan && (plan.last() != AnswerBlock.Practice || AnswerBlock.Recall in plan)) return plain
        return if (a.moments.size == 1) plan.map { if (it == AnswerBlock.Compare) AnswerBlock.Sources else it } else plan
    }
    return when (a.openUi) {
        "root = Stack([Trail(), Summary()])" -> listOf(AnswerBlock.Trail, AnswerBlock.Summary)
        "root = Stack([Recall(), Summary(), Sources()])" -> listOf(AnswerBlock.Recall) + plain
        null -> when {
            a.question.contains("review", true) -> listOf(AnswerBlock.Recall) + plain
            a.moments.size > 1 && (!a.written || a.question.contains("over time", true)) ->
                listOf(AnswerBlock.Trail, AnswerBlock.Summary)
            else -> plain
        }
        else -> plain
    }
}

/** Browse the actual passages in sequence, even when a chapter has more than one match. */
@Composable
internal fun EvidenceTrail(answer: AskAnswer, latest: Boolean = false, read: (AskMoment) -> Unit) {
    val tv = wp.isTv
    val c = wp.colors
    val entries = remember(answer) { answer.moments.sortedBy { it.chapter } }
    var cursor by remember(answer) { mutableIntStateOf(if (latest) entries.lastIndex else 0) }
    val selected = entries[cursor]
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(c.raised).padding(if (tv) 32.dp else 20.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 22.dp else 14.dp)) {
        WpText(stringResource(Res.string.study_from_your_reading), if (tv) 26f else 16f, c.text2, weight = FontWeight.SemiBold)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            entries.forEachIndexed { at, e ->
                val duplicate = entries.count { it.chapter == e.chapter } > 1
                val suffix = if (duplicate) " · " + entries.take(at + 1).count { it.chapter == e.chapter } else ""
                WpChip(stringResource(Res.string.study_ch_short, e.chapter) + suffix, at == cursor, { cursor = at })
            }
        }
        WpText(selected.quote, if (tv) 32f else 22f, c.text1, book = true, italic = true, lineHeight = 1.4f)
        WpButton(stringResource(Res.string.study_read_passage), { read(selected) }, kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen, compact = true)
    }
}

@Composable
internal fun RecallEvidence(answer: AskAnswer, revealed: Boolean, read: (AskMoment) -> Unit, reveal: () -> Unit) {
    val tv = wp.isTv
    val c = wp.colors
    val moment = answer.moments.first()
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(22.dp)).background(c.raised).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)) {
        WpText(stringResource(Res.string.study_recall_passage, moment.chapter), if (tv) 28f else 18f, c.text1, weight = FontWeight.Medium)
        if (revealed) {
            WpText(moment.quote, if (tv) 30f else 21f, c.text1, book = true, lineHeight = 1.35f)
            WpButton(stringResource(Res.string.study_read_in_context), { read(moment) }, compact = true)
        } else WpButton(stringResource(Res.string.study_reveal_passage), reveal, compact = true)
    }
}

/** Compare the actual text on each side of a change. Stack on narrow panes, including docked Ask. */
@Composable
internal fun CompareEvidence(answer: AskAnswer, read: (AskMoment) -> Unit) {
    val ordered = remember(answer) { answer.moments.sortedBy { it.chapter } }
    if (ordered.size < 2) return
    val k = if (wp.isTv) 1.5f else 1f
    val c = wp.colors
    val excerpt: @Composable (AskMoment, String, Modifier) -> Unit = { item, whenRead, area ->
        Column(area.clip(RoundedCornerShape(22.dp)).background(c.fill1).padding(if (wp.isTv) 30.dp else 18.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)) {
            WpText(stringResource(Res.string.study_when_chapter, whenRead, item.chapter), 14f * k, c.text2, weight = FontWeight.SemiBold)
            WpText(item.quote, 20f * k, c.text1, book = true, lineHeight = 1.4f)
            WpButton(stringResource(Res.string.study_read_passage), { read(item) }, compact = true, kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen)
        }
    }
    val earlier = stringResource(Res.string.study_earlier)
    val later = stringResource(Res.string.study_later)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        if (maxWidth >= 540.dp * k) Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            excerpt(ordered.first(), earlier, Modifier.weight(1f))
            excerpt(ordered.last(), later, Modifier.weight(1f))
        } else Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            excerpt(ordered.first(), earlier, Modifier.fillMaxWidth())
            excerpt(ordered.last(), later, Modifier.fillMaxWidth())
        }
    }
}

@Composable
internal fun PracticeAnswer(answer: AskAnswer) {
    val quote = answer.moments.lastOrNull()?.quote ?: return
    val prompt = remember(quote) { missingWord(quote) } ?: return
    var studying by remember(quote) { mutableStateOf(false) }
    if (!studying) {
        WpButton(stringResource(Res.string.study_practice_passage), { studying = true }, compact = true)
        return
    }
    var revealed by remember(quote) { mutableStateOf(false) }
    val k = if (wp.isTv) 1.55f else 1f
    val c = wp.colors
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(22.dp)).background(c.fill1).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)) {
        WpText(stringResource(Res.string.study_fill_missing_word), 15f * k, c.text2, weight = FontWeight.SemiBold)
        WpText(if (revealed) quote else prompt, 21f * k, c.text1, book = true, lineHeight = 1.4f)
        WpButton(if (revealed) stringResource(Res.string.common_try_again) else stringResource(Res.string.study_reveal_word), { revealed = !revealed }, compact = true)
    }
}

internal fun missingWord(line: String): String? {
    val word = Regex("""[\p{L}]{4,}""").findAll(line).maxByOrNull { it.value.length } ?: return null
    return line.replaceRange(word.range, "_____")
}
