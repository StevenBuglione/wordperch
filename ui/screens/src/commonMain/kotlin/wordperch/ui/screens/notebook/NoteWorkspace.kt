package wordperch.ui.screens.notebook

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.client.ApiException
import wordperch.client.DisplayNote
import wordperch.client.ReaderNote
import wordperch.client.ReaderNoteInput
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.ToolbarButton
import wordperch.ui.screens.failure
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_back
import wordperch.ui.screens.resources.common_discard
import wordperch.ui.screens.resources.common_discard_changes
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.common_keep_editing
import wordperch.ui.screens.resources.common_saving
import wordperch.ui.screens.resources.notes_again
import wordperch.ui.screens.resources.notes_all_books
import wordperch.ui.screens.resources.notes_all_types
import wordperch.ui.screens.resources.notes_change_book
import wordperch.ui.screens.resources.notes_chapter
import wordperch.ui.screens.resources.notes_choose_book_intro
import wordperch.ui.screens.resources.notes_choose_passage
import wordperch.ui.screens.resources.notes_compact
import wordperch.ui.screens.resources.notes_edit_note
import wordperch.ui.screens.resources.notes_entries_count
import wordperch.ui.screens.resources.notes_export_all
import wordperch.ui.screens.resources.notes_export_book
import wordperch.ui.screens.resources.notes_find_book
import wordperch.ui.screens.resources.notes_got_it
import wordperch.ui.screens.resources.notes_hide
import wordperch.ui.screens.resources.notes_keep_highlight_only
import wordperch.ui.screens.resources.notes_list_size
import wordperch.ui.screens.resources.notes_new_note
import wordperch.ui.screens.resources.notes_no_books
import wordperch.ui.screens.resources.notes_no_text_here
import wordperch.ui.screens.resources.notes_note_options
import wordperch.ui.screens.resources.notes_open_book
import wordperch.ui.screens.resources.notes_open_note
import wordperch.ui.screens.resources.notes_order_book
import wordperch.ui.screens.resources.notes_order_chapter
import wordperch.ui.screens.resources.notes_order_recent
import wordperch.ui.screens.resources.notes_panel_flashcards
import wordperch.ui.screens.resources.notes_panel_sources
import wordperch.ui.screens.resources.notes_panel_types
import wordperch.ui.screens.resources.notes_practice_all
import wordperch.ui.screens.resources.notes_recall_fallback
import wordperch.ui.screens.resources.notes_refresh
import wordperch.ui.screens.resources.notes_related
import wordperch.ui.screens.resources.notes_resolve_failed
import wordperch.ui.screens.resources.notes_return
import wordperch.ui.screens.resources.notes_reveal_answer
import wordperch.ui.screens.resources.notes_reveal_passage
import wordperch.ui.screens.resources.notes_reveal_word
import wordperch.ui.screens.resources.notes_review
import wordperch.ui.screens.resources.notes_review_complete
import wordperch.ui.screens.resources.notes_review_progress
import wordperch.ui.screens.resources.notes_review_revisited
import wordperch.ui.screens.resources.notes_roomy
import wordperch.ui.screens.resources.notes_save_changes
import wordperch.ui.screens.resources.notes_save_flashcard
import wordperch.ui.screens.resources.notes_save_highlight
import wordperch.ui.screens.resources.notes_save_note
import wordperch.ui.screens.resources.notes_save_reflection
import wordperch.ui.screens.resources.notes_saved_offline
import wordperch.ui.screens.resources.notes_show
import wordperch.ui.screens.resources.notes_sort_by
import wordperch.ui.screens.resources.notes_tags_everywhere
import wordperch.ui.screens.resources.notes_unavailable
import wordperch.ui.screens.resources.notes_unavailable_detail
import wordperch.ui.screens.library.loadHome
import wordperch.ui.screens.library.positionCaption
import wordperch.ui.screens.reader.Passage
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.reader.paragraphs
import wordperch.ui.screens.rememberCover
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.settings.NoteOrder
import wordperch.ui.screens.shortTyping
import wordperch.ui.screens.study.DueCards
import wordperch.ui.screens.study.StudyFields
import wordperch.ui.screens.study.StudyForm
import wordperch.ui.screens.study.rememberStudyEditor
import wordperch.ui.screens.study.studyDraft

