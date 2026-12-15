package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

/** A visit owns its filters, vertical position and return target. Series keep their reading order. */
internal class AuthorVisit(val origin: Int, val credit: String?) {
    val name = authors[origin]
    val books = sampleBooks.indices.filter { authors[it] == name }.sortedByDescending { sampleBooks[it].year }
    val series = books.mapNotNull { sampleBooks[it].series }.distinct()
    val shelves = buildMap {
        put("Books", books)
        if (series.isNotEmpty()) put("Series", series.map { volumesIn(it).first() })
        if (books.size > 10) {
            put("Standalone novels", books.filter { sampleBooks[it].series == null && sampleBooks[it].genre != "Short stories" })
            put("Short stories", books.filter { sampleBooks[it].genre == "Short stories" })
        }
    }
    var page by mutableStateOf<String?>(null)
    var query by mutableStateOf(TextFieldState())
    var sort by mutableIntStateOf(0)
    var selected by mutableStateOf<String?>(null)
    var expanded by mutableStateOf(false)
    var options by mutableStateOf(false)
    val overview = ScrollState(0)
    var grid = LazyGridState()
    // A series can be entered from its shelf or from a matching search.
    private var searchGrid: LazyGridState? = null
    fun matchingSeries(): String? {
        val text = query.text.trim().toString()
        if (page != "Books" || text.isEmpty()) return null
        return series.singleOrNull { it.contains(text, ignoreCase = true) }
    }

