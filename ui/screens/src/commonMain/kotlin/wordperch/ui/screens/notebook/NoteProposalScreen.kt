package wordperch.ui.screens.notebook

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.*
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.client.DisplayNote
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.i18n.LocalUiLocale
import wordperch.ui.screens.i18n.plural
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_cancel
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.common_try_again
import wordperch.ui.screens.resources.notes_after
import wordperch.ui.screens.resources.notes_back_to_notes
import wordperch.ui.screens.resources.notes_before
import wordperch.ui.screens.resources.notes_highlight_only
import wordperch.ui.screens.resources.notes_proposal_add_newer
import wordperch.ui.screens.resources.notes_proposal_added_newer
import wordperch.ui.screens.resources.notes_proposal_answer
import wordperch.ui.screens.resources.notes_proposal_applied
import wordperch.ui.screens.resources.notes_proposal_apply
import wordperch.ui.screens.resources.notes_proposal_before_at
import wordperch.ui.screens.resources.notes_proposal_by
import wordperch.ui.screens.resources.notes_proposal_conflict
import wordperch.ui.screens.resources.notes_proposal_conflict_title
import wordperch.ui.screens.resources.notes_proposal_from
import wordperch.ui.screens.resources.notes_proposal_included
import wordperch.ui.screens.resources.notes_proposal_keep
import wordperch.ui.screens.resources.notes_proposal_left
import wordperch.ui.screens.resources.notes_proposal_new_note
import wordperch.ui.screens.resources.notes_proposal_none_this_time
import wordperch.ui.screens.resources.notes_proposal_not_included
import wordperch.ui.screens.resources.notes_proposal_not_shown
import wordperch.ui.screens.resources.notes_proposal_nothing
import wordperch.ui.screens.resources.notes_proposal_nothing_changed
import wordperch.ui.screens.resources.notes_proposal_now
import wordperch.ui.screens.resources.notes_proposal_question
import wordperch.ui.screens.resources.notes_proposal_reject
import wordperch.ui.screens.resources.notes_proposal_rejected_line
import wordperch.ui.screens.resources.notes_proposal_reselect
import wordperch.ui.screens.resources.notes_proposal_selected
import wordperch.ui.screens.resources.notes_proposal_show_changes
import wordperch.ui.screens.resources.notes_proposal_show_text
import wordperch.ui.screens.resources.notes_proposal_suggesting
import wordperch.ui.screens.resources.notes_proposal_undo
import wordperch.ui.screens.resources.notes_proposal_undo_all
import wordperch.ui.screens.resources.notes_proposal_undone
import wordperch.ui.screens.resources.notes_proposal_unreachable
import wordperch.ui.screens.resources.notes_proposal_until_applied
import wordperch.ui.screens.resources.notes_proposal_waiting
import wordperch.ui.screens.resources.notes_proposal_with_change
import wordperch.ui.screens.resources.notes_read_passage
import wordperch.ui.screens.resources.notes_status_applied
import wordperch.ui.screens.resources.notes_status_conflict
import wordperch.ui.screens.resources.notes_status_kept
import wordperch.ui.screens.resources.notes_status_refused
import wordperch.ui.screens.resources.notes_status_undone
import wordperch.ui.screens.resources.notes_status_waiting
import wordperch.ui.screens.resources.notes_suggest_changes
import wordperch.ui.screens.presentOnChange
import wordperch.ui.screens.reader.operationUuid

/**
 * Suggest changes for the notes selected in Notes. Opening, scrolling or coming back here asks for
 * nothing: only Suggest changes asks the proposer, once. Each checked change shows the note before
 * and after, beside its passage; only the ones the reader includes are applied, Reject changes
 * nothing, and each applied change can be undone while nothing else has touched it.
 */