/** Use a single destination for a task, so neither the dock nor the list can take input behind it. */
@Composable
internal fun NoteWorkspace(model: AppModel, panel: String, selected: DisplayNote?, visible: List<DisplayNote>, index: NoteIndex,
                           scope: DisplayNote?, reload: () -> Unit, practiceAll: () -> Unit, close: () -> Unit, selectSource: (String?) -> Unit,
                           selectNote: (DisplayNote) -> Unit, category: String, choices: List<DisplayNote>,
                           chooseCategory: (String) -> Unit, onTag: (String) -> Unit, onSaved: (String) -> Unit, fallback: @Composable () -> Unit) {
    val tv = wp.isTv
    val c = wp.colors
    val initial = scope?.bookId?.let { it to scope.bookTitle } ?: model.lastBook
    var newId by rememberSaveable(panel) { mutableStateOf(initial?.first) }
    var newTitle by rememberSaveable(panel) { mutableStateOf(initial?.second.orEmpty()) }
    val title = stringResource(when (panel) {
        "due" -> Res.string.notes_panel_flashcards
        "review" -> Res.string.notes_review
        "edit" -> Res.string.notes_edit_note
        "options" -> Res.string.notes_note_options
        "sources" -> Res.string.notes_panel_sources
        "types" -> Res.string.notes_panel_types
        "new" -> Res.string.notes_new_note
        else -> return fallback()
    })
    val typing = shortTyping() && panel in setOf("new", "edit")
    val back = remember { FocusRequester() }
    val backAction = { model.back(); Unit }
    if (tv && panel != "due") LaunchedEffect(panel) { back.requestFocus() }
    Column(Modifier.fillMaxSize().windowInsetsPadding(LocalNoteTop.current).imePadding().pullToDismiss(backAction)
        .padding(horizontal = if (tv) 100.dp else 20.dp)
        .padding(top = if (typing) 4.dp else if (tv) 76.dp else 12.dp, bottom = if (typing) 6.dp else if (tv) 72.dp else if (LocalShortPhone.current) 12.dp else 24.dp),
        horizontalAlignment = Alignment.CenterHorizontally) {
        Column(Modifier.widthIn(max = if (tv) 1140.dp else 680.dp).fillMaxSize(),
            verticalArrangement = Arrangement.spacedBy(if (tv) 32.dp else if (LocalShortPhone.current) 10.dp else 16.dp)) {
            if (!typing) Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Box(Modifier.focusRequester(back)) { ToolbarButton(WpIcons.chevronLeft, stringResource(Res.string.common_back), action = backAction) }
                WpText(title, if (tv) 46f else 26f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.Bold)
            }
            when (panel) {
                "new" -> {
                    val id = newId
                    if (id == null) ChooseBook(model, scope) { book -> newId = book.id; newTitle = book.title }
                    else key(id) { NewEntry(model, id, newTitle, index, close, onSaved) { newId = null } }
                }
                "edit" -> if (selected != null) key(selected.id) { EditEntry(model, selected, index, close, onSaved) } else MissingNote(close)
                "types" -> {
                    val counts = remember(choices) { choices.groupingBy { it.category }.eachCount() }
                    val tags = remember(index) { index.popularTags() }
                    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        val kinds = listOf(Triple("all", stringResource(Res.string.notes_all_types), choices.size)) +
                            NoteKind.entries.mapNotNull { k -> counts[k]?.let { Triple(k.name, k.many, it) } }
                        kinds.forEach { (id, label, count) ->
                            WpButton("$label  ·  $count", { chooseCategory(id) }, Modifier.fillMaxWidth(),
                                kind = if (id == category) ButtonKind.PRIMARY else ButtonKind.SECONDARY)
                        }
                        if (tags.isNotEmpty()) {
                            WpText(stringResource(Res.string.notes_tags_everywhere), if (tv) 26f else 16f, c.text2, weight = FontWeight.SemiBold)
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                tags.forEach { tag -> WpChip("#$tag", false, { onTag(tag) }) }
                            }
                        }
                    }
                }
                "sources" -> {
                    val groups = remember(index) { index.all.groupBy { it.sourceKey }.values.sortedBy { it.first().bookTitle.lowercase() } }
                    LazyColumn(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        item { SourceBook(model, null, stringResource(Res.string.notes_all_books), null) { selectSource(null) } }
                        items(groups, key = { it.first().sourceKey }) { notes ->
                            val source = notes.first()
                            SourceBook(model, source.bookId, source.bookTitle, pluralStringResource(Res.plurals.notes_entries_count, notes.size, notes.size)) {
                                selectSource(source.sourceKey)
                            }
                        }
                    }
                }
                "due" -> DueCards(model, visible, close, selectNote)
                "review" -> Review(model, visible, close, selectNote)
                "options" -> {
                    val style = model.style.value
                    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                        WpText(stringResource(Res.string.notes_sort_by), if (tv) 26f else 16f, c.text2, weight = FontWeight.SemiBold)
                        WpSegmented(NoteOrder.entries.map { stringResource(orderLabel(it)) }, style.noteOrder.ordinal,
                            { model.style.apply(style.copy(noteOrder = NoteOrder.entries[it])) }, Modifier.fillMaxWidth())
                        WpText(stringResource(Res.string.notes_list_size), if (tv) 26f else 16f, c.text2, weight = FontWeight.SemiBold)
                        WpSegmented(listOf(stringResource(Res.string.notes_roomy), stringResource(Res.string.notes_compact)), if (style.compactNotes) 1 else 0,
                            { model.style.apply(style.copy(compactNotes = it == 1)) }, Modifier.fillMaxWidth())
                        visible.firstOrNull()?.let { preview ->
                            NoteRow(model, preview, active = true, pinned = false, modifier = Modifier, onFocus = {}, choose = null)
                        }
                        WpText(stringResource(Res.string.notes_related), if (tv) 26f else 16f, c.text2, weight = FontWeight.SemiBold)
                        WpSegmented(listOf(stringResource(Res.string.notes_show), stringResource(Res.string.notes_hide)), if (style.connections) 0 else 1,
                            { model.style.apply(style.copy(connections = it == 0)) }, Modifier.fillMaxWidth())
                        Box(Modifier.fillMaxWidth().height(1.dp).background(c.hairline))
                        if (visible.isNotEmpty()) WpButton(stringResource(Res.string.notes_practice_all), practiceAll,
                            kind = ButtonKind.SECONDARY, icon = WpIcons.sparkles)
                        WpButton(stringResource(Res.string.notes_refresh), { close(); reload() }, kind = ButtonKind.SECONDARY, icon = WpIcons.refreshCw)
                        if (!tv && model.platform.canExport && model.session is Session.Reader) {
                            val id = scope?.bookId
                            WpButton(stringResource(if (id == null) Res.string.notes_export_all else Res.string.notes_export_book), {
                                close()
                                model.open(Route.Export(id, scope?.bookTitle.orEmpty()))
                            }, kind = ButtonKind.SECONDARY, icon = WpIcons.download)
                        }
                        WpButton(stringResource(Res.string.common_done), close)
                    }
                }
            }
        }
    }
}

