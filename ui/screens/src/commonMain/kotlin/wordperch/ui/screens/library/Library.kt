package wordperch.ui.screens.library

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import wordperch.client.CatalogProgress
import wordperch.client.ReadingListSummary
import wordperch.client.ShelfBook
import wordperch.client.ShelfCounts
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpLargeTitle
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Backdrop
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.reader.GlassMenu
import wordperch.ui.screens.reader.MenuRow
import wordperch.ui.screens.sizeLabel
import wordperch.ui.tokens.Motion
import wordperch.ui.screens.followsTabTop
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_loading
import wordperch.ui.screens.resources.library_authors
import wordperch.ui.screens.resources.library_book_count
import wordperch.ui.screens.resources.library_books
import wordperch.ui.screens.resources.library_browse_library
import wordperch.ui.screens.resources.library_filter_all
import wordperch.ui.screens.resources.library_filter_finished
import wordperch.ui.screens.resources.library_filter_lists
import wordperch.ui.screens.resources.library_filter_reading
import wordperch.ui.screens.resources.library_filter_saved
import wordperch.ui.screens.resources.library_filter_unread
import wordperch.ui.screens.resources.library_finished_none
import wordperch.ui.screens.resources.library_finished_none_note
import wordperch.ui.screens.resources.library_home
import wordperch.ui.screens.resources.library_library
import wordperch.ui.screens.resources.library_list_books
import wordperch.ui.screens.resources.library_list_empty
import wordperch.ui.screens.resources.library_list_empty_note
import wordperch.ui.screens.resources.library_load_more_failed
import wordperch.ui.screens.resources.library_more_filters
import wordperch.ui.screens.resources.library_no_books
import wordperch.ui.screens.resources.library_no_books_note
import wordperch.ui.screens.resources.library_reading_none
import wordperch.ui.screens.resources.library_reading_none_note
import wordperch.ui.screens.resources.library_recently_added
import wordperch.ui.screens.resources.library_saved_none
import wordperch.ui.screens.resources.library_saved_none_note
import wordperch.ui.screens.resources.library_series
import wordperch.ui.screens.resources.library_show_more
import wordperch.ui.screens.resources.library_sort_author
import wordperch.ui.screens.resources.library_sort_by
import wordperch.ui.screens.resources.library_sort_title
import wordperch.ui.screens.resources.library_syncing
import wordperch.ui.screens.resources.library_unread_none
import wordperch.ui.screens.resources.library_unread_none_note
import wordperch.ui.screens.resources.library_up_next
import wordperch.ui.screens.resources.library_up_next_failed
import wordperch.ui.screens.resources.library_up_next_failed_order
import wordperch.ui.screens.resources.library_up_next_move_down
import wordperch.ui.screens.resources.library_up_next_move_up
import wordperch.ui.screens.resources.library_up_next_none
import wordperch.ui.screens.resources.library_up_next_none_note
import wordperch.ui.screens.resources.library_up_next_note
import wordperch.ui.screens.resources.library_up_next_take_off
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.app_tab_search
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.resources.library_filter_shelves

/** Return to the selected cover without retaining the library itself or a device session. */
internal data class LibraryOrigin(
    val id: String, val index: Int, val view: String, val sort: String, val first: Int, val offset: Int,
)

/** A book on the library shelf. */
internal data class LibraryItem(val id: String, val title: String, val author: String?, val progress: Int, val status: String = "unread")

internal fun ShelfBook.item() = LibraryItem(id, title, author, progressPercent, status)

/** Tile sizes from the prototype: cover width, column gap, row gap, cover radius and track height. */
internal data class Grid(val cover: Float, val gap: Float, val rowGap: Float, val radius: Float, val track: Float)

@Composable
internal fun grid() = when {
    wp.isTv -> Grid(248f, 40f, 44f, 10f, 5f)
    wp.isPhone -> Grid(94f, 14f, 22f, 6f, 3f)
    else -> Grid(144f, 30f, 30f, 7f, 3f)
}

/** The library's reading-state filters, as the prototype's chips name them. */
private val views = listOf("all" to Res.string.library_filter_all, "reading" to Res.string.library_filter_reading,
    "unread" to Res.string.library_filter_unread, "finished" to Res.string.library_filter_finished)

