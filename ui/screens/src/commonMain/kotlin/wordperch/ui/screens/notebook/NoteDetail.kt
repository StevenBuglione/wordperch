package wordperch.ui.screens.notebook

import wordperch.ui.tokens.Motion
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.client.DisplayNote
import wordperch.client.noteTags
import wordperch.study.StudyRequest
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.ToolbarButton
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.notes_ask
import wordperch.ui.screens.resources.notes_ask_question
import wordperch.ui.screens.resources.notes_back_to_list
import wordperch.ui.screens.resources.notes_changed_elsewhere
import wordperch.ui.screens.resources.notes_edit_note
import wordperch.ui.screens.resources.notes_history
import wordperch.ui.screens.resources.notes_on_passage
import wordperch.ui.screens.resources.notes_open_book
import wordperch.ui.screens.resources.notes_place_it
import wordperch.ui.screens.resources.notes_pin
import wordperch.ui.screens.resources.notes_pinned
import wordperch.ui.screens.resources.notes_pinned_from_ask
import wordperch.ui.screens.resources.notes_read_passage
import wordperch.ui.screens.resources.notes_related
import wordperch.ui.screens.resources.notes_tab_explain
import wordperch.ui.screens.resources.notes_tab_note
import wordperch.ui.screens.resources.notes_tab_practice
import wordperch.ui.screens.resources.notes_unpin
import wordperch.ui.screens.resources.notes_waiting_to_sync
import wordperch.ui.screens.rememberCover
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.study.AskBook
import wordperch.ui.screens.study.PinnedParts
import wordperch.ui.screens.study.PinnedWorkspace
import wordperch.ui.screens.study.StudyForm
import wordperch.ui.screens.study.StudySurface
import wordperch.ui.screens.study.studyDraft

@Composable
internal fun NoteRow(model: AppModel, n: DisplayNote, active: Boolean, pinned: Boolean, modifier: Modifier,
                     sameBook: Boolean = false, onFocus: () -> Unit, choose: (() -> Unit)?,
                     /** While selecting notes for a suggestion: whether this one is chosen; null otherwise. */
                     checked: Boolean? = null) {
    val i = rememberInteraction()
    val tv = wp.isTv
    val c = wp.colors
    val compact = model.style.value.compactNotes
    val focused = i.focused
    val ink = if (focused) c.textOnPrimary else c.text1
    val soft = if (focused) ink.copy(alpha = 0.74f) else c.text2
    val shape = RoundedCornerShape(if (tv) 24.dp else 18.dp)
    if (tv) LaunchedEffect(focused) { if (focused) onFocus() }
    val fill = when { focused -> c.primary; active -> c.selected; i.hovered -> c.fill1; else -> Color.Transparent }
    Row(modifier.fillMaxWidth().semantics {
        selected = active
        if (checked != null) toggleableState = androidx.compose.ui.state.ToggleableState(checked)
    }
        .then(if (choose == null) Modifier else Modifier.wpTap(i, choose, role = if (checked != null) Role.Checkbox else Role.Button))
        .background(fill, shape)
        .padding(horizontal = if (tv) 20.dp else if (wp.isPhone) 3.dp else 15.dp, vertical = if (compact) 9.dp else if (tv) 21.dp else 15.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (tv) 22.dp else 15.dp)) {
        if (checked != null) {
            // On a focused row the fill is already primary: invert the mark so it stays visible.
            val mark = if (focused) c.textOnPrimary else c.primary
            Box(Modifier.size(if (tv) 32.dp else 24.dp).clip(CircleShape)
                .background(if (checked) mark else Color.Transparent)
                .border(1.5.dp, if (checked) mark else soft, CircleShape), contentAlignment = Alignment.Center) {
                if (checked) WpIconView(WpIcons.check, if (tv) 20f else 15f, if (focused) c.primary else c.textOnPrimary)
            }
        }
        val pinnedLabel = stringResource(Res.string.notes_pinned)
        if (!compact && n.bookId != null) {
            val w = if (tv) 64.dp else 45.dp
            if (sameBook) Box(Modifier.width(w), contentAlignment = Alignment.Center) {
                WpIconView(n.category.icon, if (tv) 28f else 20f, soft, Modifier.semantics { contentDescription = n.category.one })
            } else WpCover(n.bookTitle, dimensions = DpSize(w, w * 1.5f), radius = 6.dp) { CoverArt(model, n.bookId!!) }
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp)) {
                if (!sameBook || compact || n.bookId == null) WpIconView(n.category.icon, if (tv) 24f else 15f, soft, Modifier.semantics { contentDescription = n.category.one })
                WpText(listOfNotNull(n.bookTitle, n.location).joinToString("  ·  "), if (tv) 22f else 13f, soft,
                    Modifier.weight(1f), weight = FontWeight.Medium, maxLines = 1)
                if (pinned) WpIconView(WpIcons.bookmark, if (tv) 25f else 15f, ink, Modifier.semantics { contentDescription = pinnedLabel })
            }
            WpText(n.headline, if (tv) 29f else if (compact) 16f else 18f, ink, book = !compact, lineHeight = 1.28f,
                italic = n.category == NoteKind.HIGHLIGHT, maxLines = if (compact) 1 else 2)
        }
        if (wp.isPhone && !compact && choose != null && checked == null) WpIconView(WpIcons.chevronRight, 16f, soft)
    }
}