/** How a note order is named where the notebook is sorted. */
private fun orderLabel(order: NoteOrder): StringResource = when (order) {
    NoteOrder.RECENT -> Res.string.notes_order_recent
    NoteOrder.BOOK -> Res.string.notes_order_book
    NoteOrder.CHAPTER -> Res.string.notes_order_chapter
}

private fun NoteIndex.popularTags() = tags.values.flatten().groupingBy { it }.eachCount()
    .entries.sortedByDescending { it.value }.map { it.key }

@Composable
private fun MissingNote(close: () -> Unit) = WpStateBlock(WpIcons.notebookPen, stringResource(Res.string.notes_unavailable),
    stringResource(Res.string.notes_unavailable_detail), primary = StateAction(stringResource(Res.string.notes_return), close))

@Composable
private fun SourceBook(model: AppModel, id: String?, title: String, subtitle: String?, choose: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val tv = wp.isTv
    val ink = if (i.focused) c.textOnPrimary else c.text1
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).wpTap(i, choose)
        .background(if (i.focused) c.primary else if (i.hovered) c.selected else c.fill1)
        .padding(if (tv) 20.dp else 12.dp), horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
        if (id != null) {
            val w = if (tv) 58.dp else 44.dp
            WpCover(title, dimensions = DpSize(w, w * 1.5f), radius = 6.dp) { CoverArt(model, id) }
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText(title, if (tv) 30f else 18f, ink, weight = FontWeight.SemiBold, maxLines = 2)
            subtitle?.let { WpText(it, if (tv) 24f else 14f, ink.copy(alpha = 0.74f), maxLines = 1) }
        }
        WpIconView(WpIcons.chevronRight, if (tv) 24f else 17f, ink)
    }
}

