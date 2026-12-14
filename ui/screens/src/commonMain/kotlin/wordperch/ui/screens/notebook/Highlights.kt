package wordperch.ui.screens.notebook

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import wordperch.client.Highlight
import wordperch.client.HighlightExportRequest
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Session
import wordperch.ui.screens.Shared
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.ToolbarButton
import wordperch.ui.screens.failure
import wordperch.ui.screens.library.pageTop
import wordperch.ui.tokens.Device
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.*

/**
 * The Notebook's two views, at its top: the reader's notes, and every highlight across their books (#143).
 * On a TV it is the top row, reached with Up from either list.
 */
@Composable
internal fun NotebookViews(model: AppModel) {
    val views = listOf("notes", "highlights")
    WpSegmented(listOf(stringResource(Res.string.notes_kind_notes), stringResource(Res.string.notes_kind_highlights)), views.indexOf(model.notebookView).coerceAtLeast(0), { model.notebookView = views[it] },
        if (wp.isPhone) Modifier.fillMaxWidth() else Modifier.width(if (wp.isTv) 520.dp else 340.dp))
}

/**
 * Highlights (#143): every passage the reader has highlighted, across all their books, in one list. Searched
 * and filtered by book, tag and date on the server, a page at a time, and exported as Markdown or CSV.
 */
