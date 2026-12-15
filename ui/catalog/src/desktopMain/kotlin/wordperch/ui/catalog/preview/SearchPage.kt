package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.focus.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun SearchPage(c: Conversation, expansion: Float? = null, active: Boolean = true) {
    val search = c.journey.catalogSearch
    val tv = wp.isTv
    val edge = titleInset - view.side.dp
    val margin = with(LocalDensity.current) { 24.dp.toPx() }
    val insets = if (tv) remember(margin) { ShelfInsets(margin, margin) } else LocalBringIntoViewSpec.current
    val query = search.query.text.toString()
    val notes = !tv && search.includeNotes && c.journey.pick("reader") == 0
    val results by remember(c, query, notes, search) {
        derivedStateOf { lookup(c.journey, query, search.seriesOnly, notes) }
    }
    val scopes = results.map { it.kind }.distinct()
    var last by remember { mutableStateOf(query) }
    SideEffect { search.sharedDisplay = tv }
    LaunchedEffect(query) {
        if (last != query) {
            last = query
            search.resetResults()
        }
    }
    if (search.voice || search.phone) return SearchPrompt(c)
    if (expansion != null) return QuickLookup(c, results, expansion, active)
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = edge)) {
        if (query.isBlank() && !view.short && !tv && !search.editing && !search.options) {
            WpText(if (search.seriesOnly) "Series" else "Search", if (view.split) 39f else 32f, ink,
                Modifier.padding(top = 8.dp).semantics { heading() }, weight = FontWeight.Bold)
        }
        QueryBar(c, search.sorted(results))
        if (tv) Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
        if (search.options) {
            SearchOptions(c, search)
        } else Row(Modifier.fillMaxWidth().weight(1f)) {
            if (tv) RemoteKeys(search)
            Column(Modifier.weight(1f)) resultsPane@{
                val typed = query.isNotBlank()
                if (!typed && !search.seriesOnly) {
                    if (!tv && search.recent.isNotEmpty()) Recents(search)
                    else if (tv) SectionName("Browse", Modifier.padding(top = 14.dp))
                    if (!view.short && (tv || search.editing && search.recent.isEmpty()))
                        QueryHints(search, listOf("Books I started", "A lighthouse", "After Signal Fire"))
                } else if (typed && (tv || search.editing) && search.scope == null && !view.short) {
                    QueryHints(search, completions(query, results).take(if (tv || view.split) 3 else 2))
                }
                val single = results.singleOrNull()?.takeIf { typed && !search.table &&
                    it.kind in listOf(ResultKind.BOOK, ResultKind.AUDIOBOOK, ResultKind.SHOW) }
                if (single != null && (!search.editing || tv)) {
                    Spotlight(c, single)
                    return@resultsPane
                }
                if (typed && scopes.size > 1) {
                    val manager = LocalFocusManager.current
                    BrowseTabs(listOf("Top results") + scopes.map { it.scope },
                        search.scope?.let { scopes.indexOf(it) + 1 } ?: 0) {
                        if (!tv) manager.clearFocus()
                        search.editing = false
                        search.resetResults()
                        search.scope = scopes.getOrNull(it - 1)
                    }
                } else if (typed && results.isNotEmpty() && !view.short) {
                    SectionName(if (scopes.singleOrNull() == ResultKind.PERSON) "Characters" else "Top results")
                }
                if (results.isEmpty()) {
                    Recovery(search, query)
                } else {
                    CompositionLocalProvider(LocalBringIntoViewSpec provides insets) {
                        SearchResults(c, search, results, query.isBlank())
                    }
                }
            }
        }
    }
}

@Composable
private fun QueryHints(search: CatalogSearch, items: List<String>) {
    if (items.isEmpty()) return
    val tv = wp.isTv
    val manager = LocalFocusManager.current
    val compact = !view.split && search.query.text.isNotBlank()
    @Composable fun hint(title: String) {
        Row(Modifier.then(if (compact) Modifier.fillMaxWidth() else Modifier)
            .heightIn(min = if (tv) 70.dp else 44.dp)
            .action("Search for $title") {
                if (!tv) manager.clearFocus()
                search.type(title)
                search.submit()
            }.background(ink.copy(if (compact) 0f else .073f), pill)
            .padding(horizontal = if (tv) 22.dp else 14.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(9.dp)) {
            WpIconView(WpIcons.search, if (tv) 26f else 16f, if (compact) gold else wp.colors.text2)
            WpText(title, if (tv) 27f else 16f, ink, maxLines = 1)
        }
    }
    if (compact) Column { items.forEach { hint(it) } }
    else Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = if (tv) 12.dp else 5.dp),
        horizontalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 9.dp)) {
        items.forEach { hint(it) }
    }
}