/** How many covers from the end of the shelf the next page starts loading. */
private const val AHEAD = 18

/** The orders the library can be in, as its sort control names them. */
private val sorts = listOf("added" to Res.string.library_recently_added, "title" to Res.string.library_sort_title, "author" to Res.string.library_sort_author)

/**
 * The whole library as a cover grid: every book, or those being read, not started or finished, newest first or
 * by title or author. On a phone, Series and Authors are chips here that open their own pages.
 */
@Composable
fun LibraryScreen(model: AppModel) {
    val client = model.client ?: return
    val tv = model.isTv
    val gridState = rememberLazyGridState().also { it.followsTabTop(model) }
    var origin by remember(client) { mutableStateOf(model.libraryOrigin.also { model.libraryOrigin = null }) }
    // One immutable value per load, so a lazy grid sees each page as a whole new list.
    var books by remember(client) { mutableStateOf(emptyList<LibraryItem>()) }
    var counts by remember(client) { mutableStateOf<ShelfCounts?>(null) }
    var total by remember(client) { mutableStateOf<Int?>(null) }
    var syncing by remember(client) { mutableStateOf<CatalogProgress?>(null) }
    var cursor by remember(client) { mutableStateOf<String?>(null) }
    var state by remember(client) { mutableStateOf<Load<Unit>>(Load.Loading) }
    var view by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(origin?.view ?: if (model.libraryReading) "reading" else "all") }
    var sort by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf(origin?.sort ?: "added") }
    model.libraryReading = false
    // The reader's Kavita reading lists, shown in place of the grid under Lists.
    var lists by remember(client) { mutableStateOf<List<ReadingListSummary>?>(null) }
    LaunchedEffect(client) { lists = runCatching { client.readingLists(display = tv) }.getOrNull() }
    // The reader's collections and smart shelves (#135), and those the household shares, under Shelves.
    var shelves by remember(client) { mutableStateOf<wordperch.reader.ReaderShelves?>(null) }
    var shelvesFailed by remember(client) { mutableStateOf<Load.Failed?>(null) }
    var shelvesAttempt by remember { mutableStateOf(0) }
    val scope = rememberCoroutineScope()

    var request by remember(client) { mutableStateOf<kotlinx.coroutines.Job?>(null) }
    fun page(first: Boolean) {
        if (!first && request?.isActive == true) return
        request?.cancel()
        request = scope.launch {
            state = Load.Loading
            state = try {
                // A paired TV pages the same catalogue through its display session.
                val next = if (first) null else cursor
                val shelf = if (tv) client.displayShelf(next, status = view, sort = sort) else client.shelf(next, status = view, sort = sort)
                kotlin.coroutines.coroutineContext.ensureActive()
                val more = shelf.books.map { it.item() }
                // A book never shows twice, even if the library changed between pages: the grid keys covers by book.
                books = if (first) more.distinctBy { it.id } else (books + more).distinctBy { it.id }
                if (first) { counts = shelf.counts ?: counts; total = shelf.total }
                syncing = shelf.syncing
                cursor = shelf.nextCursor
                Load.Ready(Unit)
            } catch (cancel: kotlinx.coroutines.CancellationException) {
                throw cancel
            } catch (e: Throwable) {
                if (first) books = emptyList()
                else model.notice = tr(Res.string.library_load_more_failed)
                failure(e)
            }
        }
    }
    LaunchedEffect(client, view, sort) {
        if (view == "lists" || view == "saved" || view == "shelves") request?.cancel() else page(true)
    }
    LaunchedEffect(client, view == "shelves", shelvesAttempt) {
        shelvesFailed = null
        runCatching { client.shelves(display = tv) }.onSuccess { shelves = it }.onFailure { if (shelves == null) shelvesFailed = failure(it) }
    }
    // A large library loads its next page as the reader nears the end of this one (#77), so scrolling never stops at
    // a button; "Show more" stays for when a page fails.
    LaunchedEffect(gridState, view) {
        snapshotFlow {
            val layout = gridState.layoutInfo
            // Read with the cursor and load state, so a page that arrives while the end is still near asks for the next.
            val near = layout.totalItemsCount > 0 && (layout.visibleItemsInfo.lastOrNull()?.index ?: 0) >= layout.totalItemsCount - AHEAD
            near && cursor != null && state is Load.Ready
        }.collect { ready -> if (ready && view != "lists" && view != "saved") page(false) }
    }

    val focus = remember { FocusRequester() }
    val density = LocalDensity.current
    LaunchedEffect(origin, view, sort, state, books.size) {
        val saved = origin ?: return@LaunchedEffect
        if (saved.view != view || saved.sort != sort) {
            origin = null
            return@LaunchedEffect
        }
        if (state !is Load.Ready) return@LaunchedEffect
        val at = books.indexOfFirst { it.id == saved.id }
        if (at < 0 && cursor != null && books.isNotEmpty() && books.size <= saved.index) {
            // Restore only pages the reader previously opened, even if the book has left the shelf.
            page(false)
            return@LaunchedEffect
        }
        if (at >= 0) {
            // The loading header can still be the only measured item when the first page arrives.
            snapshotFlow { gridState.layoutInfo.totalItemsCount }.first { it >= books.size + 1 }
            // That count is published while the grid measures: scroll once the pass is over.
            androidx.compose.runtime.withFrameNanos { }
            gridState.scrollToItem(saved.first.coerceAtMost(books.size), saved.offset)
            if (gridState.layoutInfo.visibleItemsInfo.none { it.key == saved.id }) {
                gridState.scrollToItem(at + 1) // item zero is the filter bar
            }
            if (tv) {
                val layout = gridState.layoutInfo
                layout.visibleItemsInfo.firstOrNull { it.key == saved.id }?.let { item ->
                    // Account for the caption and floating navigation before the cover flies back.
                    val y = (item.offset.y - layout.viewportStartOffset).toFloat()
                    val bottom = y + item.size.height + with(density) { 36.dp.toPx() }
                    val top = y - layout.beforeContentPadding
                    val dy = when {
                        top < 0 -> top
                        bottom > layout.viewportSize.height -> bottom - layout.viewportSize.height
                        else -> 0f
                    }
                    if (dy != 0f) gridState.scrollBy(dy)
                    focus.requestFocus()
                }
            }
        }
        origin = null
    }

    val g = grid()
    // On TV the focused book washes the shelf in its colours.
    var focusedBook by remember { mutableStateOf<String?>(null) }
    if (tv) Backdrop(model, focusedBook ?: books.firstOrNull { it.progress > 0 }?.id ?: books.firstOrNull()?.id, quiet = true)
    var sorting by remember { mutableStateOf(false) }
    val trigger = remember { FocusRequester() }
    fun closeSort() {
        sorting = false
        if (tv) trigger.requestFocus()
    }
    val sortButton: @Composable () -> Unit = {
        val label = stringResource(sorts.first { it.first == sort }.second)
        val sortBy = stringResource(Res.string.library_sort_by, label)
        val control = rememberInteraction()
        val c = wp.colors
        val ink = if (control.focused) c.textOnPrimary else c.text1
        Row(Modifier.focusRequester(trigger).wpTap(control, { sorting = true })
            .semantics { contentDescription = sortBy }
            .height(if (tv) 74.dp else 46.dp).clip(CircleShape)
            .background(if (control.focused) c.primary else c.fill1)
            .padding(horizontal = if (tv) 28.dp else 14.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            WpIconView(WpIcons.list, if (tv) 28f else 18f, ink)
            WpText(label, if (tv) 27f else 14f, ink, weight = FontWeight.Medium, maxLines = 1)
            WpIconView(WpIcons.chevronDown, if (tv) 23f else 15f, ink)
        }
    }
    // Search lives here, in the Library's header, rather than in the tab bar (#211).
    val searchButton: @Composable () -> Unit = {
        if (wp.isPhone) wordperch.ui.kit.WpIconButton(WpIcons.search, stringResource(Res.string.app_tab_search), { model.tab("search") })
        else {
            val control = rememberInteraction()
            val c = wp.colors
            val ink = if (control.focused) c.textOnPrimary else c.text1
            Row(Modifier.wpTap(control, { model.tab("search") }, role = androidx.compose.ui.semantics.Role.Button)
                .height(if (tv) 74.dp else 46.dp).clip(CircleShape)
                .background(if (control.focused) c.primary else c.fill1)
                .padding(horizontal = if (tv) 28.dp else 14.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                WpIconView(WpIcons.search, if (tv) 28f else 18f, ink)
                WpText(stringResource(Res.string.app_tab_search), if (tv) 27f else 14f, ink, weight = FontWeight.Medium, maxLines = 1)
            }
        }
    }
    // Capture this page in composition. A lazy grid must replace the loading item when
    // the catalogue arrives, even if the header recomposes independently of the grid.
    val pageBooks = books
    // The shelf loads afresh each time it shows, so leaving it for another tab (or Home, by Back)
    // keeps its place the way opening a book does (#103). A TV keeps the remote's focus on its tab bar instead.
    if (!tv) {
        val place = androidx.compose.runtime.rememberUpdatedState(Triple(pageBooks, view, sort))
        androidx.compose.runtime.DisposableEffect(gridState) {
            onDispose {
                val (shown, v, so) = place.value
                if (model.libraryOrigin != null || gridState.firstVisibleItemIndex == 0 && gridState.firstVisibleItemScrollOffset == 0) return@onDispose
                val top = gridState.layoutInfo.visibleItemsInfo.firstNotNullOfOrNull { item -> shown.indexOfFirst { it.id == item.key }.takeIf { it >= 0 } }
                    ?: return@onDispose
                model.libraryOrigin = LibraryOrigin(shown[top].id, top, v, so, gridState.firstVisibleItemIndex, gridState.firstVisibleItemScrollOffset)
            }
        }
    }
    val pageState = state
    val local = model.saved.kept
    val showSort = view != "lists" && view != "shelves" && (view != "saved" || local.size > 1)
    Box(Modifier.fillMaxSize()) {
        ShelfGrid(g, top = if (LocalShortPhone.current) 4.dp else if (wp.isPhone) 14.dp else null, state = gridState, header = {
            if (wp.isPhone) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    WpText(stringResource(Res.string.library_library), if (LocalShortPhone.current) 26f else 34f, wp.colors.text1, Modifier.weight(1f).semantics { heading() },
                        weight = FontWeight.Bold, letterSpacing = -1f)
                    if (LocalShortPhone.current) {
                        for ((id, words) in listOf("series-list" to Res.string.library_series, "author-list" to Res.string.library_authors)) {
                            val name = stringResource(words)
                            WpButton(name, { model.open(Route.Shelf(id, "", name)) }, kind = ButtonKind.DIMMED, compact = true)
                        }
                    }
                    searchButton()
                    if (showSort) sortButton()
                }
                if (!LocalShortPhone.current) Row(Modifier.fillMaxWidth().padding(top = 6.dp, bottom = 10.dp), horizontalArrangement = Arrangement.spacedBy(22.dp)) {
                    for ((id, words) in listOf("books" to Res.string.library_books, "series-list" to Res.string.library_series, "author-list" to Res.string.library_authors)) {
                        val title = stringResource(words)
                        val selected = id == "books"
                        Row(Modifier.height(44.dp).wpTap(rememberInteraction(), {
                            if (selected) view = "all" else model.open(Route.Shelf(id, "", title))
                        }), verticalAlignment = Alignment.CenterVertically) {
                            WpText(title, 18f, if (selected) wp.colors.text1 else wp.colors.text3, weight = FontWeight.SemiBold)
                            if (!selected) WpIconView(WpIcons.chevronRight, 15f, wp.colors.text3)
                        }
                    }
                }
            }
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 12.dp)) {
                val scroll = rememberScrollState()
                val reveal = rememberCoroutineScope()
                Row(Modifier.weight(1f).horizontalScroll(scroll), horizontalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 8.dp)) {
                    for ((id, label) in views) {
                        val count = when (id) {
                            "all" -> counts?.all ?: total
                            "reading" -> counts?.reading
                            "unread" -> counts?.unread
                            "finished" -> counts?.finished
                            else -> null
                        }
                        WpChip(stringResource(label), view == id, { view = id }, count = count)
                    }
                    if (!tv && (local.isNotEmpty() || view == "saved")) {
                        WpChip(stringResource(Res.string.library_filter_saved), view == "saved", { view = "saved" }, count = local.size)
                    }
                    // Lists shows once the reader has a reading list in Kavita.
                    if (!lists.isNullOrEmpty()) WpChip(stringResource(Res.string.library_filter_lists), view == "lists", { view = "lists" }, count = lists?.size)
                    // A TV shows Shelves once there's one to browse; elsewhere it's where they're made.
                    val shelfCount = shelves?.let { it.mine.size + it.shared.size }
                    if (!tv || (shelfCount ?: 0) > 0 || view == "shelves") WpChip(stringResource(Res.string.library_filter_shelves), view == "shelves", { view = "shelves" }, count = shelfCount?.takeIf { it > 0 })
                }
                if (wp.isPhone && !LocalShortPhone.current && scroll.canScrollForward) {
                    wordperch.ui.kit.WpIconButton(WpIcons.chevronRight, stringResource(Res.string.library_more_filters), {
                        reveal.launch { scroll.animateScrollBy(with(density) { 230.dp.toPx() }) }
                    })
                }
                if (!wp.isPhone) searchButton()
                if (!wp.isPhone && showSort) sortButton()
            }
            syncing?.let { s ->
                WpText(stringResource(Res.string.library_syncing, number(s.done), number(s.total)),
                    if (tv) 22f else 13f, wp.colors.text3, Modifier.padding(top = 10.dp))
            }
        }) {
            if (view == "saved" && !tv) {
                val saved = when (sort) {
                    "title" -> local.sortedBy { it.title.lowercase() }
                    "author" -> local.sortedBy { it.author.orEmpty().lowercase() }
                    else -> local.sortedByDescending { it.savedAt }
                }
                if (saved.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
                    WpStateBlock(WpIcons.download, stringResource(Res.string.library_saved_none), stringResource(Res.string.library_saved_none_note))
                }
                items(saved, key = { "saved-${it.bookId}" }, span = { GridItemSpan(maxLineSpan) }) { e ->
                    wordperch.ui.kit.WpListRow(e.title, listOfNotNull(e.author, sizeLabel(e.bytes)).joinToString("  ·  "),
                        { model.open(Route.Reader(e.bookId, e.title)) }, Modifier.fillMaxWidth(), trailing = WpIcons.chevronRight)
                }
                return@ShelfGrid
            }
            if (view == "shelves") {
                shelfRows(model, shelves, tv, shelvesFailed) { shelvesAttempt++ }
                return@ShelfGrid
            }
            if (view == "lists") {
                items(lists.orEmpty(), key = { "list-${it.id}" }, span = { GridItemSpan(maxLineSpan) }) { l ->
                    wordperch.ui.kit.WpListRow(l.title, pluralStringResource(Res.plurals.library_book_count, l.count, number(l.count)), { model.open(Route.Shelf("list", l.id, l.title)) },
                        Modifier.fillMaxWidth(), trailing = WpIcons.chevronRight)
                }
                return@ShelfGrid
            }
            when (val current = pageState) {
                is Load.Failed -> if (pageBooks.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { Failed(model, current, { page(true) }) }
                Load.Loading -> if (pageBooks.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { Skeletons() }
                is Load.Ready -> if (pageBooks.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
                    when (view) {
                        "reading" -> WpStateBlock(WpIcons.bookOpen, stringResource(Res.string.library_reading_none), stringResource(Res.string.library_reading_none_note))
                        "finished" -> WpStateBlock(WpIcons.circleCheck, stringResource(Res.string.library_finished_none), stringResource(Res.string.library_finished_none_note))
                        "unread" -> WpStateBlock(WpIcons.library, stringResource(Res.string.library_unread_none), stringResource(Res.string.library_unread_none_note))
                        else -> WpStateBlock(WpIcons.library, stringResource(Res.string.library_no_books), stringResource(Res.string.library_no_books_note))
                    }
                }
            }
            items(pageBooks, key = { it.id }) { book ->
                LibraryTile(model, book, g, restore = focus.takeIf { tv && origin?.id == book.id }, beforeOpen = {
                    model.libraryOrigin = LibraryOrigin(book.id, pageBooks.indexOf(book), view, sort,
                        gridState.firstVisibleItemIndex, gridState.firstVisibleItemScrollOffset)
                }) { focusedBook = book.id }
            }
            if (cursor != null) item(span = { GridItemSpan(maxLineSpan) }) {
                Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                    WpButton(if (state is Load.Loading) stringResource(Res.string.common_loading) else stringResource(Res.string.library_show_more), { page(false) }, kind = ButtonKind.SECONDARY)
                }
            }
        }
        if (tv) {
            val canvas = wp.colors.canvas
            Box(Modifier.fillMaxWidth().height(187.dp).graphicsLayer {
                alpha = if (gridState.firstVisibleItemIndex > 0) 1f else
                    (gridState.firstVisibleItemScrollOffset / 126.dp.toPx()).coerceIn(0f, 1f)
            }.background(Brush.verticalGradient(
                0f to canvas, 0.48f to canvas.copy(alpha = 0.82f), 1f to canvas.copy(alpha = 0f),
            )))
        }
        if (sorting) {
            val inset = wp.sizes.spaceMarginX.dp
            Box(Modifier.fillMaxSize().background(wp.colors.canvas.copy(alpha = 0.42f))
                .pointerInput(Unit) { detectTapGestures { closeSort() } }
                .padding(horizontal = inset).padding(top = if (tv) 265.dp else if (wp.isPhone) 72.dp else 142.dp),
                contentAlignment = Alignment.TopEnd) {
                GlassMenu(model, sorts.map { (id, label) ->
                    MenuRow(stringResource(label), icon = if (id == sort) WpIcons.check else null) { sort = id }
                }, ::closeSort)
            }
        }
    }
}

