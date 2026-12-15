package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun SearchPage(c: Conversation) {
    val search = c.journey.catalogSearch
    val tv = wp.isTv
    val edge = titleInset - view.side.dp
    val margin = with(LocalDensity.current) { 24.dp.toPx() }
    val insets = if (tv) remember(margin) { ShelfInsets(margin, margin) } else LocalBringIntoViewSpec.current
    val query = search.query.text.toString()
    val results = remember(query, search) { searchCatalog(query, search.seriesOnly) }
    val scopes = results.map { it.kind }.distinct()
    var last by remember { mutableStateOf(query) }
    LaunchedEffect(query) {
        if (last != query) {
            last = query
            search.selected = null
            search.scope = null
            search.grid.requestScrollToItem(0)
        }
    }
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = edge)) {
        Top(c, if (search.seriesOnly) "Series" else "Search") {
            Button(if (search.options) WpIcons.x else WpIcons.ellipsis, "Search options", size = if (tv) 64 else 44) {
                search.options = !search.options
            }
        }
        val input = remember { FocusRequester() }
        val hint = when {
            search.seriesOnly -> "Search series"
            view.w < 380 -> "Books, series, authors…"
            else -> "Books, series, authors, audio"
        }
        Field(search.query, hint, searchFocus = input)
        LaunchedEffect(Unit) {
            if (c.journey.focusQuery) {
                c.journey.focusQuery = false
                input.requestFocus()
            }
        }
        if (search.options) {
            SearchOptions(c, search)
        } else Row(Modifier.fillMaxWidth().weight(1f)) {
            if (tv) RemoteKeys(search)
            Column(Modifier.weight(1f)) {
                if (tv && query.isNotBlank()) {
                    val suggestions = results.filter { it.name.contains(query.trim(), true) && !it.name.equals(query.trim(), true) }.take(3)
                    if (suggestions.isNotEmpty()) {
                        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(vertical = 12.dp),
                            horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                            for (suggestion in suggestions) {
                                ChoicePill(suggestion.name, icon = WpIcons.search) { search.type(suggestion.name) }
                            }
                        }
                    }
                }
                if (query.isNotBlank() && scopes.size > 1) {
                    BrowseTabs(listOf("Top results") + scopes.map { it.scope },
                        search.scope?.let { scopes.indexOf(it) + 1 } ?: 0) {
                        search.selected = null
                        search.scope = scopes.getOrNull(it - 1)
                        search.grid.requestScrollToItem(0)
                    }
                } else if (tv || query.isNotBlank()) {
                    SectionName(if (query.isBlank()) "Browse" else if (results.isEmpty()) "No results" else "Top results")
                }
                if (results.isEmpty()) {
                    val correction = remember(query) { spellingSuggestion(query, search.seriesOnly) }
                    if (correction != null) {
                        ShelfLink("Did you mean “$correction”?", WpIcons.search) { search.type(correction) }
                    } else WpText("Try a shorter title, series or author name.", bodySize, wp.colors.text2)
                    ShelfLink(if (search.seriesOnly) "Browse series" else "Browse books", WpIcons.library) { search.type("") }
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
    val grouped = !tv && view.split && !emptyQuery && !search.table && search.scope == null && search.sort == 0 && !search.seriesOnly
    val sorted = remember(matches, search.scope, search.sort) {
        val items = matches.filter { search.scope == null || it.kind == search.scope }
        when (search.sort) {
            1 -> items.sortedBy { it.name }
            2 -> items.sortedBy { if (it.kind == ResultKind.AUDIOBOOK || it.kind == ResultKind.SHOW)
                bylines[it.id] else authors[it.id] }
            else -> items
        }
    }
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
    val rest = if (grouped) sorted.drop(top.size).groupBy { it.kind }.entries.sortedBy { it.key.ordinal } else emptyList()
    @Composable fun result(item: LibraryMatch, poster: Boolean) {
        val action = Modifier.fillMaxWidth().action(item.key, radius, initial = item.key == chosen) { search.open(c, item) }
        if (poster) BoxWithConstraints(action) {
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
private fun MatchRow(action: Modifier, item: LibraryMatch, table: Boolean, pad: Dp) {
    val compact = view.w < 600
    val tv = wp.isTv
    val radius = RoundedCornerShape(if (tv) 16.dp else 10.dp)
    val plain = compact || table
    val size = if (tv) 83 else if (compact) 43 else 55
    Row(action.then(if (plain) Modifier else Modifier.background(ink.copy(.067f), radius))
        .heightIn(min = if (tv) 166.dp else if (compact) 72.dp else 110.dp)
        .padding(horizontal = if (plain) 1.dp else pad, vertical = if (plain) 4.dp else pad * .6f),
        horizontalArrangement = Arrangement.spacedBy(pad), verticalAlignment = Alignment.CenterVertically) {
        when (item.kind) {
            ResultKind.AUTHOR -> CoverStack(sampleBooks.indices.filter { authors[it] == item.name }, size)
            ResultKind.SERIES -> CoverStack(volumesIn(item.name), size)
            ResultKind.BOOK -> ShelfJacket(item.id, size)
            else -> Album(item.id, size)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText(item.name, bodySize, ink, weight = FontWeight.Medium, maxLines = 2)
            WpText(item.subtitle, meta, wp.colors.text2, maxLines = 2)
        }
        if (table && view.split && item.kind == ResultKind.BOOK) {
            WpText(authors[item.id], meta, wp.colors.text2, Modifier.weight(.52f))
            WpText(sampleBooks[item.id].year.toString(), meta, wp.colors.text2)
        }
        if (plain) WpIconView(WpIcons.chevronRight, meta, dim)
    }
}

/** The remote can enter a title and move straight across to the matches. No microphone access. */
@Composable
private fun RemoteKeys(search: CatalogSearch) {
    val first = remember { search.selected == null }
    Column(Modifier.width(462.dp).padding(top = 44.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        val keys = if (search.digits) "1234567890" else "abcdefghijklmnopqrstuvwxyz"
        keys.chunked(6).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                row.forEach { ch ->
                    Box(Modifier.size(60.dp).action(ch.toString(), shape, initial = first && ch == keys.first()) {
                        search.type(search.query.text.toString() + ch)
                    }, Alignment.Center) { WpText(ch.toString(), 34f, ink) }
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            @Composable fun key(label: String, click: () -> Unit) {
                Box(Modifier.height(68.dp).action(label, shape, click = click).padding(horizontal = 14.dp), Alignment.Center) {
                    WpText(label, 26f, wp.colors.text2)
                }
            }
            key(if (search.digits) "ABC" else "123") { search.digits = !search.digits }
            key("Space") {
                val text = search.query.text.toString()
                if (text.isNotEmpty() && !text.endsWith(' ')) search.type("$text ")
            }
            key("Delete") { search.type(search.query.text.toString().dropLast(1)) }
        }
    }
}