private data class NoteBookChoice(val id: String, val title: String, val subtitle: String?)

@Composable
private fun ChooseBook(model: AppModel, scope: DisplayNote?, select: (NoteBookChoice) -> Unit) {
    val c = wp.colors
    val text = rememberTextFieldState()
    val query = text.text.toString().trim()
    val list = rememberLoad(model.client, scope?.bookId, query) {
        if (query.isBlank()) {
            val home = model.loadHome()
            val current = scope?.bookId?.let { NoteBookChoice(it, scope.bookTitle, scope.location) }
            val books = listOfNotNull(home.featured) + home.reading + home.books
            (listOfNotNull(current) + books.map { NoteBookChoice(it.id, it.title, positionCaption(it) ?: it.author) }).distinctBy { it.id }
        } else {
            delay(200)
            val results = checkNotNull(model.client).search(query)
            (listOfNotNull(results.top) + results.books).distinctBy { it.id }.map { NoteBookChoice(it.id, it.title, it.author) }
        }
    }
    WpText(stringResource(Res.string.notes_choose_book_intro), 16f, c.text2)
    WpField(text, stringResource(Res.string.notes_find_book), Modifier.fillMaxWidth())
    when (val state = list.state) {
        Load.Loading -> Skeletons(3)
        is Load.Failed -> Failed(model, state, list.retry)
        is Load.Ready -> {
            if (state.value.isEmpty()) WpText(stringResource(Res.string.notes_no_books), 16f, c.text2)
            LazyColumn(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                items(state.value, key = { it.id }) { book ->
                    SourceBook(model, book.id, book.title, book.subtitle) { select(book) }
                }
            }
        }
    }
}

/** Looking up an anchor never creates a read range or moves a checkpoint. */
@Composable
private fun NewEntry(model: AppModel, id: String, title: String, index: NoteIndex, close: () -> Unit, onSaved: (String) -> Unit, changeBook: () -> Unit) {
    val anchor = rememberLoad(model.client, id) {
        val client = checkNotNull(model.client)
        val edition = client.prepare(id).editionId
        val manifest = client.manifest(edition)
        val progress = client.progress(edition)
        val inSection = manifest.blocks.filter { it.href == progress?.href }
        val block = inSection.lastOrNull { it.start <= (progress?.offset ?: 0) }
            ?: inSection.firstOrNull() ?: manifest.blocks.firstOrNull() ?: return@rememberLoad null
        val passage = paragraphAt(paragraphs(block, client.block(edition, block.id).text), progress?.offset ?: block.start)
            ?: return@rememberLoad null
        val chapter = client.bookDetail(id).sections.firstOrNull { it.href == block.href }?.chapter
        ReaderNoteInput(block.href, passage.start, minOf(passage.end, passage.start + 4000), passage.text.take(4000), chapter = chapter)
    }
    if ((anchor.state as? Load.Ready)?.value == null) {
        WpButton(stringResource(Res.string.notes_change_book), changeBook, kind = ButtonKind.SECONDARY, compact = true)
    }
    when (val state = anchor.state) {
        Load.Loading -> Skeletons(3)
        is Load.Failed -> Failed(model, state, anchor.retry)
        is Load.Ready -> {
            val at = state.value ?: return WpStateBlock(WpIcons.bookOpen, stringResource(Res.string.notes_choose_passage),
                stringResource(Res.string.notes_no_text_here),
                primary = StateAction(stringResource(Res.string.notes_open_book), { close(); model.open(Route.Reader(id, title)) }))
            val noteId = rememberSaveable(id, at.href, at.start) { operationUuid() }
            val draft = DisplayNote(noteId, "", title, at.chapter?.let { stringResource(Res.string.notes_chapter, it) }.orEmpty(), "", 0,
                kind = "note", quote = at.quote, bookId = id)
            EditEntry(model, draft, index, close, onSaved, at.copy(id = noteId), changeBook)
        }
    }
}