@Composable
private fun Recents(s: CatalogSearch) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        WpText("Recent", bodySize, ink, Modifier.weight(1f), weight = FontWeight.SemiBold)
        Box(Modifier.height(44.dp).action("Clear recent searches") { s.recent.clear() }.padding(horizontal = 9.dp),
            Alignment.Center) { WpText("Clear all", meta, gold) }
    }
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        s.recent.toList().forEach { query ->
            Row(Modifier.background(ink.copy(.07f), pill), verticalAlignment = Alignment.CenterVertically) {
                Row(Modifier.height(44.dp).action("Repeat $query") { s.type(query); s.submit() }.padding(start = 15.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                    WpIconView(WpIcons.history, 17f, wp.colors.text2)
                    WpText(query, 16f, ink, Modifier.widthIn(max = 216.dp), maxLines = 1)
                }
                Button(WpIcons.x, "Remove $query", flat = true, glyph = 16) { s.recent.remove(query) }
            }
        }
    }
    Spacer(Modifier.height(6.dp))
}

@Composable
private fun Recovery(s: CatalogSearch, query: String) {
    val correction = remember(query) { spellingSuggestion(query, s.seriesOnly) }
    Column(Modifier.verticalScroll(rememberScrollState()).padding(vertical = 12.dp)) {
        SectionName("No results")
        if (correction != null) ShelfLink("Did you mean “$correction”?", WpIcons.search) {
            s.type(correction)
            s.submit()
        } else {
            WpText(if (s.seriesOnly) "Try a shorter series name." else "Try a name or a detail you remember.", bodySize, wp.colors.text2)
            if (!s.seriesOnly) QueryHints(s, listOf("A night train", "Books I started"))
        }
        ShelfLink(if (s.seriesOnly) "Browse series" else "Browse books", WpIcons.library) { s.type("") }
    }
}

/** Expand from the header icon and reveal the editor once its controls fit. */
@Composable
private fun QuickLookup(c: Conversation, results: List<LibraryMatch>, expansion: Float, active: Boolean) {
    val s = c.journey.catalogSearch
    val query = s.query.text.toString()
    val end = gutter + searchEndInset
    val width = if (view == Viewport.COMPACT) view.w.dp - gutter - end else 384.dp
    val field = 44.dp + (width - 44.dp) * expansion
    val opacity = ((expansion - .84f) / .16f).coerceIn(0f, 1f)
    val duration = if (wp.reduceMotion) 0 else 145
    val manager = LocalFocusManager.current
    LaunchedEffect(active) { if (!active) manager.clearFocus(force = true) }
    Box(Modifier.fillMaxSize()) {
        // Catch outside clicks without changing the brightness of the underlying page.
        Spacer(Modifier.fillMaxSize().pointerInput(active) {
            detectTapGestures { if (active) c.back() }
        })
        Column(Modifier.align(Alignment.TopEnd).padding(top = (headerSpace - 44.dp) / 2, end = end)
            .width(width).focusProperties { onExit = { if (active) cancelFocusChange() } }.focusGroup(),
            horizontalAlignment = Alignment.End) {
            Box(Modifier.width(field).height(44.dp).clip(pill)) {
                Spacer(Modifier.matchParentSize().graphicsLayer { alpha = expansion }.background(sheet).glass())
                // Keep the editor measured while the pill is too small for its controls.
                Box(Modifier.fillMaxSize().wrapContentWidth(Alignment.Start, unbounded = true)
                    .width(maxOf(field, 330.dp)).graphicsLayer { alpha = opacity }) {
                    QueryBar(c, results, quick = true, active = active)
                }
                Box(Modifier.size(44.dp).align(Alignment.CenterStart), Alignment.Center) {
                    WpIconView(WpIcons.search, 22f, ink)
                }
            }
            AnimatedVisibility(visible = query.isNotBlank() || s.recent.isNotEmpty(),
                enter = fadeIn(tween(duration)) + expandVertically(tween(duration), expandFrom = Alignment.Top),
                exit = fadeOut(tween(duration)) + shrinkVertically(tween(duration), shrinkTowards = Alignment.Top)) {
                val radius = RoundedCornerShape(22.dp)
                Column(Modifier.padding(top = 9.dp).width(width).heightIn(max = view.h.dp - headerSpace - 20.dp)
                    .graphicsLayer { alpha = opacity }.shadow(22.dp, radius).clip(radius).background(sheet).glass(radius)
                    .verticalScroll(rememberScrollState()).padding(horizontal = 13.dp, vertical = 9.dp)) {
                    when {
                        query.isBlank() -> Recents(s)
                        results.isEmpty() -> Recovery(s, query)
                        else -> {
                            for (title in completions(query, results).take(2))
                                ShelfLink(title, WpIcons.search) { s.type(title) }
                            for ((i, item) in results.take(4).withIndex()) {
                                val action = Modifier.fillMaxWidth().action(item.key, shape) { s.open(c, item) }
                                    .background(ink.copy(if (i == s.highlighted || item.key == s.selected) .1f else 0f), shape)
                                MatchRow(action, item, false, 14.dp, quick = true)
                            }
                        }
                    }
                    Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically) {
                        ShelfLink(if (query.isBlank() || results.isEmpty()) "Open full search" else "See all results",
                            WpIcons.arrowRight) { s.submit() }
                        if (query.isNotBlank()) Button(WpIcons.x, "Close search", flat = true, glyph = 18) { c.back() }
                    }
                }
            }
        }
        if (!active) Spacer(Modifier.matchParentSize().pointerInput(Unit) { detectTapGestures {} })
    }
}

