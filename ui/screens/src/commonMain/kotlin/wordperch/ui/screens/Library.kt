package wordperch.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.produceState
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import wordperch.client.CatalogProgress
import wordperch.client.ShelfBook
import androidx.compose.ui.graphics.graphicsLayer
import wordperch.client.ReadingListSummary
import wordperch.client.ShelfCounts
import wordperch.ui.kit.WpLargeTitle
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wpTap
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp

/** A book on the library shelf. */
private data class LibraryItem(val id: String, val title: String, val author: String?, val progress: Int, val status: String = "unread")

private fun ShelfBook.item() = LibraryItem(id, title, author, progressPercent, status)

/** Tile sizes from the prototype: cover width, column gap, row gap, cover radius and track height. */
private data class Grid(val cover: Float, val gap: Float, val rowGap: Float, val radius: Float, val track: Float)

@Composable
private fun grid() = when {
    wp.isTv -> Grid(248f, 40f, 44f, 10f, 5f)
    wp.isPhone -> Grid(110f, 16f, 22f, 6f, 3f)
    else -> Grid(150f, 42f, 30f, 7f, 3f)
}

/** The library's reading-state filters, as the prototype's chips name them. */
private val views = listOf("all" to "All", "reading" to "Reading", "unread" to "Not started", "finished" to "Finished")

/** The orders the library can be in, as its sort control names them. */
private val sorts = listOf("added" to "Recently added", "title" to "Title", "author" to "Author")

/**
 * The whole library as a cover grid: every book, or those being read, not started or finished, newest first or
 * by title or author. On a phone, Series and Authors are chips here that open their own pages.
 */