@Composable
internal fun NoteProposalScreen(model: AppModel, route: Route.NoteProposal) {
    val c = wp.colors
    val phone = wp.isPhone
    val selection = remember(route) { model.noteSelection?.takeIf { it.ids == route.noteIds } }
    val reader = (model.session as? Session.Reader)?.profile?.id
    val client = model.client
    if (selection == null || client == null || reader == null) {
        Page(model) {
            WpText(stringResource(Res.string.notes_suggest_changes), if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold)
            WpText(stringResource(Res.string.notes_proposal_reselect), 16f, c.text2, lineHeight = 1.45f)
            WpButton(stringResource(Res.string.notes_back_to_notes), { model.back() }, compact = true)
        }
        return
    }
    val api = remember(client, reader) { client.proposalApi(reader) }
    val proposer = model.noteProposer
    val scope = rememberCoroutineScope()
    // Ids for new notes, one per change, kept across retries so a lost reply never makes two.
    val ids = remember(route) { HashMap<String, String>() }
    val newId: (String) -> String = { key -> ids.getOrPut(key) { operationUuid() } }
    var checked by remember(route) { mutableStateOf<CheckedProposal?>(null) }
    var asking by remember(route) { mutableStateOf(false) }
    var failure by remember(route) { mutableStateOf<String?>(null) }
    var asText by remember(route) { mutableStateOf(false) }
    val included = remember(route) { mutableStateListOf<String>() }
    val runs = remember(route) { mutableStateMapOf<String, ChangeRun>() }
    var busy by remember(route) { mutableStateOf(false) }
    // Said here, beside the changes, rather than in a passing notice that could cover their controls.
    var status by remember(route) { mutableStateOf<String?>(null) }

    fun ask() {
        asking = true
        failure = null
        scope.launch {
            runCatching { proposer.propose(selection) }
                .onSuccess { checked = checkProposal(it, selection) }
                .onFailure { failure = if (worthRetrying(it)) tr(Res.string.notes_proposal_unreachable, proposer.origin.label) else tr(Res.string.notes_proposal_none_this_time) }
            asking = false
        }
    }
    fun apply() {
        val proposal = checked ?: return
        busy = true
        scope.launch {
            for (change in proposal.changes) {
                if (change.key !in included) continue
                val run = runs[change.key] ?: ChangeRun(change)
                if (run.status !in setOf(ChangeStatus.Chosen, ChangeStatus.Waiting)) continue
                runs[change.key] = applyChange(run, api, newId)
            }
            val all = runs.values
            status = when {
                all.any { it.status == ChangeStatus.Waiting } -> tr(Res.string.notes_proposal_waiting)
                all.any { it.status == ChangeStatus.Conflict } -> tr(Res.string.notes_proposal_conflict)
                else -> all.count { it.status == ChangeStatus.Applied }.let { plural(Res.plurals.notes_proposal_applied, it, it) }
            }
            busy = false
        }
    }
    fun resolve(key: String, useNewer: Boolean) {
        val run = runs[key] ?: return
        busy = true
        scope.launch {
            runs[key] = resolveConflict(run, useNewer, api, newId)
            status = when (runs[key]?.status) {
                ChangeStatus.Applied -> tr(Res.string.notes_proposal_added_newer)
                ChangeStatus.Kept -> tr(Res.string.notes_proposal_left)
                else -> runs[key]?.message
            }
            busy = false
        }
    }
    fun undo(keys: List<String>) {
        busy = true
        scope.launch {
            for (key in keys) runs[key]?.let { runs[key] = undoChange(it, api) }
            val left = keys.mapNotNull { runs[it] }.filter { it.status != ChangeStatus.Undone }
            status = if (left.isEmpty()) tr(Res.string.notes_proposal_undone) else left.first().message
            busy = false
        }
    }

    val proposal = checked
    val started = runs.isNotEmpty()
    val applied = runs.filterValues { it.status == ChangeStatus.Applied }.keys.toList()
    val waiting = runs.values.any { it.status == ChangeStatus.Waiting }
    val surface = if (wp.reduceMotion) Modifier.presentOnChange(proposal, asking, runs.toMap(), busy) else Modifier
    Page(model, surface = surface, footer = {
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End),
            verticalArrangement = Arrangement.spacedBy(10.dp)) {
            when {
                proposal == null -> {
                    WpButton(stringResource(Res.string.common_cancel), { model.back() }, kind = ButtonKind.SECONDARY, enabled = !asking)
                    WpButton(stringResource(if (asking) Res.string.notes_proposal_suggesting else Res.string.notes_suggest_changes), ::ask,
                        icon = WpIcons.sparkles, enabled = !asking)
                }
                !started -> {
                    WpButton(stringResource(Res.string.notes_proposal_reject), {
                        model.notice = tr(Res.string.notes_proposal_nothing_changed)
                        model.back()
                    }, kind = ButtonKind.SECONDARY, enabled = !busy)
                    val n = included.size
                    WpButton(pluralStringResource(Res.plurals.notes_proposal_apply, n, n), ::apply, icon = WpIcons.check, enabled = !busy && n > 0)
                }
                else -> {
                    if (applied.size > 1) WpButton(stringResource(Res.string.notes_proposal_undo_all), { undo(applied) }, kind = ButtonKind.SECONDARY, icon = WpIcons.rotateCcw, enabled = !busy)
                    if (waiting) WpButton(stringResource(Res.string.common_try_again), ::apply, kind = ButtonKind.SECONDARY, icon = WpIcons.refreshCw, enabled = !busy)
                    WpButton(stringResource(Res.string.common_done), { model.back() }, enabled = !busy)
                }
            }
        }
    }) {
        WpText(stringResource(Res.string.notes_suggest_changes), if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold)
        Selected(model, selection)
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Top) {
            WpIconView(if (proposer.origin.external) WpIcons.externalLink else WpIcons.shieldCheck, 18f, c.text2)
            val origin = proposal?.origin ?: proposer.origin
            val made = proposal != null
            WpText(said(origin, selection, made) { disclosure(origin, selection, made) }, 15f, c.text2,
                Modifier.weight(1f), lineHeight = 1.4f)
        }
        failure?.let { WpText(it, 15f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }) }
        if (proposal == null) return@Page
        if (proposal.changes.isEmpty() && proposal.rejected.isEmpty()) {
            WpText(stringResource(Res.string.notes_proposal_nothing), 17f, c.text2)
            return@Page
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            WpText(stringResource(Res.string.notes_proposal_by, proposal.origin.label), 16f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
            WpButton(stringResource(if (asText) Res.string.notes_proposal_show_changes else Res.string.notes_proposal_show_text), { asText = !asText }, kind = ButtonKind.SECONDARY,
                icon = WpIcons.textQuote, compact = true)
        }
        status?.let { WpText(it, 15f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.4f) }
        if (asText) {
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusCard.dp)).background(c.fill1).padding(20.dp)) {
                SelectionContainer { WpText(said(selection, proposal) { proposalText(selection, proposal) }, 16f, c.text1, lineHeight = 1.5f) }
            }
        } else {
            if (!started && proposal.changes.isNotEmpty()) WpText(stringResource(Res.string.notes_proposal_until_applied), 15f, c.text2)
            for (change in proposal.changes) key(change.key) {
                val run = runs[change.key]
                ChangeCard(change, run, included = change.key in included, locked = started || busy,
                    toggle = { if (change.key in included) included.remove(change.key) else included.add(change.key) },
                    resolve = { resolve(change.key, it) }, undo = { undo(listOf(change.key)) }, busy = busy)
            }
        }
        if (proposal.rejected.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WpText(stringResource(Res.string.notes_proposal_not_shown), 15f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
            for (r in proposal.rejected) Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpIconView(WpIcons.circleAlert, 16f, c.text3)
                WpText(stringResource(Res.string.notes_proposal_rejected_line, partName(r.kind), r.reason), 14f, c.text2, Modifier.weight(1f), lineHeight = 1.35f)
            }
        }
    }
}