    fun open(label: String) {
        if (label == matchingSeries()) {
            searchGrid = grid
        } else {
            searchGrid = null
            sort = 0
            query = TextFieldState()
        }
        page = label
        selected = null
        grid = LazyGridState()
        options = false
    }
    fun results(): List<Int> {
        val key = page ?: return books
        if (key in series) return volumesIn(key)
        val text = query.text.trim().toString()
        val matches = shelves.getValue(key).filter { id ->
            titles[id].contains(text, true) || sampleBooks[id].series?.contains(text, true) == true
        }
        return when (sort) {
            1 -> matches.sortedBy { sampleBooks[it].year }
            2 -> matches.sortedBy { titles[it] }
            else -> matches
        }
    }
    fun back(): Boolean {
        if (options) { options = false; return true }
        val key = page ?: return false
        selected = key
        val prior = searchGrid
        if (prior == null) {
            page = null
        } else {
            grid = prior
            searchGrid = null
            page = "Books"
        }
        return true
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun AuthorPage(c: Conversation) {
    // Leave room for the focus ring and zoomed jacket when moving between distant rows.
    val margin = with(LocalDensity.current) { 24.dp.toPx() }
    val insets = if (wp.isTv) remember(margin) { ShelfInsets(margin, margin) } else LocalBringIntoViewSpec.current
    CompositionLocalProvider(LocalBringIntoViewSpec provides insets) {
        AuthorContent(c)
    }
}

@Composable
private fun AuthorContent(c: Conversation) {
    val j = c.journey
    val visit = checkNotNull(j.authorVisit)
    val tv = wp.isTv
    val inset = titleInset
    val page = visit.page
    val returning = visit.selected
    val width = when { tv -> 226; view.wide -> (view.w * .136f).toInt(); view.split -> 148; view.short -> 100; else -> 114 }
    val spacing = when { tv -> 28.dp; view.split -> 20.dp; else -> 14.dp }
    val radius = RoundedCornerShape(if (tv) 14.dp else 9.dp)
    fun open(id: Int, target: String) {
        visit.selected = target
        j.book = id
        c.visit(DETAIL)
    }
    Column(Modifier.fillMaxSize().then(view.safe)) {
        Box(Modifier.padding(horizontal = inset - view.side.dp)) {
            Top(c, if (page != null) page else "") {
                if (page == null) {
                    if (visit.books.size > 1) Button(WpIcons.search, "Find a book", size = if (tv) 64 else 44) { visit.open("Books") }
                    Button(if (visit.options) WpIcons.x else WpIcons.ellipsis, "Author options", size = if (tv) 64 else 44) {
                        visit.options = !visit.options
                    }
                } else if (page !in visit.series) {
                    val order = listOf("Newest", "Oldest", "Title")[visit.sort]
                    Row(Modifier.heightIn(min = if (tv) 64.dp else 44.dp).action("Sort by $order") {
                        visit.sort = (visit.sort + 1) % 3
                        visit.selected = null
                        visit.grid = LazyGridState()
                    }.padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        WpText(order, bodySize, ink)
                        WpIconView(WpIcons.chevronDown, meta, dim, Modifier.padding(start = 8.dp))
                    }
                }
            }
        }
        if (visit.options) {
            Column(Modifier.padding(horizontal = inset)) {
                if (visit.name == authors.first()) c.to(ENRICH, icon = WpIcons.userRound)
                c.to(CORRECT, "Check sources and suggested changes", WpIcons.info)
            }
        }
        val edge = inset - view.side.dp
        if (page != null) {
            val ordered = page in visit.series
            if (!ordered) Box(Modifier.padding(horizontal = edge)) { Field(visit.query, "Search by title or series") }
            val text = visit.query.text.toString()
            val results = remember(page, text, visit.sort) { visit.results() }
            // Changing a filter starts at the top. Re-entering the same results keeps the saved grid.
            var lastFilter by remember(page) { mutableStateOf(text) }
            LaunchedEffect(page, text) {
                if (text != lastFilter) {
                    lastFilter = text
                    visit.selected = null
                    visit.grid.scrollToItem(0)
                }
            }
            val columns = when { tv -> 7; view.wide -> 6; view.short -> 5; view.split -> 4; else -> 3 }
            Row(Modifier.fillMaxWidth().padding(horizontal = edge), verticalAlignment = Alignment.CenterVertically) {
                WpText(if (ordered) "In reading order" else if (results.isEmpty()) "No titles found" else
                    "${results.size} " + if (results.size == 1) "book" else "books", meta, wp.colors.text2,
                    Modifier.padding(vertical = spacing))
                visit.matchingSeries()?.let { series ->
                    Spacer(Modifier.weight(1f))
                    Row(Modifier.heightIn(min = if (tv) 68.dp else 44.dp)
                        .action("Reading order for $series", initial = returning == series) { visit.open(series) }
                        .padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        WpText("$series · Reading order", meta, ink)
                        WpIconView(WpIcons.chevronRight, meta, dim, Modifier.padding(start = 4.dp))
                    }
                }
            }
            LazyVerticalGrid(GridCells.Fixed(columns), state = visit.grid,
                contentPadding = PaddingValues(horizontal = edge, vertical = if (tv) 24.dp else spacing * .55f),
                horizontalArrangement = Arrangement.spacedBy(spacing), verticalArrangement = Arrangement.spacedBy(spacing)) {
                itemsIndexed(results, key = { _, id -> id }) { n, id ->
                    BoxWithConstraints {
                        val target = titles[id]
                        Column(Modifier.fillMaxWidth().action(target, radius,
                            initial = returning == target || returning == null && n == 0 && text.isEmpty()) { open(id, target) }) {
                            AuthorJacket(id, this@BoxWithConstraints.maxWidth.value.toInt())
                            WpText(if (ordered) "Book ${n + 1}" else sampleBooks[id].year.toString(),
                                meta, dim, Modifier.padding(top = 6.dp))
                        }
                    }
                }
            }
        } else {
            Column(Modifier.fillMaxWidth().verticalScroll(visit.overview).padding(bottom = titleGap)) {
                AuthorIntro(visit, edge)
                for ((label, entries) in visit.shelves) {
                    if (entries.isEmpty()) continue
                    val series = label == "Series"
                    val scroll = j.shelfScroll("author/${visit.name}/$label")
                    Row(Modifier.fillMaxWidth().padding(horizontal = edge), verticalAlignment = Alignment.CenterVertically) {
                        SectionName(label)
                        Spacer(Modifier.weight(1f))
                        if (!series && entries.size > 8) {
                            Row(Modifier.heightIn(min = if (tv) 68.dp else 44.dp).action("See all ${entries.size} $label",
                                initial = returning == label) { visit.open(label) }.padding(horizontal = 6.dp),
                                verticalAlignment = Alignment.CenterVertically) {
                                WpText("See all ${entries.size}", meta + 1f, wp.colors.text2)
                                WpIconView(WpIcons.chevronRight, meta, dim, Modifier.padding(start = 4.dp))
                            }
                        }
                        ShelfArrows(label, scroll, width.dp + spacing, edge)
                    }
                    Row(Modifier.fillMaxWidth().horizontalScroll(scroll).padding(horizontal = edge, vertical = spacing * .72f),
                        horizontalArrangement = Arrangement.spacedBy(spacing)) {
                        (if (series) entries else entries.take(10)).forEach { id ->
                            val target = if (series) checkNotNull(sampleBooks[id].series) else titles[id]
                            val token = if (series) target else "$label/$target"
                            Column(Modifier.width(width.dp).action(target, radius,
                                initial = returning == token || returning == null && label == "Books" && id == entries.first()) {
                                if (series) visit.open(target) else open(id, token)
                            }) {
                                if (series) {
                                    val volumes = volumesIn(target)
                                    CoverStack(volumes, width)
                                    WpText(target, bodySize, ink, Modifier.padding(top = spacing * .5f), FontWeight.Medium)
                                    WpText("${volumes.size} books", meta, wp.colors.text2)
                                } else AuthorJacket(id, width)
                            }
                        }
                    }
                    Spacer(Modifier.height(spacing))
                }
            }
        }
    }
}

/** Equal focus bounds keep Down on the same column when a jacket is slightly shorter. */
@Composable
private fun AuthorJacket(id: Int, width: Int) {
    Box(Modifier.width(width.dp).aspectRatio(.68f).clearAndSetSemantics { }, Alignment.Center) {
        Jacket(id, width)
    }
}

@Composable
private fun AuthorIntro(visit: AuthorVisit, edge: Dp) {
    val tv = wp.isTv
    val wide = view.split || view.short
    val count = visit.books.size
    val size = when { tv -> 252; view.short -> 104; wide -> 158; else -> 91 }
    Row(Modifier.fillMaxWidth().padding(horizontal = edge).padding(bottom = titleGap, top = 4.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(titleGap, Alignment.CenterHorizontally)) {
        CoverStack(visit.books, size)
        Column(Modifier.widthIn(max = if (tv) 960.dp else 592.dp).weight(1f, false),
            verticalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 6.dp)) {
            WpText(visit.name, when { tv -> 72f; wide -> 44f; else -> 30f }, ink, book = true)
            val info = if (count == 1) "1 book in your library" else "$count books   ·   ${visit.series.size} series"
            WpText(info, meta + 1f, wp.colors.text2)
            if (visit.name == authors.first()) {
                val short = "Mae Linden writes mysteries set along the coast."
                val extra = " Her Harbour novels follow two families whose stories meet at a lighthouse and a river gate."
                Column(Modifier.heightIn(min = 44.dp).action("About Mae Linden", shape) { visit.expanded = !visit.expanded }) {
                    WpText(if (visit.expanded) short + extra else short, bodySize, wp.colors.text2, lineHeight = 1.32f)
                    WpText(if (visit.expanded) "Less" else "More", meta, ink, weight = FontWeight.SemiBold)
                }
            }
        }
    }
}

@Composable
private fun CoverStack(ids: List<Int>, width: Int) {
    val stack = ids.take(3)
    val face = (width * .78f).toInt()
    Box(Modifier.width(width.dp).height((width * 1.24f).dp).clearAndSetSemantics { }, Alignment.Center) {
        stack.indices.reversed().forEach { i ->
            val turn = when (i) { 2 -> -1; 1 -> 1; else -> 0 }
            Jacket(stack[i], face, Modifier.graphicsLayer {
                translationX = (width * .093f * turn).dp.toPx()
                rotationZ = 8f * turn
                scaleX = if (i == 0) 1f else .93f
                scaleY = scaleX
            })
        }
    }
}