/** A route under the library: one series' or one writer's page, or on a phone the Series or Authors list. */
@Composable
fun ShelfScreen(model: AppModel, route: Route.Shelf) {
    when (route.kind) {
        "series-list" -> SeriesScreen(model)
        "author-list" -> AuthorsScreen(model)
        "list" -> ReadingListPage(model, route)
        "upnext" -> UpNextPage(model)
        "shelf" -> ReaderShelfPage(model, route)
        "shelf-new", "shelf-edit" -> ShelfEditorPage(model, route)
        "shelf-arrange" -> ArrangeShelfPage(model, route)
        "shelves-arrange" -> ArrangeShelvesPage(model)
        else -> CatalogPage(model, route)
    }
}

/** The library's cover grid with a header above it, sized from the prototype. */
@Composable
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
internal fun ShelfGrid(g: Grid, top: Dp? = null, state: LazyGridState = rememberLazyGridState(), header: @Composable ColumnScope.() -> Unit, content: LazyGridScope.() -> Unit) {
    val margin = wp.sizes.spaceMarginX.dp
    val pad = top ?: when { wp.isTv -> 176.dp; wp.isPhone -> pageTop(); else -> 80.dp }
    val density = LocalDensity.current
    val spec = if (wp.isTv) remember(density) { with(density) { TvScrollSpec(166.dp.toPx(), 148.dp.toPx()) } }
        else LocalBringIntoViewSpec.current
    CompositionLocalProvider(LocalBringIntoViewSpec provides spec) {
        LazyVerticalGrid(
            columns = GridCells.Adaptive(g.cover.dp),
            state = state,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = margin, end = margin, top = pad, bottom = if (wp.isPhone) 30.dp else 60.dp),
            horizontalArrangement = Arrangement.spacedBy(g.gap.dp, Alignment.Start),
            verticalArrangement = Arrangement.spacedBy(g.rowGap.dp),
        ) {
            item(span = { GridItemSpan(maxLineSpan) }) {
                // The grid's row gap also falls under this header; trim it to the prototype's gap above the covers.
                val below = (if (wp.isTv) 58f else if (wp.isPhone) 18f else 28f) - g.rowGap
                Column(Modifier.layout { measurable, constraints ->
                    val p = measurable.measure(constraints)
                    val h = (p.height + below.dp.roundToPx()).coerceAtLeast(0)
                    layout(p.width, h) { p.place(0, 0) }
                }, content = header)
            }
            content()
        }
    }
}