internal fun paragraphAt(rows: List<Passage>, offset: Int) =
    rows.firstOrNull { offset < it.end } ?: rows.lastOrNull()

@Composable
private fun EditEntry(model: AppModel, note: DisplayNote, index: NoteIndex, close: () -> Unit,
                      onSaved: (String) -> Unit, newNote: ReaderNoteInput? = null, changeBook: (() -> Unit)? = null) {
    val c = wp.colors
    val editor = rememberStudyEditor(note.body)
    val draft = editor.draft
    val mode = draft.mode
    val typed = draft.body
    val dirty = editor.dirty
    val unsaved by rememberUpdatedState(dirty)
    val scope = rememberCoroutineScope()
    var working by remember { mutableStateOf(false) }
    var discard by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val reader = (model.session as? Session.Reader)?.profile?.id ?: return MissingNote(close)
    val revision = note.revision
    if (revision == null && newNote == null) return MissingNote(close)
    var comparing by remember { mutableStateOf<ReaderNote?>(null) }
    val people by produceState(emptyList<String>(), note.bookId) {
        val id = note.bookId ?: return@produceState
        value = runCatching { model.client?.xray(id, "book", null, null, null)?.entries.orEmpty()
            .filter { it.kind == "person" }.map { it.name } }.getOrDefault(emptyList())
    }
    DisposableEffect(Unit) {
        val guard: () -> Boolean = {
            when {
                working -> true
                comparing != null -> { comparing = null; true }
                unsaved -> { discard = !discard; true }
                else -> false
            }
        }
        model.closeOverlay = guard
        onDispose { if (model.closeOverlay === guard) model.closeOverlay = null }
    }
    // A new note has its id before the first attempt, so a save sent twice is one note.
    val created = remember { newNote?.let { it.copy(id = it.id ?: operationUuid()) } }
    val queue = model.waitingNotes
    // Offline, the edit joins the reader's waiting notes and goes to the server in order with them.
    suspend fun keep(attempted: Boolean): Boolean {
        val bookId = note.bookId ?: return false
        val kept = if (created != null) queue.add(bookId, created.copy(body = typed), attempted)
            else queue.change(bookId, note.id, typed, revision, note.body)
        if (!kept) error = noteNotSaved
        else {
            if (attempted) model.notice = tr(Res.string.notes_saved_offline)
            onSaved(created?.id ?: note.id)
        }
        return kept
    }
    fun save(expected: Int?) {
        if (working) return
        working = true
        error = null
        scope.launch {
            try {
                // An earlier offline edit is still waiting: this one goes after it, never ahead.
                if (created == null && queue.waiting.any { it.id == note.id && !it.conflict }) {
                    keep(attempted = false)
                    return@launch
                }
                val client = checkNotNull(model.client)
                val saved = try {
                    if (created != null) client.addNote(checkNotNull(note.bookId), created.copy(body = typed), expectedReader = reader)
                    else client.changeNote(note.id, typed, checkNotNull(expected), reader)
                } catch (e: ApiException) {
                    if (created != null || e.code != "note_changed") throw e
                    // Compare against the latest revision, including if another edit raced the choice.
                    val latest = client.notes(checkNotNull(note.bookId)).notes.firstOrNull { it.id == note.id } ?: throw e
                    if (latest.body != typed) {
                        comparing = latest
                        return@launch
                    }
                    latest
                }
                queue.taken(saved)
                onSaved(saved.id)
            } catch (e: CancellationException) { throw e }
            catch (e: Throwable) {
                comparing = null
                if (!(worthRetrying(e) && note.bookId != null && keep(attempted = true)))
                    error = error ?: failure(e).message
            } finally { working = false }
        }
    }
    // An offline edit the server turned down because the note changed elsewhere: choose a version here.
    val waitingClash = if (created == null) queue.waiting.firstOrNull { it.id == note.id && it.conflict } else null
    var queued by remember { mutableStateOf<ReaderNote?>(null) }
    LaunchedEffect(waitingClash) {
        val clash = waitingClash ?: return@LaunchedEffect
        val id = note.bookId ?: return@LaunchedEffect
        queued = runCatching { model.client?.notes(id)?.notes?.firstOrNull { it.id == clash.id } }.getOrNull()
    }
    val latest = queued
    if (latest != null && waitingClash != null) {
        NoteComparison(model, latest, waitingClash.body.orEmpty(), working, defer = close, embedded = true) { keepMine ->
            if (!working) {
                working = true
                scope.launch {
                    try {
                        if (queue.resolve(latest.id, latest.revision.takeIf { keepMine }, waitingClash)) {
                            model.sendWaitingNotes()
                            onSaved(note.id)
                        } else error = tr(Res.string.notes_resolve_failed)
                        queued = null
                    } finally { working = false }
                }
            }
        }
        return
    }
    val synced = comparing
    if (synced != null) {
        NoteComparison(model, synced, typed, working, defer = { comparing = null }, embedded = true) { keepMine ->
            if (keepMine) save(synced.revision) else if (!working) onSaved(note.id)
        }
        return
    }
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(14.dp)) {
            if (!shortTyping()) Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                WpText(listOfNotNull(note.bookTitle, note.location).filter { it.isNotBlank() }.joinToString("  ·  "), 15f, c.text2,
                    Modifier.weight(1f), weight = FontWeight.SemiBold, maxLines = 2)
                if (changeBook != null && !dirty && !working)
                    WpButton(stringResource(Res.string.notes_change_book), changeBook, kind = ButtonKind.SECONDARY, compact = true)
            }
            if (!shortTyping()) note.quote?.let { WpText(it, 19f, c.text2, book = true, italic = true, lineHeight = 1.4f, maxLines = if (LocalShortPhone.current) 1 else 4) }
            val tags = remember(index) { index.popularTags() }
            StudyFields(editor, index.forms, people, tags, autoFocus = true)
        }
        if (discard) {
            WpText(stringResource(Res.string.common_discard_changes), 17f, c.text1, weight = FontWeight.Medium)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WpButton(stringResource(Res.string.common_keep_editing), { discard = false }, compact = true)
                WpButton(stringResource(Res.string.common_discard), close, kind = ButtonKind.SECONDARY, compact = true)
            }
        } else {
            error?.let { WpText(it, 15f, c.error, lineHeight = 1.4f) }
            val action = when {
                working -> Res.string.common_saving
                mode == StudyForm.Card -> Res.string.notes_save_flashcard
                mode == StudyForm.Reflection -> Res.string.notes_save_reflection
                newNote != null -> if (typed.isBlank()) Res.string.notes_save_highlight else Res.string.notes_save_note
                typed.isBlank() -> Res.string.notes_keep_highlight_only
                else -> Res.string.notes_save_changes
            }
            WpButton(stringResource(action), {
                save(revision)
            }, enabled = (newNote != null || dirty) && draft.complete && !working && typed.length <= 8000)
        }
    }
}