@Composable
internal fun HighlightsView(model: AppModel) {
    val client = model.client ?: return
    val c = wp.colors
    val tv = wp.isTv
    val phone = wp.isPhone
    val focus = LocalFocusManager.current
    val search = rememberTextFieldState()
    var book by rememberSaveable { mutableStateOf<String?>(null) }
    var tag by rememberSaveable { mutableStateOf<String?>(null) }
    var span by rememberSaveable { mutableStateOf(HighlightWhen.ANY) }
    var sheet by rememberSaveable { mutableStateOf("") }
    var list by remember { mutableStateOf<HighlightList?>(null) }
    var facets by remember { mutableStateOf(HighlightList()) }
    var failed by remember { mutableStateOf<Load.Failed?>(null) }
    var tries by remember { mutableIntStateOf(0) }
    var more by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val query = search.text.toString()
    val filtered = query.isNotBlank() || book != null || tag != null || span != HighlightWhen.ANY
    val now = remember { kotlin.time.Clock.System.now().epochSeconds }
    val filter = highlightFilter(query, book, tag, span, now)
    LaunchedEffect(client, filter, tries) {
        // Wait for the reader to stop typing before asking again.
        if (list != null) delay(250)
        runCatching { client.highlights(tv, filter) }
            .onSuccess { page ->
                val first = HighlightList.first(page)
                list = first
                if (first.books.isNotEmpty() || facets.books.isEmpty()) facets = first
                failed = null
            }
            .onFailure { failed = failure(it) }
    }
    val state = rememberLazyListState()
    val shown = list
    // The next page comes as the reader nears the end of this one.
    val nearEnd by remember { derivedStateOf {
        val last = state.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0
        last >= state.layoutInfo.totalItemsCount - 6
    } }
    LaunchedEffect(nearEnd, shown?.next) {
        val next = shown?.next ?: return@LaunchedEffect
        if (!nearEnd || more) return@LaunchedEffect
        more = true
        runCatching { client.highlights(tv, filter, next) }
            .onSuccess { page -> if (list === shown) list = shown.plus(page) }
            .onFailure { model.notice = tr(Res.string.notes_highlights_more_failed, failure(it).message) }
        more = false
    }
    fun clear() {
        book = null; tag = null; span = HighlightWhen.ANY
        search.setTextAndPlaceCursorAtEnd("")
        focus.clearFocus()
    }
    DisposableEffect(Unit) {
        model.backStep = {
            when {
                sheet.isNotEmpty() -> { sheet = ""; true }
                filtered -> { clear(); true }
                else -> { model.notebookView = "notes"; true }
            }
        }
        model.backStepWants = { true }
        onDispose { model.backStep = null; model.backStepWants = null }
    }
    val canExport = !tv && model.session is Session.Reader && model.platform.canExport
    // On a TV the remote starts on the newest highlight, and comes back to it after a filter changes the list.
    val firstRow = remember { FocusRequester() }
    val firstId = shown?.highlights?.firstOrNull()?.id
    LaunchedEffect(tv, firstId, sheet) {
        if (!tv || firstId == null || sheet.isNotEmpty()) return@LaunchedEffect
        withFrameNanos { }
        runCatching { firstRow.requestFocus() }
    }
    val today = now.floorDiv(86_400L)
    val margin = if (tv) 96.dp else if (phone) 20.dp else 40.dp
    Box(Modifier.fillMaxSize()) {
        // The Notebook's own frame, so the views' switch stays put; the list keeps to a readable width inside it.
        val readable = Modifier.widthIn(max = if (tv) 1500.dp else 980.dp).fillMaxWidth()
        Column(Modifier.align(Alignment.TopCenter).widthIn(max = if (tv) 1920.dp else 1500.dp).fillMaxSize()
            .padding(horizontal = margin).padding(top = if (phone) 18.dp else pageTop() + if (tv) 6.dp else 16.dp),
            verticalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 12.dp)) {
            NotebookViews(model)
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 10.dp)) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    WpText(stringResource(Res.string.notes_kind_highlights), if (tv) 58f else if (phone) 32f else 38f, c.text1, Modifier.semantics { heading() },
                        weight = FontWeight.Bold, letterSpacing = -1f, maxLines = 1)
                    WpText(shown?.let { highlightsLine(it, filtered) } ?: stringResource(Res.string.notes_highlights_across), if (tv) 24f else 14f, c.text2, maxLines = 1)
                }
                if (canExport && (shown?.total ?: 0) > 0) {
                    val exportLabel = stringResource(Res.string.notes_highlights_export_label)
                    if (phone) ToolbarButton(WpIcons.share, exportLabel) { sheet = "export" }
                    else WpButton(stringResource(Res.string.notes_export_title), { sheet = "export" }, Modifier.semantics { contentDescription = exportLabel },
                        icon = WpIcons.download, kind = ButtonKind.SECONDARY, compact = true)
                }
            }
            Row(readable, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                WpField(search, stringResource(Res.string.notes_highlights_search), Modifier.weight(1f),
                    height = if (tv) 68.dp else 48.dp, radius = if (tv) 34.dp else 24.dp,
                    textSize = if (tv) 24f else 15f, onDone = { focus.clearFocus() })
                if (query.isNotEmpty()) ToolbarButton(WpIcons.x, stringResource(Res.string.notes_clear_search)) { search.setTextAndPlaceCursorAtEnd("") }
            }
            val bookTitle = facets.books.firstOrNull { it.id == book }?.title
            // Each filter as wide as its choice; on a narrow screen the row scrolls rather than cutting one short.
            Row(readable.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 8.dp)) {
                if (facets.books.size > 1 || book != null) FilterPill(bookTitle ?: stringResource(Res.string.notes_all_books), book != null) { sheet = "book" }
                if (facets.tags.isNotEmpty() || tag != null) FilterPill(tag?.let { "#$it" } ?: stringResource(Res.string.notes_highlights_all_tags), tag != null) { sheet = "tag" }
                FilterPill(stringResource(span.label), span != HighlightWhen.ANY) { sheet = "when" }
            }
            when {
                shown == null && failed != null -> Failed(model, failed!!, { tries++ }, Modifier.fillMaxWidth().weight(1f))
                shown == null -> Skeletons(4)
                shown.highlights.isEmpty() && !filtered -> WpStateBlock(WpIcons.highlighter, stringResource(Res.string.notes_highlights_empty_title),
                    stringResource(if (tv) Res.string.notes_highlights_empty_tv else Res.string.notes_highlights_empty),
                    Modifier.fillMaxWidth().padding(top = 40.dp))
                shown.highlights.isEmpty() -> WpStateBlock(WpIcons.search, stringResource(Res.string.notes_highlights_no_match_title),
                    stringResource(Res.string.notes_highlights_no_match), Modifier.fillMaxWidth().padding(top = 40.dp),
                    primary = StateAction(stringResource(Res.string.notes_show_all), ::clear))
                else -> LazyColumn(readable.weight(1f), state = state,
                    contentPadding = PaddingValues(top = 4.dp, bottom = if (tv) 60.dp else 32.dp),
                    verticalArrangement = Arrangement.spacedBy(if (tv) 8.dp else 4.dp)) {
                    itemsIndexed(shown.highlights, key = { _, h -> h.id }) { i, h ->
                        HighlightRow(model, h, if (i == 0) Modifier.focusRequester(firstRow) else Modifier,
                            sameBook = i > 0 && shown.highlights[i - 1].bookId == h.bookId, today,
                            onTag = { t -> tag = t; focus.clearFocus() })
                    }
                    if (shown.next != null) item("more") {
                        Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
                            WpText(stringResource(Res.string.notes_highlights_loading_more), if (tv) 22f else 14f, c.text3)
                        }
                    }
                }
            }
        }
        when (sheet) {
            "book" -> ChoiceSheet(stringResource(Res.string.notes_highlights_sheet_book), listOf(stringResource(Res.string.notes_all_books)) + facets.books.map { "${it.title}  ·  ${it.count}" },
                facets.books.indexOfFirst { it.id == book } + 1, { sheet = "" }) { i -> book = facets.books.getOrNull(i - 1)?.id }
            "tag" -> ChoiceSheet(stringResource(Res.string.notes_highlights_sheet_tag), listOf(stringResource(Res.string.notes_highlights_all_tags)) + facets.tags.map { "#$it" },
                facets.tags.indexOf(tag) + 1, { sheet = "" }) { i -> tag = facets.tags.getOrNull(i - 1) }
            "when" -> ChoiceSheet(stringResource(Res.string.notes_highlights_sheet_when), HighlightWhen.entries.map { stringResource(it.label) }, span.ordinal, { sheet = "" }) { i -> span = HighlightWhen.entries[i] }
            "export" -> ExportHighlights(model, filter, shown?.total ?: 0, filtered) { sheet = "" }
        }
    }
}

