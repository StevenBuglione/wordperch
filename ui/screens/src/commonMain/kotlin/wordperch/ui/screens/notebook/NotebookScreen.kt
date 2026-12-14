package wordperch.ui.screens.notebook

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.client.DisplayNote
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
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.notes_all_books
import wordperch.ui.screens.resources.notes_all_types
import wordperch.ui.screens.resources.notes_browse_library
import wordperch.ui.screens.resources.notes_choose_book
import wordperch.ui.screens.resources.notes_choose_to_suggest
import wordperch.ui.screens.resources.notes_clear_search
import wordperch.ui.screens.resources.notes_due_count
import wordperch.ui.screens.resources.notes_empty_title
import wordperch.ui.screens.resources.notes_empty_tv
import wordperch.ui.screens.resources.notes_empty_write
import wordperch.ui.screens.resources.notes_entries_count
import wordperch.ui.screens.resources.notes_entries_shown
import wordperch.ui.screens.resources.notes_new_note
import wordperch.ui.screens.resources.notes_none_matching
import wordperch.ui.screens.resources.notes_none_matching_detail
import wordperch.ui.screens.resources.notes_none_pinned
import wordperch.ui.screens.resources.notes_note_options
import wordperch.ui.screens.resources.notes_notes_waiting
import wordperch.ui.screens.resources.notes_only_own
import wordperch.ui.screens.resources.notes_order_by_book
import wordperch.ui.screens.resources.notes_order_by_chapter
import wordperch.ui.screens.resources.notes_order_latest_first
import wordperch.ui.screens.resources.notes_original_gone
import wordperch.ui.screens.resources.notes_pinned
import wordperch.ui.screens.resources.notes_recent_entries
import wordperch.ui.screens.resources.notes_results_count
import wordperch.ui.screens.resources.notes_review
import wordperch.ui.screens.resources.notes_review_due
import wordperch.ui.screens.resources.notes_review_due_description
import wordperch.ui.screens.resources.notes_review_notes
import wordperch.ui.screens.resources.notes_reviews_waiting
import wordperch.ui.screens.resources.notes_saved_note_gone
import wordperch.ui.screens.resources.notes_search
import wordperch.ui.screens.resources.notes_select
import wordperch.ui.screens.resources.notes_selected_count
import wordperch.ui.screens.resources.notes_show_all
import wordperch.ui.screens.resources.notes_show_pinned
import wordperch.ui.screens.resources.notes_stop_selecting
import wordperch.ui.screens.resources.notes_suggest_changes
import wordperch.ui.screens.resources.notes_suggest_for
import wordperch.ui.screens.resources.notes_title
import wordperch.ui.screens.library.TvScrollSpec
import wordperch.ui.screens.library.loadHome
import wordperch.ui.screens.library.pageTop
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.settings.NoteOrder
import wordperch.ui.screens.study.dueCards
import wordperch.ui.screens.followsTabTop


/** Top inset an open note or editor pads inside its own background on a phone (see NotebookScreen). */
internal val LocalNoteTop = staticCompositionLocalOf { WindowInsets(0) }

@Composable
fun NotebookScreen(model: AppModel) {
    if (model.notebookView == "highlights") {
        HighlightsView(model)
        return
    }
    val owner = model.noteOwner()
    val book = rememberLoad(model.client, owner) { model.loadNotebook() }
    when (val st = book.state) {
        Load.Loading -> Column(Modifier.fillMaxSize().padding(top = pageTop())) { Skeletons(4) }
        is Load.Failed -> Failed(model, st, book.retry, Modifier.fillMaxSize())
        is Load.Ready -> key(owner) {
            // Edits saved offline show as the reader left them until the server has them.
            val waiting = model.waitingNotes.waiting
            val taken = model.waitingNotes.takenChanges
            val shown = remember(st.value, waiting, taken) {
                if (model.isTv) st.value else st.value.copy(notes = model.waitingNotes.overNotebook(st.value.notes, nowSeconds()))
            }
            Notebook(model, shown, book.refresh)
        }
    }
    if (!model.isTv) {
        // Waiting notes go to the server while the notebook is open, as they do from an open book.
        LaunchedEffect(owner) { while (true) { delay(30_000); model.sendWaitingNotes() } }
        // Once the server has taken them, show its copy, with revisions and anything changed elsewhere.
        val count = model.waitingNotes.waiting.size
        var before by remember(owner) { mutableIntStateOf(count) }
        LaunchedEffect(count) {
            if (count < before && book.state is Load.Ready) book.refresh()
            before = count
        }
    }
}