@Composable
internal fun LibraryTile(
    model: AppModel, book: LibraryItem, g: Grid, restore: FocusRequester? = null,
    beforeOpen: () -> Unit = {}, onFocus: () -> Unit,
) {
    val c = wp.colors
    val tv = wp.isTv
    var focused by remember { mutableStateOf(false) }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val width = maxWidth
        Column(
            Modifier.fillMaxWidth().onFocusChanged { focused = it.hasFocus; if (it.hasFocus) onFocus() },
            verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 8.dp),
        ) {
            val target = if (restore == null) Modifier else Modifier.focusRequester(restore)
            // The grid must scroll to the tile's layout bounds, even while the cover is still moving.
            WpCover(book.title, target, dimensions = DpSize(width, width * 1.43f), radius = g.radius.dp, lifted = true,
                motion = Modifier.bookMotion(model, book.id),
                onClick = { beforeOpen(); model.open(Route.Book(book.id, book.title)) }) { CoverArt(model, book.id) }
            if (book.progress > 0) {
                Box(Modifier.fillMaxWidth().height(g.track.dp).clip(RoundedCornerShape(3.dp)).background(c.trackOnArt)) {
                    Box(Modifier.fillMaxWidth(book.progress / 100f).height(g.track.dp).clip(RoundedCornerShape(3.dp)).background(c.position))
                }
            } else {
                // Keep captions in line across a row whether or not a book has been started.
                Spacer(Modifier.height(g.track.dp))
            }
            // Keep the caption slot stable when focus crosses a row boundary.
            val reveal by animateFloatAsState(if (tv && !focused) 0f else 1f,
                if (wp.reduceMotion) snap() else tween(Motion.FOCUS))
            val caption = if (!tv) Modifier else Modifier.height(74.dp).clearAndSetSemantics { }
                .graphicsLayer { alpha = reveal; translationY = 6.dp.toPx() * (1f - reveal) }
            Column(caption, verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(book.title, if (tv) 26f else if (wp.isPhone) 14f else 15f, c.text1, weight = FontWeight.SemiBold, maxLines = if (tv) 1 else 2)
                book.author?.let { WpText(it, if (tv) 24f else 13f, c.text3, maxLines = 1) }
            }
        }
    }
}