/** Active recall from the reader's selection. A retry goes to the end, never into the saved notes. */
@Composable
private fun Review(model: AppModel, entries: List<DisplayNote>, close: () -> Unit, open: (DisplayNote) -> Unit) {
    val tv = wp.isTv
    val c = wp.colors
    val k = if (tv) 1.5f else 1f
    val cards = remember(entries) { entries.associateBy { it.id } }
    var queue by rememberSaveable { mutableStateOf(entries.map { it.id }) }
    var revealed by rememberSaveable { mutableStateOf(false) }
    val card = queue.firstOrNull()?.let(cards::get)
    if (card == null) {
        WpStateBlock(WpIcons.circleCheck, stringResource(Res.string.notes_review_complete),
            pluralStringResource(Res.plurals.notes_review_revisited, entries.size, entries.size),
            primary = StateAction(stringResource(Res.string.common_done), close))
        return
    }
    fun advance(again: Boolean) {
        queue = queue.drop(1) + if (again) listOf(card.id) else emptyList()
        revealed = false
    }
    val recall = remember(card) { recallPrompt(card) }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(22.dp, Alignment.CenterVertically)) {
        WpText(stringResource(Res.string.notes_review_progress, entries.size - queue.size + 1, entries.size), 15f * k, c.text2)
        Box(Modifier.fillMaxWidth().height(5.dp).background(c.fill2, CircleShape)) {
            Box(Modifier.fillMaxWidth((entries.size - queue.size + 1).toFloat() / entries.size.coerceAtLeast(1))
                .height(5.dp).background(c.primary, CircleShape))
        }
        val art = rememberAmbient(rememberCover(model, card.bookId))
        val tint = if (!wp.a11y.solid && model.style.value.ambient) art?.tint else null
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(28.dp)).background(c.raised)
            .background(androidx.compose.ui.graphics.Brush.verticalGradient(listOf(tint?.copy(alpha = 0.35f) ?: c.fill1, c.raised)))
            .padding(if (tv) 36.dp else 24.dp), verticalArrangement = Arrangement.spacedBy(26.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                card.bookId?.let { id ->
                    val w = if (tv) 66.dp else 45.dp
                    WpCover(card.bookTitle, dimensions = DpSize(w, w * 1.5f), radius = 6.dp, lifted = true) { CoverArt(model, id) }
                }
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    WpText(card.bookTitle, 17f * k, c.text1, weight = FontWeight.SemiBold, maxLines = 2)
                    WpText(listOfNotNull(card.location, card.category.one).joinToString("  ·  "), 14f * k, c.text2)
                }
            }
            WpText(recall.first, 27f * k, c.text1, book = true, lineHeight = 1.32f)
        }
        if (!revealed) WpButton(stringResource(if (studyDraft(card.body).mode != StudyForm.Note) Res.string.notes_reveal_answer
            else if (recall.first.contains("_____")) Res.string.notes_reveal_word else Res.string.notes_reveal_passage), { revealed = true }, icon = WpIcons.eye)
        else {
            WpText(recall.second, 22f * k, c.text2, book = true, italic = true, lineHeight = 1.4f)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                WpButton(stringResource(Res.string.notes_got_it), { advance(false) }, compact = true)
                WpButton(stringResource(Res.string.notes_again), { advance(true) }, kind = ButtonKind.SECONDARY, compact = true)
                WpButton(stringResource(Res.string.notes_open_note), { open(card) }, kind = ButtonKind.SECONDARY, compact = true)
            }
        }
    }
}

internal fun recallPrompt(n: DisplayNote): Pair<String, String> {
    val draft = studyDraft(n.body)
    if (draft.mode != StudyForm.Note) return draft.front.readingCopy() to draft.back.readingCopy()
    val line = n.headline.trim()
    val source = n.quote?.trim()?.takeIf { it.isNotEmpty() && it != line }
    if (source != null) return line to source
    val gap = Regex("""[\p{L}\p{N}]{3,}""").findAll(line).maxByOrNull { it.value.length }
    return if (gap != null) line.replaceRange(gap.range, "_____") to line
    else tr(Res.string.notes_recall_fallback) to line
}