@Composable
internal fun NoteDetail(model: AppModel, index: NoteIndex, n: DisplayNote, pins: NotePins, split: Boolean,
                        refresh: () -> Unit, onStudy: () -> Unit, onBack: () -> Unit, onEdit: () -> Unit, onTag: (String) -> Unit, related: (DisplayNote) -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val k = if (tv) 1.48f else 1f
    val shape = RoundedCornerShape(if (tv) 36.dp else if (split) 28.dp else 0.dp)
    val art = rememberAmbient(rememberCover(model, n.bookId))
    val canWrite = !tv && model.session is Session.Reader
    val pinned = n.id in pins.ids
    val open = passageOf(model, n)
    val tint = if (model.style.value.ambient && !wp.a11y.solid) art?.tint else null
    val still = wp.reduceMotion

    val pad = if (tv) 42.dp else if (split) 30.dp else 20.dp
    val connections = model.style.value.connections
    val exact = remember(n, index, connections) { if (connections) index.onPassage(n) else emptyList() }
    val links = remember(n, index, connections) {
        if (connections) index.related(n, exact) else emptyList()
    }
    val metaSize = 14f * k
    val compact = LocalShortPhone.current
    val title = n.headline.trim()
    val isQuote = n.category == NoteKind.QUOTE || n.category == NoteKind.HIGHLIGHT
    val saved = remember(n) { studyDraft(n.body) }
    val body = if (saved.mode != StudyForm.Note) saved.back.readingCopy() else n.prose.takeIf { it.isNotBlank() && it != title }
    val passage = n.quote?.trim()?.takeIf { it.isNotBlank() && it != title && it != body && !title.contains(it.trim('“', '”').take(60)) }
    val book = n.bookId
    // Explain is Intelligence: no tab for it when the owner turned it off for this reader.
    val tabs = if (book != null && open != null && n.kind in setOf("note", "highlight") && model.canAsk)
        listOf("note", "explain", "practice") else listOf("note", "practice")
    var restored by remember(n.id) { mutableStateOf(model.studyReturn?.takeIf {
        it.book == book && it.origin.noteId == n.id && it.revision == n.revision && "explain" in tabs
    }) }
    SideEffect { if (restored != null && model.studyReturn === restored) model.studyReturn = null }
    var tab by remember(n.id) { mutableStateOf(if (restored != null) "explain" else "note") }
    Column(Modifier.fillMaxSize().pullToDismiss(onBack.takeUnless { split }).clip(shape)
        .background(if (split) c.raised else c.canvas)
        .background(Brush.verticalGradient(listOf(tint?.copy(alpha = 0.24f) ?: c.fill1, Color.Transparent)))
        .then(if (split) Modifier.border(1.dp, c.hairline, shape) else Modifier)
        .windowInsetsPadding(LocalNoteTop.current)
        .padding(horizontal = pad)) {
        Row(Modifier.fillMaxWidth().padding(top = if (tv && split) 30.dp else if (split) pad else if (compact) 4.dp else 12.dp,
            bottom = if (compact) 6.dp else 18.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 10.dp)) {
            if (!split) ToolbarButton(WpIcons.chevronLeft, stringResource(Res.string.notes_back_to_list), action = onBack)
            if (book != null && split) {
                val w = if (tv) 48.dp else 42.dp
                WpCover(n.bookTitle, dimensions = DpSize(w, w * 1.5f), radius = 6.dp, lifted = true) { CoverArt(model, book) }
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(n.bookTitle, 17f * k, c.text1, weight = FontWeight.SemiBold, maxLines = 2, lineHeight = 1.15f)
                val kind = if (saved.mode != StudyForm.Note) saved.mode.label else n.savedStudy?.title ?: n.category.one
                BoxWithConstraints(Modifier.fillMaxWidth()) {
                    val both = listOfNotNull(n.location, kind).joinToString("  ·  ")
                    val label = if (maxWidth < (185 * k).dp) n.location ?: kind else both
                    WpText(label, metaSize, c.text2, Modifier.clearAndSetSemantics { contentDescription = both }, maxLines = 1)
                }
                // A change kept on this device until the server has it, or held because the note changed elsewhere.
                val pending = if (tv) null else model.waitingNotes.waiting.lastOrNull { it.id == n.id }
                if (pending != null) WpText(stringResource(if (pending.conflict) Res.string.notes_changed_elsewhere else Res.string.notes_waiting_to_sync),
                    metaSize, c.text2, maxLines = 1)
            }
            ToolbarButton(if (pinned) WpIcons.bookmark else WpIcons.bookmarkPlus, stringResource(if (pinned) Res.string.notes_unpin else Res.string.notes_pin), pinned) {
                pins.toggle(n.id)
            }
            if (canWrite) historyOf(model, n)?.let { history ->
                ToolbarButton(WpIcons.history, stringResource(Res.string.notes_history), action = history)
            }
            if (canWrite && n.revision != null) ToolbarButton(WpIcons.penLine, stringResource(Res.string.notes_edit_note), action = onEdit)
        }
        val tabLabels = tabs.map { stringResource(tabLabel(it)) }
        WpSegmented(tabLabels, tabs.indexOf(tab).coerceAtLeast(0), {
            if (tabs[it] != tab) restored = null
            if (tabs[it] != "note") onStudy()
            tab = tabs[it]
        }, Modifier.fillMaxWidth())
        val motion = remember(n.id, tab) { Animatable(if (still) 1f else 0f) }
        LaunchedEffect(motion, still) { if (still) motion.snapTo(1f) else motion.animateTo(1f, tween(Motion.FADE)) }
        key(n.id, tab) {
            // Back from a passage puts TV focus on the note row. Present its text from
            // the beginning rather than restoring the old scroll to the action buttons.
            val scroll = if (tv && tab == "note") remember { ScrollState(0) } else rememberScrollState()
            val scope = rememberCoroutineScope()
            Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(scroll).graphicsLayer {
                alpha = motion.value
                translationY = 7.dp.toPx() * (1f - motion.value)
            }.padding(top = if (compact) 10.dp else 24.dp, bottom = pad + if (split) 0.dp else 42.dp),
                verticalArrangement = Arrangement.spacedBy(if (tv && tab != "explain") 26.dp else 18.dp,
                    if (tab == "practice") Alignment.CenterVertically else Alignment.Top)) {
                if (tab == "practice") {
                    NotePractice(n)
                    return@Column
                }
                if (tab == "explain" && book != null) {
                    StudySurface(model, AskBook(book, n.bookTitle), StudyRequest("explain", noteId = n.id),
                        restored = restored, revision = n.revision, refresh = refresh, resetScroll = { scope.launch { scroll.scrollTo(0) } }) {
                        val answer = rememberLoad(model.client, n.id, n.revision) {
                            val api = checkNotNull(model.client)
                            if (tv) api.displayAsk(book, passageQuestion, noteId = n.id)
                            else api.ask(book, passageQuestion, noteId = n.id)
                        }
                        NoteExplanation(model, n, answer, refresh)
                    }
                    return@Column
                }
                WpText(title, (if (title.length > 180) 21f else if (split) 30f else 27f) * k,
                    c.text1, Modifier.semantics { heading() }, book = true, italic = isQuote, lineHeight = 1.28f,
                    weight = if (title.length > 180) FontWeight.Normal else FontWeight.Medium)
                body?.let { WpText(it, 18f * k, c.text2, lineHeight = 1.48f) }
                passage?.let {
                    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                        Box(Modifier.fillMaxHeight().width(3.dp).background(c.text3, CircleShape))
                        WpText(it, 19f * k, c.text2, book = true, italic = true, lineHeight = 1.45f)
                    }
                }
                val labels = noteTags(n.body).filterNot { it == saved.mode.marker?.tag }
                if (labels.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    labels.forEach { tag -> WpChip("#$tag", false, { onTag(tag) }) }
                }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(9.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    if (open != null) WpButton(stringResource(Res.string.notes_read_passage), open, icon = WpIcons.bookOpen, compact = true)
                    else if (book != null && n.placement == "review")
                        WpButton(stringResource(Res.string.notes_place_it), { model.open(Route.PlaceNotes(book, n.bookTitle)) }, icon = WpIcons.notebookPen, compact = true)
                    else if (book != null) WpButton(stringResource(Res.string.notes_open_book), { model.open(Route.Book(book, n.bookTitle)) }, icon = WpIcons.bookOpen, compact = true)
                    if (book != null && model.canAsk) {
                        val question = title.takeIf { it.endsWith("?") && it.length in 2..300 && saved.mode != StudyForm.Card }
                        WpButton(stringResource(if (question != null) Res.string.notes_ask_question else Res.string.notes_ask),
                            { model.ask(question, book, n.bookTitle) },
                            kind = ButtonKind.SECONDARY, icon = WpIcons.sparkles, compact = true)
                    }
                }
                if (exact.isNotEmpty()) {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        WpText(stringResource(Res.string.notes_on_passage), 16f * k, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
                        exact.forEach { other ->
                            key(other.id) { PassageLink(other, k) { related(other) } }
                        }
                    }
                }
                if (book != null && !tv) {
                    val views = remember(book) { PinnedParts(model.platform.store, model.noteOwner() + "." + book) }
                    if (views.parts.isNotEmpty()) {
                        WpText(stringResource(Res.string.notes_pinned_from_ask), 16f * k, c.text1, weight = FontWeight.SemiBold)
                        PinnedWorkspace(views)
                    }
                }
                if (links.isNotEmpty()) {
                    WpText(stringResource(Res.string.notes_related), 16f * k, c.text1, Modifier.padding(top = 4.dp), weight = FontWeight.SemiBold)
                    links.forEach { (other, match) ->
                        val i = rememberInteraction()
                        val ink = if (i.focused) c.textOnPrimary else c.text1
                        Row(Modifier.fillMaxWidth().wpTap(i, { related(other) })
                            .background(if (i.focused) c.primary else if (i.hovered) c.fill2 else Color.Transparent, RoundedCornerShape(14.dp))
                            .padding(vertical = 9.dp, horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                WpText(listOfNotNull(other.location ?: other.bookTitle, match).joinToString("  ·  "), metaSize,
                                    ink.copy(alpha = 0.75f), maxLines = 1)
                                WpText(other.headline, 18f * k, ink, book = true, maxLines = 2, lineHeight = 1.3f)
                            }
                            WpIconView(WpIcons.chevronRight, 18f * k, ink)
                        }
                    }
                }
            }
        }
    }
}