/** The selected range: how many notes, from where, each with its own words and passage. */
@Composable
private fun Selected(model: AppModel, selection: NoteSelection) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpText(said(selection) { tr(Res.string.notes_proposal_selected, selection.describe()) }, 15f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
        for (n in selection.notes) key(n.id) {
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill1).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)) {
                WpText(listOfNotNull(n.location, n.category.one).joinToString("  ·  "), 13f, c.text3, weight = FontWeight.Medium)
                if (n.prose.isNotBlank()) WpText(n.prose, 16f, c.text1, maxLines = 4, lineHeight = 1.4f)
                n.quote?.takeIf { it.isNotBlank() }?.let { WpText(it, 15f, c.text2, book = true, italic = true, maxLines = 3, lineHeight = 1.4f) }
                passageOf(model, n)?.let { WpButton(stringResource(Res.string.notes_read_passage), it, kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen, compact = true) }
            }
        }
    }
}

/** One change: what it does, the note before and after (the added words marked), and its sources. */
@Composable
private fun ChangeCard(
    change: ProposedChange, run: ChangeRun?, included: Boolean, locked: Boolean, busy: Boolean,
    toggle: () -> Unit, resolve: (Boolean) -> Unit, undo: () -> Unit,
) {
    val c = wp.colors
    val status = run?.status
    val i = rememberInteraction()
    val shape = RoundedCornerShape(wp.sizes.radiusCard.dp)
    // The whole card shows keyboard focus on its choice, as the kit's cards do.
    val choice = stringResource(if (included) Res.string.notes_proposal_included else Res.string.notes_proposal_not_included)
    Column(Modifier.fillMaxWidth().clip(shape).background(if (included) c.fill2 else c.fill1)
        .then(if (i.focused) Modifier.border(3.dp, c.focusRing, shape) else Modifier).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        // Once a change has run it is no longer a choice: it reads as its label and its outcome.
        Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {
            if (status == null) {
                toggleableState = ToggleableState(included)
                stateDescription = choice
            }
        }.then(if (locked) Modifier else Modifier.wpTap(i, toggle, role = Role.Checkbox)),
            horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(change.block.label, 16f, c.text1, weight = FontWeight.SemiBold)
                WpText(change.plain, 13f, c.text3, maxLines = 3)
            }
            if (status == null) WpSwitch(included)
            else WpText(stringResource(statusLabel(status)), 14f, c.text2, weight = FontWeight.Medium)
        }
        for (edit in change.edits) {
            val added = addedRange(change, edit.after)
            val before: @Composable (Modifier) -> Unit = { area ->
                Column(area, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    WpText(edit.note.location?.let { stringResource(Res.string.notes_proposal_before_at, it) } ?: stringResource(Res.string.notes_before), 13f, c.text3, weight = FontWeight.Medium)
                    WpText(edit.note.body.ifBlank { stringResource(Res.string.notes_highlight_only) }, 16f, c.text3, maxLines = 6, lineHeight = 1.4f)
                }
            }
            val after: @Composable (Modifier) -> Unit = { area ->
                Column(area, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    WpText(stringResource(Res.string.notes_after), 13f, c.text3, weight = FontWeight.Medium)
                    WpText(edit.after, 16f, c.text1, maxLines = 8, lineHeight = 1.4f, marks = listOfNotNull(added), mark = c.selected)
                }
            }
            // Side by side where there's room; one above the other on a phone or with large text.
            BoxWithConstraints(Modifier.fillMaxWidth()) {
                if (maxWidth >= 520.dp) Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                    before(Modifier.weight(1f))
                    after(Modifier.weight(1f))
                } else Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    before(Modifier.fillMaxWidth())
                    after(Modifier.fillMaxWidth())
                }
            }
        }
        change.anchor?.let { anchor ->
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                WpText(stringResource(Res.string.notes_proposal_new_note, anchor.headline.take(60)), 13f, c.text3, weight = FontWeight.Medium)
                if (change.block == ProposalBlock.Flashcard) {
                    WpText(stringResource(Res.string.notes_proposal_question, change.value), 16f, c.text1, lineHeight = 1.4f)
                    WpText(stringResource(Res.string.notes_proposal_answer, change.answer.toString()), 16f, c.text1, lineHeight = 1.4f)
                } else WpText(change.value, 16f, c.text1, lineHeight = 1.4f)
            }
        }
        if (change.sources.isNotEmpty()) {
            val from = change.sources.joinToString(", ") { it.location ?: it.bookTitle }
            WpText(stringResource(Res.string.notes_proposal_from, from), 13f, c.text3)
        }
        run?.message?.let { WpText(it, 14f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }) }
        run?.conflict?.let { now ->
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.raised).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WpText(stringResource(Res.string.notes_proposal_conflict_title), 15f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
                WpText(stringResource(Res.string.notes_proposal_now), 13f, c.text3, weight = FontWeight.Medium)
                WpText(now.body.ifBlank { stringResource(Res.string.notes_highlight_only) }, 16f, c.text2, lineHeight = 1.4f)
                val rebased = withChange(change.block, change.value, now.body)
                WpText(stringResource(Res.string.notes_proposal_with_change), 13f, c.text3, weight = FontWeight.Medium)
                WpText(rebased, 16f, c.text1, lineHeight = 1.4f, marks = listOfNotNull(addedRange(change, rebased)), mark = c.selected)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(stringResource(Res.string.notes_proposal_add_newer), { resolve(true) }, enabled = !busy, compact = true)
                    WpButton(stringResource(Res.string.notes_proposal_keep), { resolve(false) }, kind = ButtonKind.SECONDARY, enabled = !busy, compact = true)
                }
            }
        }
        if (status == ChangeStatus.Applied && (run.done.isNotEmpty() || run.created != null))
            WpButton(stringResource(Res.string.notes_proposal_undo), undo, kind = ButtonKind.SECONDARY, icon = WpIcons.rotateCcw, enabled = !busy, compact = true)
    }
}