private fun nowSeconds(): Long = kotlin.time.Clock.System.now().epochSeconds

internal fun historyOf(model: AppModel, note: DisplayNote): (() -> Unit)? =
    if (note.kind == "highlight" || note.kind == "note") ({ model.open(Route.NoteHistory(note.id, note.bookTitle)) }) else null

internal fun passageOf(model: AppModel, note: DisplayNote): (() -> Unit)? {
    val id = note.bookId ?: return null
    val href = note.href ?: return null
    return { model.openPassage(id, note.bookTitle, href, note.quote) }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Notebook(model: AppModel, data: NotebookData, reload: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val style = model.style.value
    val index = remember(data) { NoteIndex(data.notes, data.forms) }
    val pins = remember { NotePins(model.platform.store, model.noteOwner()) }
    val search = rememberTextFieldState()
    var scope by rememberSaveable { mutableStateOf<String?>(null) }
    var category by rememberSaveable { mutableStateOf("all") }
    var selectedId by rememberSaveable { mutableStateOf<String?>(null) }
    var expanded by rememberSaveable { mutableStateOf(false) }
    var panel by rememberSaveable { mutableStateOf("") }
    // Selecting notes for a suggestion: the chosen ids, in the order chosen. Nothing is asked for yet.
    var choosing by rememberSaveable { mutableStateOf(false) }
    val chosen = remember { mutableStateListOf<String>() }
    val shortcut = model.notebookShortcut
    LaunchedEffect(shortcut) {
        if (shortcut == null) return@LaunchedEffect
        model.notebookShortcut = null
        scope = null
        category = "all"
        search.setTextAndPlaceCursorAtEnd("")
        when (shortcut) {
            NotebookShortcut.Due -> {
                expanded = false
                panel = "due"
            }
            is NotebookShortcut.Saved -> {
                val note = shortcut.resolve(data.notes)
                panel = ""
                selectedId = note?.id
                expanded = note != null
                if (note == null) model.notice = tr(Res.string.notes_saved_note_gone)
            }
        }
    }
    // On a wide screen the detail can have been open by default without a selected ID.
    // Select that same note even if saving an explanation has since reordered the list.
    val citation = remember { model.studyReturn?.takeIf { it.request.noteId != null } }
    LaunchedEffect(citation) {
        if (citation == null || model.studyReturn !== citation) return@LaunchedEffect
        val target = data.notes.singleOrNull { it.id == citation.request.noteId && it.bookId == citation.book }
        if (target == null || target.revision != citation.revision || passageOf(model, target) == null) {
            model.studyReturn = null
            model.notice = tr(Res.string.notes_original_gone)
        } else {
            selectedId = target.id
            expanded = true
        }
    }
    val query = search.text.toString()
    val scopeNote = data.notes.firstOrNull { it.sourceKey == scope }
    val base = remember(index, scopeNote, query, style.noteOrder) {
        index.filter(query, scopeNote?.sourceKey, "all", emptySet(), style.noteOrder)
    }
    val visible = remember(base, category, pins.ids) {
        when (category) {
            "all" -> base
            "pinned" -> base.filter { it.id in pins.ids }
            else -> base.filter { it.category.name == category }
        }
    }
    val selected = visible.firstOrNull { it.id == selectedId } ?: visible.firstOrNull()
    val list = rememberLazyListState().also { it.followsTabTop(model) }
    val find = remember { FocusRequester() }
    var findActive by remember { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    var previousFilter by rememberSaveable { mutableStateOf("") }
    val filter = "$query|$scope|$category|${style.noteOrder}"
    var linkVisits by remember(filter) { mutableIntStateOf(0) }
    LaunchedEffect(filter) {
        if (previousFilter.isNotEmpty() && filter != previousFilter) list.scrollToItem(0)
        previousFilter = filter
    }
    fun clear() {
        scope = null
        category = "all"
        search.setTextAndPlaceCursorAtEnd("")
        focus.clearFocus()
    }
    fun jump(n: DisplayNote) {
        if (n !in visible) clear()
        selectedId = n.id
        if (tv) linkVisits++
        expanded = true
        panel = ""
    }
    val newNote = { panel = "new" }
    // Note detail and editing hide the tab bar, which normally consumes the bottom inset.
    // Keep the scroll viewport above system navigation even with the keyboard dismissed.
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    BoxWithConstraints(Modifier.fillMaxSize().windowInsetsPadding(safe.only(WindowInsetsSides.Bottom)).imePadding()) {
        val split = maxWidth >= 845.dp && maxHeight >= 525.dp
        val short = maxHeight < 510.dp
        val phone = wp.isPhone
        val margin = if (tv) 96.dp else if (phone) 20.dp else 40.dp
        val inspect = !split && expanded && selected != null
        val overlay = panel.isNotEmpty() || inspect
        // On a phone the app frame leaves the status bar to an open note or editor (once the tab bar is hidden,
        // in the same frame), so its background reaches the top edge while its content stays below the inset.
        val noteTop = if (phone && overlay && model.hideNavigation) safe.only(WindowInsetsSides.Top) else WindowInsets(0)
        val anchor = remember { FocusRequester() }
        val top = if (phone) (if (short) 6.dp else 18.dp) else pageTop() + if (tv) 6.dp else 16.dp
        val bottom = if (phone) 20.dp else if (tv) 60.dp else 32.dp
        DisposableEffect(overlay) {
            model.hideNavigation = overlay
            model.backStep = {
                when {
                    panel.isNotEmpty() -> { panel = ""; true }
                    choosing -> { choosing = false; chosen.clear(); true }
                    inspect -> { expanded = false; true }
                    search.text.isNotEmpty() -> { search.setTextAndPlaceCursorAtEnd(""); focus.clearFocus(); true }
                    category != "all" || scope != null -> { clear(); true }
                    else -> false
                }
            }
            model.backStepWants = {
                panel.isNotEmpty() || choosing || inspect || search.text.isNotEmpty() || category != "all" || scope != null
            }
            model.onFind = if (overlay || data.notes.isEmpty()) null else ({ find.requestFocus() })
            onDispose { model.backStep = null; model.backStepWants = null; model.hideNavigation = false; model.onFind = null }
        }
        val select: (DisplayNote) -> Unit = { note ->
            focus.clearFocus()
            selectedId = note.id
            expanded = true
        }
        val detail: @Composable (DisplayNote) -> Unit = { note ->
            val compact = LocalShortPhone.current || (!tv && short && maxWidth >= 520.dp)
            // Android TV normally brings controls towards the centre. Keep the passage
            // still when the focused action and its focus ring already fit in this pane.
            val density = LocalDensity.current
            val spec = if (tv) remember(density) { with(density) { TvScrollSpec(24.dp.toPx(), 24.dp.toPx()) } }
                       else LocalBringIntoViewSpec.current
            CompositionLocalProvider(LocalShortPhone provides compact, LocalBringIntoViewSpec provides spec, LocalNoteTop provides noteTop) {
                NoteDetail(model, index, note, pins, split, refresh = { selectedId = note.id; reload() },
                    onStudy = { selectedId = note.id; expanded = true },
                    onBack = { expanded = false }, onEdit = { panel = "edit" },
                    onTag = { tag -> clear(); search.setTextAndPlaceCursorAtEnd("#$tag"); expanded = false },
                    related = ::jump)
            }
        }
        if (panel.isNotEmpty()) {
            CompositionLocalProvider(LocalNoteTop provides noteTop) { NoteWorkspace(model, panel, selected, visible, index, scopeNote, reload, practiceAll = { panel = "review" },
                close = { panel = "" }, selectSource = { scope = it; category = "all"; panel = ""; expanded = false },
                selectNote = ::jump, category = category, choices = base, chooseCategory = { category = it; panel = ""; expanded = false },
                onTag = { clear(); search.setTextAndPlaceCursorAtEnd("#$it"); panel = ""; expanded = false }, onSaved = { id ->
                    panel = ""
                    selectedId = id
                    clear()
                    // A change kept on this device is already shown; the server can't be asked yet.
                    if (model.waitingNotes.waiting.none { it.id == id }) reload()
                }, fallback = { selected?.let { detail(it) } }) }
            return@BoxWithConstraints
        }
        val action: (String) -> Unit = { panel = it }
        val canWrite = model.session is Session.Reader && !tv
        val hasNotes = data.notes.isNotEmpty()
        val multiple = remember(index) { data.notes.distinctBy { it.sourceKey }.size > 1 }
        val searchBox: @Composable (Modifier) -> Unit = { area ->
            Row(area, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                WpField(search, stringResource(Res.string.notes_search), Modifier.weight(1f).focusRequester(find).onFocusChanged { findActive = it.hasFocus },
                    height = if (tv) 68.dp else 48.dp, radius = if (tv) 34.dp else 24.dp,
                    textSize = if (tv) 24f else 15f, onDone = { focus.clearFocus() })
                if (query.isNotEmpty()) ToolbarButton(WpIcons.x, stringResource(Res.string.notes_clear_search)) { search.setTextAndPlaceCursorAtEnd("") }
            }
        }
        val due by remember(visible, model.cardQueue) { derivedStateOf { model.cardQueue.dueCards(visible).size } }
        val suggest = {
            val notes = chosen.mapNotNull { id -> data.notes.firstOrNull { it.id == id } }
            if (notes.isNotEmpty()) {
                model.noteSelection = NoteSelection(notes, data.notes)
                choosing = false
                chosen.clear()
                model.open(Route.NoteProposal(notes.map { it.id }))
            }
        }
        val tools: @Composable () -> Unit = tools@{
            val dueCount = pluralStringResource(Res.plurals.notes_due_count, due, due)
            val reviewDue = stringResource(Res.string.notes_review_due_description)
            if (choosing) {
                // Due reviews stay one tap away while selecting.
                if (due > 0) WpButton(dueCount, { action("due") }, Modifier.semantics { contentDescription = reviewDue },
                    kind = ButtonKind.SECONDARY, compact = true)
                WpButton(if (chosen.isEmpty()) stringResource(Res.string.notes_suggest_changes) else stringResource(Res.string.notes_suggest_for, chosen.size), suggest,
                    icon = WpIcons.sparkles, enabled = chosen.isNotEmpty(), compact = true)
                ToolbarButton(WpIcons.x, stringResource(Res.string.notes_stop_selecting)) { choosing = false; chosen.clear() }
                return@tools
            }
            if (visible.isNotEmpty()) {
                val reviewNotes = stringResource(Res.string.notes_review_notes)
                if (due > 0) WpButton(if (split) stringResource(Res.string.notes_review_due, due) else dueCount, { action("due") },
                    Modifier.semantics { contentDescription = reviewDue },
                    kind = ButtonKind.SECONDARY, icon = if (split) WpIcons.circleCheck else null, compact = true)
                // Named as on a phone, so a screen reader can tell it from Review for due flashcards.
                else if (split) WpButton(stringResource(Res.string.notes_review), { action("review") }, Modifier.semantics { contentDescription = reviewNotes },
                    kind = ButtonKind.SECONDARY, icon = WpIcons.sparkles, compact = true)
                else ToolbarButton(WpIcons.sparkles, reviewNotes) { action("review") }
            }
            ToolbarButton(WpIcons.ellipsis, stringResource(Res.string.notes_note_options)) { action("options") }
            if (canWrite && data.notes.any(::selectable)) ToolbarButton(WpIcons.check, stringResource(Res.string.notes_select)) { choosing = true; expanded = false }
            if (canWrite) {
                if (split) WpButton(stringResource(Res.string.notes_new_note), newNote, icon = WpIcons.plus, compact = true)
                else ToolbarButton(WpIcons.plus, stringResource(Res.string.notes_new_note), primary = true, action = newNote)
            }
        }
        val head: @Composable () -> Unit = {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 10.dp),
                verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    WpText(stringResource(Res.string.notes_title), if (tv) 58f else if (short) 26f else if (phone) 34f else 40f, c.text1,
                        Modifier.semantics { heading() }, weight = FontWeight.Bold, letterSpacing = -1f, maxLines = 1)
                    if (choosing) WpText(if (chosen.isEmpty()) stringResource(Res.string.notes_choose_to_suggest) else
                        pluralStringResource(Res.plurals.notes_selected_count, chosen.size, chosen.size), if (tv) 24f else 14f, c.text2, maxLines = 1)
                    else if (!short && hasNotes) {
                        val total = data.notes.size
                        val order = stringResource(when (style.noteOrder) {
                            NoteOrder.RECENT -> Res.string.notes_order_latest_first
                            NoteOrder.BOOK -> Res.string.notes_order_by_book
                            NoteOrder.CHAPTER -> Res.string.notes_order_by_chapter
                        })
                        WpText(if (data.recentOnly) stringResource(Res.string.notes_recent_entries)
                            else if (visible.size != total) pluralStringResource(Res.plurals.notes_entries_shown, total, visible.size, total)
                            else pluralStringResource(Res.plurals.notes_entries_count, total, total) + "  ·  " + order,
                            if (tv) 24f else 14f, c.text2, maxLines = 1)
                    }
                }
                if (short && hasNotes) searchBox(Modifier.weight(2.5f))
                tools()
            }
        }
        val filters: @Composable () -> Unit = {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 8.dp)) {
                if (multiple) FilterButton(scopeNote?.bookTitle ?: stringResource(Res.string.notes_all_books), Modifier.weight(1f), scopeNote != null) { action("sources") }
                val label = NoteKind.entries.find { it.name == category }?.many
                    ?: stringResource(if (category == "pinned") Res.string.notes_pinned else Res.string.notes_all_types)
                FilterButton(label, Modifier.weight(1f), category != "all") { action("types") }
                if (pins.ids.isNotEmpty()) {
                    ToolbarButton(WpIcons.bookmark, stringResource(if (category == "pinned") Res.string.notes_show_all else Res.string.notes_show_pinned), primary = category == "pinned") {
                        category = if (category == "pinned") "all" else "pinned"
                    }
                } else if (!multiple) WpText(pluralStringResource(Res.plurals.notes_results_count, visible.size, visible.size),
                    if (tv) 24f else 15f, c.text2, Modifier.padding(horizontal = 12.dp))
            }
        }
        val results: @Composable (Modifier) -> Unit = { area ->
            LazyColumn(area, state = list, contentPadding = PaddingValues(top = 4.dp, bottom = bottom),
                verticalArrangement = Arrangement.spacedBy(3.dp)) {
                if (canWrite) item("suggestions") { SuggestionsRow(model) }
                if (visible.isEmpty()) item("empty") {
                    WpStateBlock(WpIcons.search, stringResource(if (category == "pinned") Res.string.notes_none_pinned else Res.string.notes_none_matching),
                        stringResource(Res.string.notes_none_matching_detail), Modifier.fillMaxWidth(),
                        primary = StateAction(stringResource(Res.string.notes_show_all), ::clear))
                }
                itemsIndexed(visible, key = { _, entry -> "n-${entry.id}" }) { index, n ->
                    val active = split && selected?.id == n.id
                    NoteRow(model, n, active, n.id in pins.ids, if (active) Modifier.focusRequester(anchor) else Modifier,
                        sameBook = index > 0 && visible[index - 1].sourceKey == n.sourceKey,
                        onFocus = { selectedId = n.id }, choose = {
                            if (choosing) {
                                if (n.id in chosen) chosen.remove(n.id)
                                else if (selectable(n)) chosen.add(n.id)
                                else model.notice = tr(Res.string.notes_only_own)
                            }
                            else if (tv) passageOf(model, n)?.invoke() ?: run { selectedId = n.id }
                            else select(n)
                        }, checked = if (choosing) n.id in chosen else null)
                }
            }
        }
        // Keep one detail composition as the list appears or disappears. Moving to a new
        // call site would drop an active answer or start the request a second time.
        val frame = if (inspect) Modifier.fillMaxSize() else Modifier.align(Alignment.TopCenter)
            .widthIn(max = if (tv) 1920.dp else 1500.dp).fillMaxSize().padding(horizontal = margin).padding(top = top)
        Column(frame, verticalArrangement = Arrangement.spacedBy(if (tv) 22.dp else if (short) 4.dp else 14.dp)) {
            if (!inspect) {
                NotebookViews(model)
                head()
                val pending = model.cardQueue.waiting.size
                if (pending > 0) WpText(pluralStringResource(Res.plurals.notes_reviews_waiting, pending, pending),
                    if (tv) 23f else 14f, c.text2)
                val waiting = if (tv) 0 else model.waitingNotes.waiting.size
                if (waiting > 0) WpText(pluralStringResource(Res.plurals.notes_notes_waiting, waiting, waiting), 14f, c.text2)
            }
            if (!hasNotes) EmptyNotebook(model, newNote, canWrite, bottom)
            else if (split || inspect) {
                Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(if (tv) 52.dp else 30.dp)) {
                    if (split) Column(Modifier.weight(if (tv) 0.94f else 0.88f), verticalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 8.dp)) {
                        searchBox(Modifier.fillMaxWidth())
                        filters()
                        results(Modifier.weight(1f))
                    }
                    Box(Modifier.weight(1.23f).padding(bottom = if (split) bottom else 0.dp)) {
                        if (selected != null) key(selected.id) { detail(selected) }
                    }
                }
            } else {
                if (!short) searchBox(Modifier.fillMaxWidth())
                filters()
                results(Modifier.weight(1f))
            }
        }
        // A link replaces the focused detail. Move the remote to its new row, even within
        // a search, without stealing focus when the reader is just moving down the list.
        LaunchedEffect(tv, filter, overlay, shortcut, linkVisits) {
            if (tv && shortcut == null && !overlay && (query.isEmpty() || linkVisits > 0) && !findActive) {
                if (selected != null) {
                    val at = visible.indexOf(selected)
                    if (list.layoutInfo.visibleItemsInfo.none { it.index == at }) list.scrollToItem(at)
                    withFrameNanos { }
                    runCatching { anchor.requestFocus() }
                } else if (hasNotes) find.requestFocus()
            }
        }
    }
}