/** A tab of a note, by its id: note, explain or practice. */
private fun tabLabel(id: String): StringResource = when (id) {
    "explain" -> Res.string.notes_tab_explain
    "practice" -> Res.string.notes_tab_practice
    else -> Res.string.notes_tab_note
}

@Composable
private fun PassageLink(other: DisplayNote, k: Float, open: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val ink = if (i.focused) c.textOnPrimary else c.text1
    val label = other.savedStudy?.shortcut ?: when (studyDraft(other.body).mode) {
        StudyForm.Note -> other.category.one
        StudyForm.Card -> StudyForm.Card.label
        StudyForm.Reflection -> StudyForm.Reflection.label
    }
    Row(Modifier.fillMaxWidth().wpTap(i, open)
        .background(when {
            i.focused -> c.primary
            i.hovered -> c.fill2
            else -> c.fill1
        }, RoundedCornerShape(16.dp))
        .padding(horizontal = (15 * k).dp, vertical = (12 * k).dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        WpIconView(other.category.icon, 19f * k, ink)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText(label, 15f * k, ink, weight = FontWeight.SemiBold)
            if (other.kind != "highlight") {
                WpText(other.headline, 17f * k, if (i.focused) ink else c.text2,
                    book = true, maxLines = 2, lineHeight = 1.28f)
            }
        }
        WpIconView(WpIcons.chevronRight, 18f * k, ink)
    }
}