@Composable
private fun HighlightRow(model: AppModel, h: Highlight, modifier: Modifier, sameBook: Boolean, today: Long, onTag: (String) -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val focused = i.focused
    val ink = if (focused) c.textOnPrimary else c.text1
    val soft = if (focused) ink.copy(alpha = 0.74f) else c.text2
    val href = h.href
    val open = if (href != null) ({ model.openPassage(h.bookId, h.bookTitle, href, h.quote) }) else null
    Row(modifier.fillMaxWidth()
        .then(if (open != null) Modifier.wpTap(i, open) else Modifier)
        .background(when { focused -> c.primary; i.hovered -> c.fill1; else -> Color.Transparent }, RoundedCornerShape(if (tv) 24.dp else 18.dp))
        .padding(horizontal = if (tv) 20.dp else if (wp.isPhone) 3.dp else 15.dp, vertical = if (tv) 20.dp else 14.dp),
        horizontalArrangement = Arrangement.spacedBy(if (tv) 22.dp else 15.dp)) {
        val w = if (tv) 64.dp else 45.dp
        if (sameBook) Spacer(Modifier.width(w))
        else WpCover(h.bookTitle, dimensions = DpSize(w, w * 1.5f), radius = 6.dp) { CoverArt(model, h.bookId) }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp)) {
            WpText(listOf(h.bookTitle, highlightPlace(h, today)).filter { it.isNotEmpty() }.joinToString("  ·  "),
                if (tv) 22f else 13f, soft, weight = FontWeight.Medium, maxLines = 1)
            Row(Modifier.height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 12.dp)) {
                // The passage, marked as the reader marked it in the book.
                Box(Modifier.width(3.dp).fillMaxHeight().clip(RoundedCornerShape(2.dp)).background(if (focused) ink.copy(alpha = .6f) else c.primary.copy(alpha = .55f)))
                WpText(h.quote.trim(), if (tv) 28f else 18f, ink, Modifier.weight(1f), book = true, lineHeight = 1.32f, maxLines = 5)
            }
            // Tags show once, as links below; the note keeps the reader's other words.
            val note = remember(h.note, tv) { if (tv) h.note.trim() else withoutTags(h.note) }
            if (note.isNotEmpty()) WpText(note, if (tv) 23f else 15f, soft, lineHeight = 1.4f, maxLines = 4)
            if (h.tags.isNotEmpty() && !tv) Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (t in h.tags.take(4)) {
                    val ti = rememberInteraction()
                    WpText("#$t", 13f, if (focused) ink else c.primary, Modifier.clip(RoundedCornerShape(8.dp)).wpTap(ti, { onTag(t) })
                        .semantics { contentDescription = tr(Res.string.notes_highlights_tagged, t) }.padding(horizontal = 4.dp, vertical = 2.dp),
                        weight = FontWeight.Medium, maxLines = 1)
                }
            }
            if (href == null) WpText(stringResource(Res.string.notes_highlights_waiting), if (tv) 20f else 13f, c.text3, maxLines = 1)
        }
    }
}

@Composable
private fun FilterPill(label: String, on: Boolean, action: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val ink = if (i.focused) c.textOnPrimary else c.text1
    Row(Modifier.height(if (tv) 66.dp else 44.dp).wpTap(i, action).clip(RoundedCornerShape(50))
        .background(if (i.focused) c.primary else if (on || i.hovered) c.selected else c.fill1)
        .padding(start = if (tv) 26.dp else 16.dp, end = if (tv) 20.dp else 12.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
        WpText(label, if (tv) 25f else 15f, ink, Modifier.widthIn(max = if (tv) 420.dp else 220.dp), weight = FontWeight.Medium, maxLines = 1)
        WpIconView(WpIcons.chevronDown, if (tv) 22f else 16f, ink)
    }
}

/** A short list to pick one from: a filter's choices. */
@Composable
private fun ChoiceSheet(title: String, options: List<String>, selected: Int, close: () -> Unit, pick: (Int) -> Unit) {
    val chosen = remember { FocusRequester() }
    // A remote or keyboard starts on the choice in use.
    LaunchedEffect(Unit) { withFrameNanos { }; runCatching { chosen.requestFocus() } }
    WpModal(close) {
        SheetFrame(title, close) {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                options.forEachIndexed { index, label ->
                    OptionRow(label, null, index == selected, if (index == selected.coerceAtLeast(0)) Modifier.focusRequester(chosen) else Modifier) { pick(index); close() }
                }
            }
        }
    }
}