/** One of the reader's Kavita reading lists, in its own order. */
@Composable
private fun ReadingListPage(model: AppModel, route: Route.Shelf) {
    val client = model.client ?: return
    val tv = model.isTv
    var state by remember(route.id) { mutableStateOf<Load<wordperch.client.ReadingListDetail>>(Load.Loading) }
    var attempt by remember { mutableStateOf(0) }
    LaunchedEffect(route.id, attempt) {
        state = try { Load.Ready(client.readingList(route.id, display = tv)) } catch (e: Throwable) { failure(e) }
    }
    // Read once in composition so a completed request invalidates the grid and its header together.
    val pageState = state
    val g = grid()
    ShelfGrid(g, header = {
        WpLargeTitle(route.name, back = stringResource(Res.string.library_library), onBack = { model.back() })
        (pageState as? Load.Ready)?.value?.let { d ->
            WpText(pluralStringResource(Res.plurals.library_list_books, d.books.size, number(d.books.size)), if (tv) 22f else 14f, wp.colors.text3, Modifier.padding(top = 6.dp))
        }
    }) {
        when (val s = pageState) {
            Load.Loading -> item(span = { GridItemSpan(maxLineSpan) }) { Skeletons() }
            is Load.Failed -> item(span = { GridItemSpan(maxLineSpan) }) { Failed(model, s, { attempt++ }) }
            is Load.Ready -> if (s.value.books.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
                WpStateBlock(WpIcons.list, stringResource(Res.string.library_list_empty), stringResource(Res.string.library_list_empty_note))
            } else items(s.value.books, key = { it.id }) { b -> LibraryTile(model, b.item(), g) {} }
        }
    }
}