private fun statusLabel(s: ChangeStatus): StringResource = when (s) {
    ChangeStatus.Chosen -> Res.string.notes_proposal_included
    ChangeStatus.Applied -> Res.string.notes_status_applied
    ChangeStatus.Conflict -> Res.string.notes_status_conflict
    ChangeStatus.Waiting -> Res.string.notes_status_waiting
    ChangeStatus.Refused -> Res.string.notes_status_refused
    ChangeStatus.Undone -> Res.string.notes_status_undone
    ChangeStatus.Kept -> Res.string.notes_status_kept
}

/**
 * Text a suspend function words, such as one that counts with plural(), shown once it's ready. It's ready within a
 * frame: every string is already loaded.
 */
@Composable
private fun said(vararg keys: Any?, words: suspend () -> String): String {
    val locale = LocalUiLocale.current
    return produceState("", locale, *keys) { value = words() }.value
}

/** Where the added words sit in [after]: a title at the start, a tag at the end. */
private fun addedRange(change: ProposedChange, after: String): IntRange? = when (change.block) {
    ProposalBlock.Title -> after.indexOf(change.value).takeIf { it == 0 }?.let { 0 until change.value.length }
    ProposalBlock.Tag, ProposalBlock.Link -> after.lastIndexOf("#${change.value}").takeIf { it >= 0 && it + change.value.length + 1 == after.length }
        ?.let { it until after.length }
    else -> null
}
