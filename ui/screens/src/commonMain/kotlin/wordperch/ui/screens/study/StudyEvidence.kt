package wordperch.ui.screens.study

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.study.StudyPage
import wordperch.study.StudySource
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.presentOnChange
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.study_chapter
import wordperch.ui.screens.resources.study_chapter_original
import wordperch.ui.screens.resources.study_chapter_your_highlight
import wordperch.ui.screens.resources.study_earlier_passage
import wordperch.ui.screens.resources.study_evidence_highlighted
import wordperch.ui.screens.resources.study_evidence_own_words
import wordperch.ui.screens.resources.study_later_passage
import wordperch.ui.screens.resources.study_moment_n_of_m
import wordperch.ui.screens.resources.study_named_together
import wordperch.ui.screens.resources.study_passage
import wordperch.ui.screens.resources.study_passage_n_of_m
import wordperch.ui.screens.resources.study_passages
import wordperch.ui.screens.resources.study_read_passage
import wordperch.ui.screens.resources.study_show_all
import wordperch.ui.screens.resources.study_source
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource

/** The OpenUI layer can select passages. Only the reader can open one. */
@Composable
internal fun StudyEvidence(
    model: AppModel, page: StudyPage, current: StudySource, state: StudyEvidenceState,
    showSource: Boolean, read: (StudySource) -> Unit,
) {
    val c = wp.colors
    val k = if (wp.isTv) 1.55f else 1f
    if (state.tabs.isNotEmpty()) FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpChip(if (showSource) stringResource(Res.string.study_source) else stringResource(Res.string.study_passage), state.kind == null, { state.select(null) })
        state.tabs.forEach { tab -> WpChip(stringResource(tab.label), state.kind == tab, { state.select(tab) }) }
    }
    val item = state.position?.let { page.sources[it.source] } ?: current
    val person = state.name
    if (!showSource && state.kind == null) {
        val caption = when {
            page.preparing -> stringResource(Res.string.study_chapter_original, current.chapter)
            page.blocks.any { it.kind == "Detail" } -> stringResource(Res.string.study_evidence_highlighted)
            else -> stringResource(Res.string.study_evidence_own_words)
        }
        WpText(caption, 15f * k, c.text2)
        return
    }
    val card = remember { BringIntoViewRequester() }
    val action = remember { FocusRequester() }
    val surface = if (wp.reduceMotion) Modifier.presentOnChange(state.position, item) else Modifier
    Column(surface.fillMaxWidth().bringIntoViewRequester(card)
        .clip(RoundedCornerShape(if (wp.isTv) 30.dp else 20.dp)).background(c.fill1)
        .padding(if (wp.isTv) 28.dp else 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (person != null) EvidenceNames(state, person)
        val size = state.passages.size
        val index = state.index
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(if (item.highlighted) stringResource(Res.string.study_chapter_your_highlight, item.chapter) else stringResource(Res.string.study_chapter, item.chapter),
                    14f * k, c.text2, weight = FontWeight.SemiBold, lineHeight = 1.28f)
                if (size > 1) {
                    val label = if (person == null) Res.string.study_moment_n_of_m else Res.string.study_passage_n_of_m
                    WpText(stringResource(label, index + 1, size), 14f * k, c.text2,
                        Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                }
            }
            if (size > 1) Row(Modifier.background(c.control, CircleShape)) {
                StudySteps(index, size, stringResource(Res.string.study_earlier_passage), stringResource(Res.string.study_later_passage), state::move)
            }
        }
        if (state.kind == EvidenceKind.Connections && item.names.size >= 2) {
            WpText(stringResource(Res.string.study_named_together), 14f * k, c.text3)
            WpText(item.names.distinct().joinToString("  ·  "), 16f * k, c.text1, weight = FontWeight.SemiBold)
        }
        StudyMotion(model, state.position ?: item) {
            WpText(item.quote, 18f * k, c.text1, book = true, italic = true, lineHeight = 1.36f,
                marks = person?.let { nameRanges(item.quote, it) }.orEmpty(), mark = c.position.copy(alpha = 0.32f))
        }
        if (state.kind != null) WpButton(stringResource(Res.string.study_read_passage), { read(item) }, Modifier.focusRequester(action),
            kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen, compact = true)
    }
    // A compact layout can place the newly selected passage entirely below
    // the fold. Keep the quote with its controls when the layout changes.
    LaunchedEffect(state, state.position, wp.isPhone, LocalShortPhone.current) {
        if (state.position == null || !state.browsing) return@LaunchedEffect
        withFrameNanos { }
        if (state.restoreFocus) {
            action.requestFocus()
            state.restoreFocus = false
        }
        card.bringIntoView()
    }
}

@Composable
private fun EvidenceNames(state: StudyEvidenceState, selectedName: String) {
    val limit = 6
    val tv = wp.isTv
    val c = wp.colors
    var expanded by remember(state) { mutableStateOf(state.names.indexOf(selectedName) >= limit) }
    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)) {
        val choices = if (expanded) state.names else state.names.take(limit)
        choices.forEachIndexed { index, name ->
            val active = selectedName == name
            val interaction = rememberInteraction()
            val count = state.count(index)
            val passages = pluralStringResource(Res.plurals.study_passages, count, count)
            Column(Modifier.semantics {
                selected = active
                stateDescription = passages
            }.wpTap(interaction, { state.select(EvidenceKind.Characters, index) }, role = Role.Tab)
                .clip(RoundedCornerShape(12.dp))
                .background(when {
                    interaction.focused -> c.primary
                    interaction.hovered -> c.control
                    else -> Color.Transparent
                }).heightIn(min = if (tv) 72.dp else 44.dp).padding(horizontal = 10.dp),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                WpText(name, if (tv) 25f else 16f, when {
                    interaction.focused -> c.textOnPrimary
                    active -> c.text1
                    else -> c.text2
                }, weight = FontWeight.SemiBold, lineHeight = 1.25f)
                Spacer(Modifier.height(4.dp))
                Box(Modifier.size(if (tv) 34.dp else 22.dp, if (tv) 4.dp else 3.dp)
                    .background(if (active) c.position else Color.Transparent, CircleShape))
            }
        }
        if (state.names.size > choices.size) WpButton(stringResource(Res.string.study_show_all, state.names.size), { expanded = true },
            compact = true, kind = ButtonKind.SECONDARY)
    }
}