@Composable
private fun BoxScope.SheetFrame(title: String, close: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val c = wp.colors
    val phone = wp.isPhone
    val tv = wp.isTv
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    Column(
        Modifier.align(if (phone) Alignment.BottomCenter else Alignment.CenterEnd)
            .then(if (phone) Modifier.fillMaxWidth().heightIn(max = 640.dp) else Modifier.width(if (tv) 620.dp else 440.dp).fillMaxHeight())
            .padding(if (phone) 0.dp else 16.dp)
            .pullToDismiss(if (phone) close else null)
            .clip(if (phone) RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp) else RoundedCornerShape(if (tv) 32.dp else 24.dp))
            .background(c.raised)
            .then(if (phone) Modifier.windowInsetsPadding(safe.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)) else Modifier)
            .padding(if (tv) 36.dp else 24.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 14.dp),
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            WpText(title, if (tv) 32f else 22f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
            if (!tv) ToolbarButton(WpIcons.x, stringResource(Res.string.common_close), action = close)
        }
        content()
    }
}

@Composable
private fun OptionRow(title: String, about: String?, on: Boolean, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val ink = if (i.focused) c.textOnPrimary else c.text1
    // The fill grows with the focus scale, so the tap comes before the clip.
    Row(modifier.fillMaxWidth().semantics { selected = on }.wpTap(i, onClick).clip(RoundedCornerShape(14.dp))
        .background(when { i.focused -> c.primary; on -> c.fill2; i.hovered -> c.fill1; else -> Color.Transparent })
        .padding(horizontal = 16.dp, vertical = if (tv) 18.dp else 13.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(title, if (tv) 24f else 16f, ink, weight = FontWeight.Medium, maxLines = 2)
            if (about != null) WpText(about, if (tv) 20f else 13f, if (i.focused) ink.copy(alpha = .74f) else c.text3, maxLines = 3)
        }
        if (on) WpIconView(WpIcons.check, if (tv) 26f else 20f, ink)
    }
}

/**
 * Exporting what the list shows: Markdown for a notes app, CSV for a spreadsheet. The browser downloads the file;
 * a phone or tablet hands it to the share sheet, or downloads it where there is none.
 */
@Composable
private fun ExportHighlights(model: AppModel, filter: wordperch.client.HighlightFilter, count: Int, filtered: Boolean, close: () -> Unit) {
    val client = model.client ?: return
    val c = wp.colors
    val scope = rememberCoroutineScope()
    var format by rememberSaveable { mutableStateOf("markdown") }
    var busy by remember { mutableStateOf(false) }
    val browser = model.platform.device == Device.WEB
    WpModal(close, hold = busy) {
        SheetFrame(stringResource(Res.string.notes_highlights_export_label), close) {
            WpText(pluralStringResource(if (filtered) Res.plurals.notes_highlights_export_some else Res.plurals.notes_highlights_export_all, count, count), 15f, c.text2, lineHeight = 1.4f)
            OptionRow("Markdown", // i18n-ignore: a file format's name
                stringResource(Res.string.notes_highlights_markdown_about), format == "markdown") { format = "markdown" }
            OptionRow("CSV", stringResource(Res.string.notes_highlights_csv_about), format == "csv") { format = "csv" } // i18n-ignore: a file format's name
            Spacer(Modifier.weight(1f, fill = !wp.isPhone))
            WpButton(stringResource(Res.string.notes_export_download).takeIf { browser } ?: stringResource(Res.string.notes_highlights_share), {
                busy = true
                scope.launch {
                    val request = HighlightExportRequest(format, filter)
                    runCatching {
                        if (browser) { model.platform.openUrl(client.highlightExportLink(request)); tr(Res.string.notes_highlights_downloading) }
                        else when (model.platform.share(client.highlightExport(request))) {
                            Shared.SHARED -> null
                            Shared.COPIED -> tr(Res.string.notes_highlights_copied)
                            Shared.NONE -> { model.platform.openUrl(client.highlightExportLink(request)); tr(Res.string.notes_highlights_downloading) }
                        }
                    }.onSuccess { done -> done?.let { model.notice = it }; close() }
                        .onFailure { model.notice = tr(Res.string.notes_export_failed, failure(it).message) }
                    busy = false
                }
            }, Modifier.fillMaxWidth(), icon = if (browser) WpIcons.download else WpIcons.share, enabled = !busy && count > 0)
        }
    }
}