/** Up next in the reader's order (F-05): move a book up or down, or take it off. Home and the TV follow this order. */
@Composable
private fun UpNextPage(model: AppModel) {
    val client = model.client ?: return
    val tv = model.isTv
    val c = wp.colors
    val scope = rememberCoroutineScope()
    var books by remember { mutableStateOf<List<wordperch.client.DisplayBook>?>(null) }
    var failed by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(client) {
        runCatching { if (tv) client.displayHome() else client.home() }.onSuccess { books = it.upNext }.onFailure { failed = failure(it).message }
    }
    fun save(next: List<wordperch.client.DisplayBook>) {
        val before = books
        books = next
        scope.launch {
            runCatching { client.reorderUpNext(next.map { it.id }, display = tv) }
                .onFailure { books = before; model.notice = tr(Res.string.library_up_next_failed_order, failure(it).message) }
        }
    }
    val margin = wp.sizes.spaceMarginX.dp
    val short = LocalShortPhone.current
    val list = books
    androidx.compose.foundation.lazy.LazyColumn(Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = margin, end = margin, top = if (tv) 120.dp else pageTop(), bottom = 32.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            WpLargeTitle(stringResource(Res.string.library_up_next), back = stringResource(Res.string.library_home), onBack = { model.back() })
            WpText(stringResource(Res.string.library_up_next_note),
                if (tv) 22f else 14f, c.text3, Modifier.padding(top = 6.dp, bottom = 12.dp))
        }
        when {
            failed != null -> item { WpText(stringResource(Res.string.library_up_next_failed, failed.orEmpty()), 15f, c.text2) }
            list == null -> item { Skeletons(3) }
            list.isEmpty() && short -> item {
                Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        WpText(stringResource(Res.string.library_up_next_none), 20f, c.text1, weight = FontWeight.SemiBold)
                        WpText(stringResource(Res.string.library_up_next_none_note), 15f, c.text2)
                    }
                    wordperch.ui.kit.WpButton(stringResource(Res.string.library_browse_library), { model.tab("library") }, icon = WpIcons.library)
                }
            }
            list.isEmpty() -> item { WpStateBlock(WpIcons.bookmark, stringResource(Res.string.library_up_next_none), stringResource(Res.string.library_up_next_none_note),
                primary = wordperch.ui.kit.StateAction(stringResource(Res.string.library_browse_library), { model.tab("library") }, WpIcons.library)) }
            else -> items(list.size, key = { list[it].id }) { i ->
                val b = list[i]
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusRow.dp)).background(c.raised).padding(10.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpText("${i + 1}", if (tv) 24f else 15f, c.text3, Modifier.width(if (tv) 36.dp else 22.dp))
                    WpCover(b.title, dimensions = androidx.compose.ui.unit.DpSize(if (tv) 60.dp else 40.dp, if (tv) 90.dp else 60.dp), radius = 4.dp,
                        onClick = { model.open(Route.Book(b.id, b.title)) }) { CoverArt(model, b.id) }
                    Column(Modifier.weight(1f)) {
                        WpText(b.title, if (tv) 26f else 16f, c.text1, weight = FontWeight.Medium, maxLines = 1)
                        b.author?.let { WpText(it, if (tv) 20f else 13f, c.text3, maxLines = 1) }
                    }
                    wordperch.ui.kit.WpIconButton(WpIcons.chevronDown, stringResource(Res.string.library_up_next_move_up, b.title), {
                        if (i > 0) save(list.toMutableList().apply { add(i - 1, removeAt(i)) })
                    }, Modifier.graphicsLayer { rotationZ = 180f })
                    wordperch.ui.kit.WpIconButton(WpIcons.chevronDown, stringResource(Res.string.library_up_next_move_down, b.title), {
                        if (i < list.size - 1) save(list.toMutableList().apply { add(i + 1, removeAt(i)) })
                    })
                    wordperch.ui.kit.WpIconButton(WpIcons.x, stringResource(Res.string.library_up_next_take_off, b.title), {
                        scope.launch {
                            runCatching { client.markBook(b.id, next = false, display = tv) }
                                .onSuccess { books = list.filter { it.id != b.id } }
                                .onFailure { model.notice = failure(it).message }
                        }
                    })
                }
            }
        }
    }
}