@Composable
private fun SearchOptions(c: Conversation, search: CatalogSearch) {
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(vertical = titleGap),
        verticalArrangement = Arrangement.spacedBy(if (wp.isTv) 16.dp else 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally) {
        Column(Modifier.widthIn(max = 790.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Item("Sort by " + listOf("Relevance", "Title", "Author")[search.sort], icon = WpIcons.list, first = true) {
                search.sort = (search.sort + 1) % 3
                search.grid = LazyGridState()
                search.selected = null
            }
            Item("Table view", checked = search.table) { search.table = !search.table }
            if (!wp.isTv && !search.seriesOnly && c.journey.pick("reader") == 0)
                Item("Include my notes", checked = search.includeNotes) {
                    search.includeNotes = !search.includeNotes
                    search.resetResults()
                    search.options = false
                }
            c.to(GENRE, icon = WpIcons.library)
            c.to(SCAN, "Find a book by its words", WpIcons.scanText)
            c.to(MENTIONS, "Search the chapters you’ve read", WpIcons.bookOpen, label = "Search by meaning")
        }
    }
}

@Composable
private fun SearchResults(c: Conversation, search: CatalogSearch, matches: List<LibraryMatch>, emptyQuery: Boolean) {
    val tv = wp.isTv
    val compact = view.w < 600
    val posters = !search.table && !search.seriesOnly && (emptyQuery || search.scope == ResultKind.BOOK && view.split && !tv)
    val grouped = !search.editing && !tv && view.split && !emptyQuery && !search.table && search.scope == null && search.sort == 0 && !search.seriesOnly
    val sorted = remember(matches, search.scope, search.sort) { search.sorted(matches) }
    val columns = when {
        search.table -> 1
        grouped -> if (view.wide) 6 else 4
        posters -> when { tv -> 5; view.wide -> 7; view.short || view.split -> 5; compact -> 3; else -> 4 }
        tv -> 2
        view.w >= 1150 -> 3
        view.w >= 740 -> 2
        else -> 1
    }
    val pad = if (tv) 26.dp else if (compact) 11.dp else 16.dp
    val radius = RoundedCornerShape(if (tv) 16.dp else 10.dp)
    val chosen = search.selected
    val top = if (grouped) sorted.take(columns / 2) else sorted
    LaunchedEffect(search.highlighted) {
        if (search.highlighted >= 0) {
            val index = search.highlighted.coerceAtMost(sorted.lastIndex)
            if (index >= 0 && search.grid.layoutInfo.visibleItemsInfo.none { it.index == index })
                search.grid.scrollToItem(index)
        }
    }
    val rest = if (grouped) sorted.drop(top.size).groupBy { it.kind }.entries.sortedBy { it.key.ordinal } else emptyList()
    @Composable fun result(item: LibraryMatch, poster: Boolean) {
        val selected = sorted.getOrNull(search.highlighted) == item
        var focused by remember { mutableStateOf(false) }
        val action = Modifier.fillMaxWidth().onFocusChanged { focused = it.isFocused }
            .action(item.key, radius, initial = item.key == chosen) { search.open(c, item) }
            .then(if (tv && focused) Modifier.border(5.dp, ink, radius) else Modifier)
            .background(ink.copy(if (selected || focused) .13f else if (item.key == chosen) .065f else 0f), radius)
        if (poster) BoxWithConstraints(action.coverStop("match/" + item.key)) {
            ShelfJacket(item.id, maxWidth.value.toInt())
        } else MatchRow(action, item, search.table, pad)
    }
    LazyVerticalGrid(GridCells.Fixed(columns), state = search.grid,
        contentPadding = PaddingValues(horizontal = if (tv) 14.dp else 2.dp, vertical = pad),
        horizontalArrangement = Arrangement.spacedBy(pad), verticalArrangement = Arrangement.spacedBy(if (posters) pad else pad * .8f)) {
        items(top, key = { it.key }, span = { GridItemSpan(if (grouped) 2 else 1) }) { result(it, posters) }
        for ((kind, items) in rest) {
            item(span = { GridItemSpan(maxLineSpan) }) { SectionName(kind.scope) }
            val covers = kind == ResultKind.BOOK
            items(items, key = { it.key }, span = { GridItemSpan(if (covers) 1 else 2) }) { result(it, covers) }
        }
    }
}

@Composable
private fun MatchRow(action: Modifier, item: LibraryMatch, table: Boolean, pad: Dp, quick: Boolean = false) {
    val compact = view.w < 600
    val tv = wp.isTv
    val radius = RoundedCornerShape(if (tv) 16.dp else 10.dp)
    val plain = compact || table || quick
    val size = if (tv) 78 else if (compact || quick) 41 else 54
    Row(action.then(if (plain) Modifier else Modifier.background(ink.copy(.067f), radius))
        .heightIn(min = if (tv) 152.dp else if (compact || quick) 70.dp else 110.dp)
        .padding(horizontal = if (plain) 1.dp else pad, vertical = if (plain) 4.dp else pad * .6f),
        horizontalArrangement = Arrangement.spacedBy(pad), verticalAlignment = Alignment.CenterVertically) {
        when (item.kind) {
            ResultKind.AUTHOR -> CoverStack(sampleBooks.indices.filter { authors[it] == item.name }, size)
            ResultKind.SERIES -> CoverStack(volumesIn(item.name), size)
            ResultKind.BOOK -> Box(Modifier.coverStop("match/" + item.key)) { ShelfJacket(item.id, size) }
            ResultKind.PERSON, ResultKind.PASSAGE, ResultKind.NOTE ->
                Box(Modifier.width(size.dp).aspectRatio(.72f).background(ink.copy(.06f), radius), Alignment.Center) {
                    WpIconView(when (item.kind) {
                        ResultKind.PERSON -> WpIcons.userRound
                        ResultKind.NOTE -> WpIcons.notebookPen
                        else -> WpIcons.bookOpen
                    }, if (tv) 40f else 24f, gold)
                }
            else -> Box(Modifier.coverStop("match/" + item.key)) { Album(item.id, size) }
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText(item.name, bodySize, ink, weight = FontWeight.Medium, maxLines = 2)
            WpText(item.subtitle, if (compact) 14f else meta, wp.colors.text2, maxLines = 2)
        }
        if (table && view.split && item.kind == ResultKind.BOOK) {
            WpText(authors[item.id], meta, wp.colors.text2, Modifier.weight(.52f))
            WpText(sampleBooks[item.id].year.toString(), meta, wp.colors.text2)
        }
        if (plain && !quick) WpIconView(WpIcons.chevronRight, meta, dim)
    }
}
