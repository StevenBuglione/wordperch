package wordperch.ui.screens.notebook

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.screens.i18n.stringResource
import wordperch.client.ReaderNote
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.notes_compare_intro
import wordperch.ui.screens.resources.notes_compare_keep_mine
import wordperch.ui.screens.resources.notes_compare_keep_synced
import wordperch.ui.screens.resources.notes_compare_later
import wordperch.ui.screens.resources.notes_compare_mine
import wordperch.ui.screens.resources.notes_compare_synced
import wordperch.ui.screens.resources.notes_compare_title
import wordperch.ui.screens.resources.notes_highlight_only
import wordperch.ui.screens.resources.notes_quoted
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.screens.reader.pageScrollEdges
import wordperch.ui.screens.study.StudyMotion

/** Compare the full text of two versions. Only an explicit version choice resolves the conflict. */
@Composable
internal fun NoteComparison(
    model: AppModel, synced: ReaderNote, mine: String, busy: Boolean, defer: () -> Unit, embedded: Boolean = false, choose: (Boolean) -> Unit,
) {
    val c = wp.colors
    val focus = remember { FocusRequester() }
    val close by rememberUpdatedState(defer)
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    // Over the reader it is a standard sheet (#74): its scrim, Back and Escape decide later, one step, and
    // nothing closes it while a version is being kept. Inside a note it is part of the note's own sheet.
    if (embedded) Compare(model, synced, mine, busy, close, true, choose, focus, safe)
    else WpModal({ if (!busy) close() }, hold = busy, dim = 0.48f) { Compare(model, synced, mine, busy, close, false, choose, focus, safe) }
}

@Composable
private fun Compare(
    model: AppModel, synced: ReaderNote, mine: String, busy: Boolean, close: () -> Unit, embedded: Boolean,
    choose: (Boolean) -> Unit, focus: FocusRequester, safe: WindowInsets,
) {
    val c = wp.colors
    val defer = close
    BoxWithConstraints(if (embedded) Modifier.fillMaxSize() else Modifier.fillMaxSize()
        .windowInsetsPadding(safe.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top))) {
        val docked = !embedded && wp.isPhone && maxHeight > maxWidth
        val short = maxHeight < 500.dp
        val paired = maxWidth >= 650.dp
        val gap = if (short) 10.dp else 16.dp
        val shape = if (docked) RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp) else RoundedCornerShape(28.dp)
        val placement = if (embedded) Modifier.align(Alignment.TopCenter)
        else if (docked) Modifier.align(Alignment.BottomCenter).heightIn(max = maxHeight * 0.87f)
        else Modifier.align(Alignment.Center).padding(if (short) 10.dp else 24.dp)
            .windowInsetsPadding(safe.only(WindowInsetsSides.Bottom)).widthIn(max = 850.dp).heightIn(max = 690.dp)
        Box(placement) {
            StudyMotion(model, synced.id to synced.revision) {
                LaunchedEffect(focus) { focus.requestFocus() }
                val title = stringResource(Res.string.notes_compare_title)
                Column(Modifier.fillMaxWidth().semantics {
                    paneTitle = title
                    dismiss { if (!busy) close(); !busy }
                }.focusProperties { onExit = { cancelFocusChange() } }.focusGroup()
                    .pullToDismiss(if (busy || embedded) null else LocalSheetDismiss.current ?: defer)
                    .clip(shape).background(c.raised).border(1.dp, c.hairline, shape)
                    .pointerInput(Unit) { detectTapGestures { } }
                    .then(if (docked) Modifier.windowInsetsPadding(safe.only(WindowInsetsSides.Bottom)) else Modifier)
                    .padding(horizontal = if (short) 16.dp else 20.dp)
                    .padding(top = if (short) 4.dp else 12.dp, bottom = if (short) 12.dp else 20.dp),
                    horizontalAlignment = Alignment.CenterHorizontally) {
                    if (docked) Box(Modifier.size(36.dp, 4.dp).background(c.text4, CircleShape))
                    Row(Modifier.fillMaxWidth().padding(top = if (docked) 6.dp else 0.dp),
                        verticalAlignment = Alignment.CenterVertically) {
                        WpText(title, if (short) 21f else 24f, c.text1,
                            Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
                        WpIconButton(WpIcons.x, stringResource(Res.string.notes_compare_later), { if (!busy) close() }, Modifier.focusRequester(focus).size(44.dp))
                    }
                    val scroll = rememberScrollState()
                    Column(Modifier.fillMaxWidth().weight(1f, fill = false).pageScrollEdges(scroll).verticalScroll(scroll),
                        verticalArrangement = Arrangement.spacedBy(gap)) {
                        WpText(stringResource(Res.string.notes_compare_intro), 15f, c.text2, lineHeight = 1.35f)
                        if (!short && synced.quote.isNotBlank()) {
                            Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                Box(Modifier.fillMaxHeight().width(3.dp).background(c.control, CircleShape))
                                WpText(stringResource(Res.string.notes_quoted, synced.quote.trim()), 17f, c.text2, Modifier.weight(1f),
                                    book = true, italic = true, maxLines = 3, lineHeight = 1.35f)
                            }
                        }
                        if (paired) {
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap)) {
                                NoteVersion(stringResource(Res.string.notes_compare_mine), mine, Modifier.weight(1f))
                                NoteVersion(stringResource(Res.string.notes_compare_synced), synced.body, Modifier.weight(1f))
                            }
                        } else {
                            NoteVersion(stringResource(Res.string.notes_compare_mine), mine, Modifier.fillMaxWidth())
                            NoteVersion(stringResource(Res.string.notes_compare_synced), synced.body, Modifier.fillMaxWidth())
                        }
                    }
                    Row(Modifier.fillMaxWidth().padding(top = gap), horizontalArrangement = Arrangement.spacedBy(gap)) {
                        WpButton(stringResource(Res.string.notes_compare_keep_mine), { choose(true) }, Modifier.weight(1f), enabled = !busy, compact = short)
                        WpButton(stringResource(Res.string.notes_compare_keep_synced), { choose(false) }, Modifier.weight(1f), enabled = !busy,
                            kind = ButtonKind.SECONDARY, compact = short)
                    }
                }
            }
        }
    }
}

@Composable
private fun NoteVersion(title: String, body: String, modifier: Modifier) {
    val c = wp.colors
    Column(modifier.clip(RoundedCornerShape(18.dp)).background(c.fill1).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)) {
        WpText(title, 14f, c.text2, Modifier.semantics { heading() }, weight = FontWeight.Medium)
        SelectionContainer {
            WpText(body.ifBlank { stringResource(Res.string.notes_highlight_only) }, 19f, c.text1, book = true, lineHeight = 1.35f)
        }
    }
}