@Composable
fun LibraryScreen(model: AppModel) {
    val client = model.client ?: return
    val tv = model.isTv
    // One immutable value per load, so a lazy grid sees each page as a whole new list.
    var books by remember(client) { mutableStateOf(emptyList<LibraryItem>()) }
    var counts by remember(client) { mutableStateOf<ShelfCounts?>(null) }
    var total by remember(client) { mutableStateOf<Int?>(null) }
    var syncing by remember(client) { mutableStateOf<CatalogProgress?>(null) }
    var cursor by remember(client) { mutableStateOf<String?>(null) }
    var state by remember(client) { mutableStateOf<Load<Unit>>(Load.Loading) }
    var view by remember { mutableStateOf(if (model.libraryReading) "reading" else "all") }
    var sort by remember { mutableStateOf("added") }
    model.libraryReading = false
    // The reader's Kavita reading lists, shown in place of the grid under Lists.
    var lists by remember(client) { mutableStateOf<List<ReadingListSummary>?>(null) }
    LaunchedEffect(client) { lists = runCatching { client.readingLists(display = tv) }.getOrNull() }
    val scope = rememberCoroutineScope()

    fun page(first: Boolean) = scope.launch {
        if (first) state = Load.Loading
        state = try {
            // A paired TV pages the same catalogue through its display session.
            val next = if (first) null else cursor
            val shelf = if (tv) client.displayShelf(next, status = view, sort = sort) else client.shelf(next, status = view, sort = sort)
            val more = shelf.books.map { it.item() }
            books = if (first) more else books + more
            if (first) { counts = shelf.counts ?: counts; total = shelf.total }
            syncing = shelf.syncing
            cursor = shelf.nextCursor
            Load.Ready(Unit)
        } catch (e: Throwable) {
            failure(e)
        }
    }
    LaunchedEffect(client, view, sort) { if (view != "lists") page(true) }

    val g = grid()
    // On TV the focused book washes the shelf in its colours.
    var focusedBook by remember { mutableStateOf<String?>(null) }
    if (tv) Backdrop(model, focusedBook ?: books.firstOrNull { it.progress > 0 }?.id ?: books.firstOrNull()?.id, quiet = true)
    ShelfGrid(g, header = {
        if (wp.isPhone) {
            WpText("Library", 34f, wp.colors.text1, Modifier.semantics { heading() }.padding(top = 4.dp, bottom = 6.dp), weight = FontWeight.Bold,
                letterSpacing = -0.5f)
            // The phone has no top bar, so Series, Authors and the order sit in their own row.
            Row(Modifier.fillMaxWidth().padding(bottom = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                WpButton("Series", { model.open(Route.Shelf("series-list", 0, "Series")) }, kind = ButtonKind.SECONDARY, compact = true)
                WpButton("Authors", { model.open(Route.Shelf("author-list", 0, "Authors")) }, kind = ButtonKind.SECONDARY, compact = true)
                Spacer(Modifier.weight(1f))
                val at = sorts.indexOfFirst { it.first == sort }
                WpButton(sorts[at].second, { sort = sorts[(at + 1) % sorts.size].first }, kind = ButtonKind.DIMMED, icon = WpIcons.list, compact = true)
            }
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 12.dp)) {
            Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 8.dp)) {
                for ((id, label) in views) {
                    val count = when (id) {
                        "all" -> counts?.all ?: total
                        "reading" -> counts?.reading
                        "unread" -> counts?.unread
                        "finished" -> counts?.finished
                        else -> null
                    }
                    WpChip(label, view == id, { view = id }, count = count)
                }
                // Lists shows once the reader has a reading list in Kavita.
                if (!lists.isNullOrEmpty()) WpChip("Lists", view == "lists", { view = "lists" }, count = lists?.size)
            }
            if (!wp.isPhone) {
                val at = sorts.indexOfFirst { it.first == sort }
                // One control that steps through the orders, as the prototype's "Recently added" does.
                WpButton(sorts[at].second, { sort = sorts[(at + 1) % sorts.size].first }, kind = ButtonKind.SECONDARY, icon = WpIcons.list, compact = true)
            }
        }
        syncing?.let { s ->
            WpText("Getting your library from your server: ${s.done} of ${s.total} series so far. Series and authors fill in as it goes.",
                if (tv) 22f else 13f, wp.colors.text3, Modifier.padding(top = 10.dp))
        }
    }) {
        if (view == "lists") {
            items(lists.orEmpty(), key = { "list-${it.id}" }, span = { GridItemSpan(maxLineSpan) }) { l ->
                wordperch.ui.kit.WpListRow(l.title, if (l.count == 1) "1 book" else "${l.count} books", { model.open(Route.Shelf("list", l.id, l.title)) },
                    Modifier.fillMaxWidth(), trailing = WpIcons.chevronRight)
            }
            return@ShelfGrid
        }
        when (val current = state) {
            is Load.Failed -> if (books.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { Failed(model, current, { page(true) }) }
            Load.Loading -> if (books.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { Skeletons() }
            is Load.Ready -> if (books.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
                when (view) {
                    "reading" -> WpStateBlock(WpIcons.bookOpen, "Nothing in progress", "Books you start reading on any device show up here.")
                    "finished" -> WpStateBlock(WpIcons.circleCheck, "Nothing finished yet", "Books you finish here or in Kavita's reader show up here.")
                    "unread" -> WpStateBlock(WpIcons.library, "You've started everything", "Every book you can see has been opened.")
                    else -> WpStateBlock(WpIcons.library, "No books yet", "Books in your library appear here. If you expect some, ask the owner to check which libraries you can see.")
                }
            }
        }
        items(books, key = { it.id }) { book -> LibraryTile(model, book, g) { focusedBook = book.id } }
        if (cursor != null) item(span = { GridItemSpan(maxLineSpan) }) {
            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                WpButton(if (state is Load.Loading) "Loading…" else "Show more", { page(false) }, kind = ButtonKind.SECONDARY)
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
        else -> CatalogPage(model, route)
    }
}

/** The library's cover grid with a header above it, sized from the prototype. */
@Composable
private fun ShelfGrid(g: Grid, top: Dp? = null, header: @Composable ColumnScope.() -> Unit, content: LazyGridScope.() -> Unit) {
    val margin = wp.sizes.spaceMarginX.dp
    val pad = top ?: when { wp.isTv -> 176.dp; wp.isPhone -> pageTop(); else -> 80.dp }
    LazyVerticalGrid(
        columns = GridCells.FixedSize(g.cover.dp),
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = margin, end = margin, top = pad, bottom = if (wp.isPhone) 140.dp else 60.dp),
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

@Composable
private fun LibraryTile(model: AppModel, book: LibraryItem, g: Grid, onFocus: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    var focused by remember { mutableStateOf(false) }
    Column(
        Modifier.width(g.cover.dp).onFocusChanged { focused = it.hasFocus; if (it.hasFocus) onFocus() },
        verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 8.dp),
    ) {
        WpCover(book.title, dimensions = DpSize(g.cover.dp, (g.cover * 1.5f).dp), radius = g.radius.dp, lifted = true,
            onClick = { model.open(Route.Book(book.id, book.title)) }) { CoverArt(model, book.id) }
        if (book.progress > 0) {
            Box(Modifier.fillMaxWidth().height(g.track.dp).clip(RoundedCornerShape(3.dp)).background(c.trackOnArt)) {
                Box(Modifier.fillMaxWidth(book.progress / 100f).height(g.track.dp).clip(RoundedCornerShape(3.dp)).background(c.position))
            }
        } else {
            // Keep captions in line across a row whether or not a book has been started.
            Spacer(Modifier.height(g.track.dp))
        }
        // On TV the shelf stays quiet: a book names itself only when focused.
        if (!tv || focused) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(book.title, if (tv) 26f else if (wp.isPhone) 14f else 15f, c.text1, weight = FontWeight.SemiBold, maxLines = if (tv) 1 else 2)
                book.author?.let { WpText(it, if (tv) 24f else 13f, c.text3, maxLines = if (tv) 1 else 2) }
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
    val g = grid()
    ShelfGrid(g, header = {
        WpLargeTitle(route.name, back = "Library", onBack = { model.back() })
        (state as? Load.Ready)?.value?.let { d ->
            WpText(if (d.books.size == 1) "1 book, kept in Kavita" else "${d.books.size} books, kept in Kavita", if (tv) 22f else 14f, wp.colors.text3, Modifier.padding(top = 6.dp))
        }
    }) {
        when (val s = state) {
            Load.Loading -> item(span = { GridItemSpan(maxLineSpan) }) { Skeletons() }
            is Load.Failed -> item(span = { GridItemSpan(maxLineSpan) }) { Failed(model, s, { attempt++ }) }
            is Load.Ready -> if (s.value.books.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
                WpStateBlock(WpIcons.list, "Nothing in this list", "Add books to it from a book's menu, here or in Kavita.")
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
                .onFailure { books = before; model.notice = "Couldn't change the order. ${failure(it).message}" }
        }
    }
    val margin = wp.sizes.spaceMarginX.dp
    androidx.compose.foundation.lazy.LazyColumn(Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = margin, end = margin, top = if (tv) 120.dp else pageTop(), bottom = 140.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            WpLargeTitle("Up next", back = "Home", onBack = { model.back() })
            WpText("The order Home shows, on every device. The first book is the one offered when you finish another.",
                if (tv) 22f else 14f, c.text3, Modifier.padding(top = 6.dp, bottom = 12.dp))
        }
        val list = books
        when {
            failed != null -> item { WpText("Couldn't load Up next. $failed", 15f, c.text2) }
            list == null -> item { Skeletons(3) }
            list.isEmpty() -> item { WpStateBlock(WpIcons.bookmark, "Nothing up next", "Add books from their menu, and put them in the order you'll read them.") }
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
                    wordperch.ui.kit.WpIconButton(WpIcons.chevronDown, "Move ${b.title} up", {
                        if (i > 0) save(list.toMutableList().apply { add(i - 1, removeAt(i)) })
                    }, Modifier.graphicsLayer { rotationZ = 180f })
                    wordperch.ui.kit.WpIconButton(WpIcons.chevronDown, "Move ${b.title} down", {
                        if (i < list.size - 1) save(list.toMutableList().apply { add(i + 1, removeAt(i)) })
                    })
                    wordperch.ui.kit.WpIconButton(WpIcons.x, "Take ${b.title} off Up next", {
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