@Composable
private fun EmptyNotebook(model: AppModel, start: () -> Unit, canWrite: Boolean, bottom: androidx.compose.ui.unit.Dp) {
    val tv = wp.isTv
    val c = wp.colors
    val home = rememberLoad(model.client) { model.loadHome() }
    val data = (home.state as? Load.Ready)?.value
    val books = (listOfNotNull(data?.featured) + data?.reading.orEmpty() + data?.books.orEmpty()).distinctBy { it.id }.take(3)
    val short = LocalShortPhone.current
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = bottom, top = if (short) 4.dp else if (tv) 72.dp else 22.dp),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(if (short) 10.dp else if (tv) 28.dp else 18.dp)) {
        if (books.isNotEmpty()) Box(Modifier.height(if (short) 94.dp else if (tv) 248.dp else 154.dp), contentAlignment = Alignment.Center) {
            for (i in books.indices.reversed()) {
                val b = books[i]
                val sign = when (i) { 1 -> -1; 2 -> 1; else -> 0 }
                val width = if (short) 52.dp else if (tv) 145.dp else 88.dp
                WpCover(b.title, Modifier.offset(x = width * 0.76f * sign, y = (sign * sign * 9).dp)
                    .rotate(sign * 11f), dimensions = DpSize(width, width * 1.5f), radius = 8.dp, lifted = true) { CoverArt(model, b.id) }
            }
        }
        WpText(stringResource(Res.string.notes_empty_title), if (tv) 44f else 29f, c.text1, book = true, weight = FontWeight.Medium)
        WpText(stringResource(if (canWrite) Res.string.notes_empty_write else Res.string.notes_empty_tv),
            if (tv) 26f else 16f, c.text2, Modifier.widthIn(max = if (tv) 760.dp else 374.dp),
            lineHeight = 1.45f, align = androidx.compose.ui.text.style.TextAlign.Center)
        if (canWrite) WpButton(stringResource(if (model.lastBook == null) Res.string.notes_choose_book else Res.string.notes_new_note), start, icon = WpIcons.bookOpen)
        else WpButton(stringResource(Res.string.notes_browse_library), { model.tab("library") }, icon = WpIcons.library)
    }
}


@Composable
private fun FilterButton(label: String, modifier: Modifier, on: Boolean, action: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val ink = if (i.focused) c.textOnPrimary else c.text1
    Row(modifier.height(if (tv) 66.dp else 46.dp).clip(CircleShape).wpTap(i, action)
        .background(if (i.focused) c.primary else if (on || i.hovered) c.selected else c.fill1)
        .padding(horizontal = if (tv) 24.dp else 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        WpText(label, if (tv) 25f else 15f, ink, Modifier.weight(1f), weight = FontWeight.Medium, maxLines = 1)
        WpIconView(WpIcons.chevronDown, if (tv) 22f else 16f, ink)
    }
}
