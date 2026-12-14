package wordperch.ui.screens.library

import wordperch.ui.kit.rememberInteraction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.foundation.layout.size
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import wordperch.reader.SeriesVolumes
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import wordperch.client.Author
import wordperch.client.AuthorDetail
import wordperch.client.SeriesDetail
import wordperch.client.SeriesGroup
import wordperch.client.ShelfBook
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpLargeTitle
import wordperch.ui.kit.WpListRow
import wordperch.ui.kit.WpProgressLine
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Backdrop
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.rememberTabList

// Series and Authors, as the prototype has them: a searchable list beside the chosen one's detail on a TV, tablet or
// wide window, and the list then the detail as pages of their own on a phone. Both come from the catalog the server
// keeps of the reader's Kavita, so a Kavita series that holds several books is one series here and each book is its own.

private suspend fun AppModel.seriesList(): List<SeriesGroup> = named { client!!.let { if (isTv) it.displaySeries() else it.series() }.series }
private suspend fun AppModel.authorList(): List<Author> = named { client!!.let { if (isTv) it.displayAuthors() else it.authors() }.authors }

/** Opened straight on Series or Authors, the navigation still needs the reader's name, which Home loads. */
private suspend fun <T> AppModel.named(load: suspend () -> T): T {
    if (readerName == null) runCatching { client!!.let { c -> readerName = if (isTv) c.displayHome().readerName else c.home().readerName } }
    return load()
}
private suspend fun AppModel.seriesDetail(id: String): SeriesDetail = client!!.let { if (isTv) it.displaySeriesDetail(id) else it.seriesDetail(id) }
private suspend fun AppModel.authorDetail(id: String): AuthorDetail = client!!.let { if (isTv) it.displayAuthorDetail(id) else it.authorDetail(id) }

/** "Reading", "Not started" and "Finished" filters, as the prototype's chips name a reading state. */
private val states = listOf("all" to "All", "reading" to "Reading", "unread" to "Not started", "finished" to "Finished")

/** The width of the list beside a detail, from the prototype. */
@Composable
private fun listWidth(): Dp = if (wp.isTv) 560.dp else 340.dp

/** Two panes, the list and the detail, or on a phone just the list. */
@Composable
private fun MasterDetail(list: @Composable () -> Unit, detail: @Composable BoxScope.() -> Unit) {
    val margin = wp.sizes.spaceMarginX.dp
    if (wp.isPhone) {
        Box(Modifier.fillMaxSize()) { list() }
        return
    }
    Row(Modifier.fillMaxSize().padding(start = margin, end = margin, top = pageTop()), horizontalArrangement = Arrangement.spacedBy(if (wp.isTv) 56.dp else 32.dp)) {
        Box(Modifier.width(listWidth()).fillMaxHeight()) { list() }
        Box(Modifier.weight(1f).fillMaxHeight(), content = detail)
    }
}

// ---- Series ----

@Composable
fun SeriesScreen(model: AppModel) {
    val phone = wp.isPhone
    val list = loadSeriesList(model)
    var chosen by remember { mutableStateOf<String?>(null) }
    val ready = (list.state as? Load.Ready)?.value
    val shownId = chosen ?: ready?.let { all -> (all.firstOrNull { it.status == "reading" } ?: all.firstOrNull())?.id }
    MasterDetail(
        list = {
            SeriesList(model, list, shownId) { group, focusOnly ->
                if (phone) { if (!focusOnly) model.open(Route.Shelf("series", group.id, group.name)) } else chosen = group.id
            }
        },
        detail = {
            val id = shownId
            if (id != null) SeriesDetailPane(model, id, Modifier.fillMaxSize()) else if (ready?.isEmpty() == true) {
                WpStateBlock(WpIcons.layoutGrid, "No series yet", "Books your server keeps together as a series appear here.")
            }
        },
    )
}

private class SeriesLoad(val state: Load<List<SeriesGroup>>, val retry: () -> Unit)

@Composable
private fun loadSeriesList(model: AppModel): SeriesLoad {
    var attempt by remember { mutableIntStateOf(0) }
    var state by remember { mutableStateOf<Load<List<SeriesGroup>>>(Load.Loading) }
    LaunchedEffect(model.client, attempt) {
        state = Load.Loading
        state = try { Load.Ready(model.seriesList()) } catch (e: Throwable) { failure(e) }
    }
    return SeriesLoad(state, { attempt++ })
}

/** The reader's series grouped by where they are in each, with a search and the reading-state chips. */
@Composable
private fun SeriesList(model: AppModel, load: SeriesLoad, selected: String?, onChoose: (SeriesGroup, Boolean) -> Unit) {
    val phone = wp.isPhone
    val c = wp.colors
    val tv = wp.isTv
    val search = rememberTextFieldState()
    var query by remember { mutableStateOf("") }
    LaunchedEffect(search) { snapshotFlow { search.text.toString() }.collect { query = it.trim() } }
    var filter by remember { mutableStateOf("all") }
    val all = (load.state as? Load.Ready)?.value.orEmpty()
    val matching = all.filter { query.isEmpty() || it.name.contains(query, true) || it.author?.contains(query, true) == true }
    val shown = matching.filter { filter == "all" || it.status == filter }
    LazyColumn(
        Modifier.fillMaxSize(),
        state = rememberTabList(model),
        contentPadding = if (wp.isPhone) PaddingValues(start = wp.sizes.spaceMarginX.dp, end = wp.sizes.spaceMarginX.dp, top = pageTop(), bottom = 32.dp)
        else PaddingValues(bottom = 60.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        if (phone) item { WpLargeTitle("Series", back = "Library", onBack = { model.back() }) }
        item {
            WpField(search, if (all.isEmpty()) "Search series" else "Search ${count(all.size)} series", Modifier.fillMaxWidth().padding(bottom = 12.dp))
        }
        item {
            Row(Modifier.padding(bottom = 16.dp).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for ((id, label) in states) {
                    val n = if (id == "all") matching.size else matching.count { it.status == id }
                    WpChip(label, filter == id, { filter = id }, count = n.takeIf { all.isNotEmpty() && (id == "all" || id == "reading") })
                }
            }
        }
        when (val s = load.state) {
            Load.Loading -> item { Skeletons(4) }
            is Load.Failed -> item { Failed(model, s, load.retry) }
            is Load.Ready -> if (shown.isEmpty()) item {
                WpText(if (all.isEmpty()) "Series on your server appear here once it has read your library." else "No series match.",
                    if (tv) 24f else 15f, c.text3, Modifier.padding(top = 12.dp))
            }
        }
        for ((state, heading) in listOf("reading" to "Reading", "unread" to "Not started", "finished" to "Finished")) {
            val group = shown.filter { it.status == state }
            if (group.isEmpty()) continue
            item(key = "h-$state") { SectionHeading(heading) }
            items(group, key = { "s${it.id}" }) { s ->
                FocusChoose(onFocus = { if (tv) onChoose(s, true) }) {
                    WpListRow(s.name, seriesMeta(s), { onChoose(s, false) }, selected = s.id == selected && !wp.isPhone,
                        cover = s.cover?.let { id -> { CoverArt(model, id) } }, trailing = if (wp.isPhone) WpIcons.chevronRight else null)
                }
            }
        }
    }
}

private fun seriesMeta(s: SeriesGroup): String {
    val books = s.books ?: 0
    return when (s.status) {
        "finished" -> "Finished all $books"
        "reading" -> if (s.read > 0) "${s.read} of $books read" else "$books books, reading"
        else -> listOfNotNull(if (books == 1) "1 book" else "$books books", s.author).joinToString(", ")
    }
}

/** One series: its books in order, where the reader is, and the book to open next. */
@Composable
internal fun SeriesDetailPane(model: AppModel, id: String, modifier: Modifier = Modifier) {
    val c = wp.colors
    val tv = wp.isTv
    var attempt by remember { mutableIntStateOf(0) }
    var state by remember(id) { mutableStateOf<Load<SeriesDetail>>(Load.Loading) }
    LaunchedEffect(id, attempt) {
        state = try { Load.Ready(model.seriesDetail(id)) } catch (e: Throwable) { failure(e) }
    }
    val detail = when (val s = state) {
        Load.Loading -> { Box(modifier) { Skeletons(3) }; return }
        is Load.Failed -> { Box(modifier) { Failed(model, s, { attempt++ }) }; return }
        is Load.Ready -> s.value
    }
    if (tv) Backdrop(model, detail.next ?: detail.books.firstOrNull()?.id, quiet = true)
    val next = detail.books.firstOrNull { it.id == detail.next }
    val reading = detail.books.firstOrNull { it.status == "reading" }
    Column(modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(if (tv) 28.dp else 16.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp)) {
            WpText(detail.name, if (tv) 64f else if (wp.isPhone) 30f else 36f, c.text1, Modifier.semantics { heading() }, book = true, maxLines = 2)
            val years = listOfNotNull(detail.firstYear, detail.lastYear).distinct().joinToString("–")
            listOfNotNull(detail.author, years.ifEmpty { null }).joinToString(" · ").ifEmpty { null }?.let { WpText(it, if (tv) 26f else 15f, c.text2, maxLines = 2) }
            // "7 of 9 owned · 5 read": the volumes the library lacks count toward the series (#136).
            WpText(SeriesVolumes.summary(detail.books.size, detail.missing.size, detail.read), if (tv) 24f else 14f, c.text3, maxLines = 1)
            if (reading != null) {
                WpProgressLine(reading.progressPercent / 100f, readingLine(detail, reading), Modifier.padding(top = 4.dp), color = c.text3)
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (next != null) {
                val verb = if (next.status == "reading") "Continue" else "Start"
                WpButton(if (wp.isPhone) verb else "$verb ${next.title}", { model.open(Route.Book(next.id, next.title)) }, icon = WpIcons.play)
            }
            // Ask is about one book; for a series it asks from the book the reader is in, so it knows how far they are.
            val about = reading ?: next ?: detail.books.firstOrNull()
            if (about != null && model.canAsk) WpButton(if (wp.isPhone) "Ask" else "Ask about the series", {
                model.ask("Tell me about the ${detail.name} series so far, without spoilers past where I am.", about.id, about.title)
            }, kind = ButtonKind.SECONDARY, icon = WpIcons.messageCircle)
            else detail.authorId?.let { aid ->
                WpButton("More by ${detail.author}", { model.open(Route.Shelf("author", aid, detail.author.orEmpty())) }, kind = ButtonKind.SECONDARY)
            }
        }
        VolumeStrip(model, seriesVolumes(detail.books, detail.missing))
        if (reading != null) {
            Column(verticalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 8.dp)) {
                SectionHeading("Where you are")
                val number = reading.number?.let(::formatNumber) ?: "${detail.books.indexOf(reading) + 1}"
                WpText("Book $number, ${reading.title}. ${reading.progressPercent}% read.", if (tv) 26f else 16f, c.text1, book = true, maxLines = 2)
                if (model.canAsk) Row(horizontalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) {
                    WpButton("Recap ${detail.name} so far", { model.ask(CatchUpAsk.RECAP, reading.id, reading.title) }, kind = ButtonKind.DIMMED, compact = !tv)
                    WpButton("Who's who so far", { model.ask(CatchUpAsk.CAST, reading.id, reading.title) }, kind = ButtonKind.DIMMED, compact = !tv)
                }
            }
        }
        detail.summary?.let { about ->
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SectionHeading("About")
                WpText(about, if (tv) 26f else 16f, c.text2, book = true, maxLines = if (tv) 4 else 6, lineHeight = 1.45f)
            }
        }
        if (detail.genres.isNotEmpty()) WpText(detail.genres.joinToString(" · ") { g -> g.replaceFirstChar(Char::uppercaseChar) }, if (tv) 22f else 13f, c.text3)
    }
}

// ---- Authors ----

@Composable
fun AuthorsScreen(model: AppModel) {
    val phone = wp.isPhone
    var attempt by remember { mutableIntStateOf(0) }
    var state by remember { mutableStateOf<Load<List<Author>>>(Load.Loading) }
    LaunchedEffect(model.client, attempt) {
        state = Load.Loading
        state = try { Load.Ready(model.authorList()) } catch (e: Throwable) { failure(e) }
    }
    var chosen by remember { mutableStateOf<String?>(null) }
    val ready = (state as? Load.Ready)?.value
    val shownId = chosen ?: ready?.maxByOrNull { it.books ?: 0 }?.id
    MasterDetail(
        list = {
            AuthorList(model, state, { attempt++ }, shownId) { a, focusOnly ->
                if (phone) { if (!focusOnly) model.open(Route.Shelf("author", a.id, a.name)) } else chosen = a.id
            }
        },
        detail = {
            val id = shownId
            if (id != null) AuthorDetailPane(model, id, Modifier.fillMaxSize()) else if (ready?.isEmpty() == true) {
                WpStateBlock(WpIcons.users, "No authors yet", "Writers named in your books appear here.")
            }
        },
    )
}

/** Writers A to Z by surname, under a letter each, with a search. */
@Composable
private fun AuthorList(model: AppModel, state: Load<List<Author>>, retry: () -> Unit, selected: String?, onChoose: (Author, Boolean) -> Unit) {
    val phone = wp.isPhone
    val c = wp.colors
    val tv = wp.isTv
    val search = rememberTextFieldState()
    var query by remember { mutableStateOf("") }
    LaunchedEffect(search) { snapshotFlow { search.text.toString() }.collect { query = it.trim() } }
    val all = (state as? Load.Ready)?.value.orEmpty()
    var filter by remember { mutableStateOf("all") }
    val matching = all.filter { query.isEmpty() || it.name.contains(query, true) }
    val shown = matching.filter { filter == "all" || it.status == filter }
    LazyColumn(
        Modifier.fillMaxSize(),
        state = rememberTabList(model),
        contentPadding = if (wp.isPhone) PaddingValues(start = wp.sizes.spaceMarginX.dp, end = wp.sizes.spaceMarginX.dp, top = pageTop(), bottom = 32.dp)
        else PaddingValues(bottom = 60.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        if (phone) item { WpLargeTitle("Authors", back = "Library", onBack = { model.back() }) }
        item {
            WpField(search, if (all.isEmpty()) "Search authors" else "Search ${count(all.size)} authors", Modifier.fillMaxWidth().padding(bottom = 12.dp))
        }
        if (all.isNotEmpty()) item {
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(bottom = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for ((id, label) in listOf("all" to "All", "reading" to "Reading", "finished" to "Finished")) {
                    val n = if (id == "all") matching.size else matching.count { it.status == id }
                    WpChip(label, filter == id, { filter = id }, count = n)
                }
            }
        }
        when (state) {
            Load.Loading -> item { Skeletons(5) }
            is Load.Failed -> item { Failed(model, state, retry) }
            is Load.Ready -> if (shown.isEmpty()) item {
                WpText(if (all.isEmpty()) "Writers named in your books appear here." else "No authors match.", if (tv) 24f else 15f, c.text3,
                    Modifier.padding(top = 12.dp))
            }
        }
        // The server sorts by surname, so each letter's writers come together.
        shown.groupBy { surnameLetter(it.name) }.forEach { (letter, people) ->
            item(key = "h-$letter") { SectionHeading(letter) }
            items(people, key = { "a${it.id}" }) { a ->
                FocusChoose(onFocus = { if (tv) onChoose(a, true) }) {
                    val meta = listOfNotNull(a.books?.let { if (it == 1) "1 book" else "$it books" },
                        a.series?.takeIf { it > 0 }?.let { if (it == 1) "1 series" else "$it series" },
                        when { a.read > 0 -> "${a.read} finished"; a.status == "reading" -> "reading"; else -> null }).joinToString(", ")
                    WpListRow(a.name, meta.ifEmpty { null }, { onChoose(a, false) }, selected = a.id == selected && !wp.isPhone,
                        cover = a.cover?.let { id -> { CoverArt(model, id) } }, trailing = if (wp.isPhone) WpIcons.chevronRight else null)
                }
            }
        }
    }
}

private fun surnameLetter(name: String): String {
    val n = name.trim()
    val key = if (',' in n) n else n.split(Regex("\\s+")).lastOrNull().orEmpty()
    return key.firstOrNull { it.isLetter() }?.uppercaseChar()?.toString() ?: "#"
}

/** One writer: their books here, series first, and the one to read next. */
@Composable
internal fun AuthorDetailPane(model: AppModel, id: String, modifier: Modifier = Modifier) {
    val c = wp.colors
    val tv = wp.isTv
    var attempt by remember { mutableIntStateOf(0) }
    var state by remember(id) { mutableStateOf<Load<AuthorDetail>>(Load.Loading) }
    LaunchedEffect(id, attempt) {
        state = try { Load.Ready(model.authorDetail(id)) } catch (e: Throwable) { failure(e) }
    }
    val detail = when (val s = state) {
        Load.Loading -> { Box(modifier) { Skeletons(3) }; return }
        is Load.Failed -> { Box(modifier) { Failed(model, s, { attempt++ }) }; return }
        is Load.Ready -> s.value
    }
    val reading = detail.books.firstOrNull { it.status == "reading" }
    val next = reading ?: detail.books.firstOrNull { it.status == "unread" } ?: detail.books.firstOrNull()
    if (tv) Backdrop(model, next?.id, quiet = true)
    Column(modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(if (tv) 28.dp else 16.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp)) {
            WpText(detail.name, if (tv) 64f else if (wp.isPhone) 30f else 36f, c.text1, Modifier.semantics { heading() }, book = true, maxLines = 2)
            val n = detail.books.size
            val line = (if (n == 1) "1 book in your library" else "$n books in your library") +
                (if (detail.read > 0) ". You finished ${detail.read}." else ".")
            WpText(line, if (tv) 26f else 15f, c.text2, maxLines = 2)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (next != null) {
                val verb = when (next.status) { "reading" -> "Continue"; "finished" -> "Read again"; else -> "Start" }
                WpButton(if (wp.isPhone) verb else "$verb ${next.title}", { model.open(Route.Book(next.id, next.title)) }, icon = WpIcons.play)
                if (model.canAsk) WpButton(if (wp.isPhone) "Ask" else "Ask about ${detail.name}", { model.ask("What should I know about ${detail.name}'s books?", next.id, next.title) },
                    kind = ButtonKind.SECONDARY, icon = WpIcons.messageCircle)
            }
        }
        // Each series together, in its order; then the books on their own.
        detail.books.groupBy { it.seriesId }.forEach { (series, books) ->
            Column(verticalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 8.dp)) {
                val first = books.first()
                if (series != null) SectionHeading(first.series.orEmpty(), action = "See series") {
                    model.open(Route.Shelf("series", series, first.series.orEmpty()))
                } else SectionHeading(if (detail.books.any { it.seriesId != null }) "Other books" else "In your library")
                BookStrip(model, books, numbered = series != null)
            }
        }
        if (next != null && detail.books.size > 1 && model.canAsk) Column(verticalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 8.dp)) {
            SectionHeading("Ask about their books")
            Row(horizontalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) {
                WpButton("Where should I start next?", { model.ask("Of ${detail.name}'s books in my library, where should I start next?", next.id, next.title) },
                    kind = ButtonKind.DIMMED, compact = !tv)
                WpButton("What ties their books together?", { model.ask("What ties ${detail.name}'s books together?", next.id, next.title) },
                    kind = ButtonKind.DIMMED, compact = !tv)
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            SectionHeading("Your reading")
            ReadingLine("Finished", "${detail.read} of ${detail.books.size}")
            ReadingLine("Reading now", if (detail.reading == 0) "None" else "${detail.reading}")
            if (detail.series > 0) ReadingLine("Series", "${detail.series}")
        }
    }
}

// ---- Pieces ----

/** Opened from a list or a link on a phone: one series' or one writer's page; elsewhere, the same with a way back. */
@Composable
fun CatalogPage(model: AppModel, route: Route.Shelf) {
    val margin = wp.sizes.spaceMarginX.dp
    Column(Modifier.fillMaxSize().padding(start = margin, end = margin, top = pageTop())) {
        WpLargeTitle("", back = if (route.kind == "author") "Authors" else "Series", onBack = { model.back() })
        Box(Modifier.weight(1f).padding(top = 8.dp)) {
            if (route.kind == "author") AuthorDetailPane(model, route.id, Modifier.fillMaxSize().padding(bottom = if (wp.isPhone) 30.dp else 40.dp))
            else SeriesDetailPane(model, route.id, Modifier.fillMaxSize().padding(bottom = if (wp.isPhone) 30.dp else 40.dp))
        }
    }
}

/** Books as covers in a row, each with its number in the series, its title and where the reader is. */
@Composable
internal fun BookStrip(model: AppModel, books: List<ShelfBook>, numbered: Boolean, current: String? = null, inset: Dp = 0.dp) {
    val c = wp.colors
    val tv = wp.isTv
    val width = if (tv) 180f else if (wp.isPhone) 92f else 112f
    LazyRow(contentPadding = PaddingValues(horizontal = inset), horizontalArrangement = Arrangement.spacedBy(if (tv) 28.dp else 14.dp)) {
        items(books, key = { it.id }) { b ->
            Column(Modifier.width(width.dp), verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp)) {
                WpCover(b.title, dimensions = DpSize(width.dp, (width * 1.5f).dp), radius = if (tv) 8.dp else 6.dp, lifted = b.id == current,
                    onClick = { if (b.id != current) model.open(Route.Book(b.id, b.title)) }) { CoverArt(model, b.id) }
                val label = if (numbered && b.number != null) "${formatNumber(b.number!!)}. ${b.title}" else b.title
                WpText(label, if (tv) 22f else 13f, if (b.id == current) c.text1 else c.text2,
                    weight = if (b.id == current) FontWeight.SemiBold else FontWeight.Normal, maxLines = 2)
                WpText(statusLine(b), if (tv) 20f else 12f, c.text3, maxLines = 1)
            }
        }
    }
}

/** One place in a series (#136): a book the reader has, or a volume their library lacks. */
internal sealed interface SeriesVolume {
    data class Owned(val book: ShelfBook) : SeriesVolume
    data class Missing(val number: Int) : SeriesVolume
}

/**
 * A series' books and missing volumes in number order: missing 3 goes before the first book numbered above 3, missing
 * volumes past the last numbered book follow it, and books without a number come last, as the server orders them.
 */
internal fun seriesVolumes(books: List<ShelfBook>, missing: List<Int>): List<SeriesVolume> {
    val gaps = ArrayDeque(missing.distinct().sorted())
    val out = ArrayList<SeriesVolume>(books.size + gaps.size)
    val (numbered, loose) = books.partition { it.number != null }
    for (b in numbered) {
        while (gaps.isNotEmpty() && gaps.first() < b.number!!) out += SeriesVolume.Missing(gaps.removeFirst())
        out += SeriesVolume.Owned(b)
    }
    while (gaps.isNotEmpty()) out += SeriesVolume.Missing(gaps.removeFirst())
    loose.mapTo(out) { SeriesVolume.Owned(it) }
    return out
}

/** A series volume's state (#136): Read, Reading with how far, or Unread. */
internal fun volumeStatus(b: ShelfBook): String = when (b.status) {
    "finished" -> "Read"
    "reading" -> "Reading · ${b.progressPercent}%"
    else -> "Unread"
}

/** "Book 4 of 9, 34% into Title": by the book's own number, out of every volume the series has. */
internal fun readingLine(detail: SeriesDetail, reading: ShelfBook): String {
    val number = reading.number?.let(::formatNumber) ?: "${detail.books.indexOf(reading) + 1}"
    return "Book $number of ${detail.books.size + detail.missing.size}, ${reading.progressPercent}% into ${reading.title}"
}

/**
 * A series' volumes in order (#136): covers of the books the reader has, and dimmed placeholders for the ones their
 * library lacks. A placeholder takes focus, so a remote moves across it, but opens nothing and asks for no cover.
 */
@Composable
private fun VolumeStrip(model: AppModel, volumes: List<SeriesVolume>) {
    val c = wp.colors
    val tv = wp.isTv
    val width = if (tv) 180f else if (wp.isPhone) 92f else 112f
    LazyRow(horizontalArrangement = Arrangement.spacedBy(if (tv) 28.dp else 14.dp)) {
        items(volumes, key = { v -> when (v) { is SeriesVolume.Owned -> v.book.id; is SeriesVolume.Missing -> "missing:${v.number}" } }) { v ->
            Column(Modifier.width(width.dp), verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp)) {
                when (v) {
                    is SeriesVolume.Owned -> {
                        val b = v.book
                        WpCover(b.title, dimensions = DpSize(width.dp, (width * 1.5f).dp), radius = if (tv) 8.dp else 6.dp,
                            onClick = { model.open(Route.Book(b.id, b.title)) }) { CoverArt(model, b.id) }
                        WpText(if (b.number != null) "${formatNumber(b.number!!)}. ${b.title}" else b.title, if (tv) 22f else 13f, c.text2, maxLines = 2)
                        WpText(volumeStatus(b), if (tv) 20f else 12f, if (b.status == "reading") c.text2 else c.text3, maxLines = 1)
                    }
                    is SeriesVolume.Missing -> {
                        MissingVolume(v.number, width)
                        WpText("Book ${v.number}", if (tv) 22f else 13f, c.text3, Modifier.clearAndSetSemantics { }, maxLines = 2)
                        WpText("Missing", if (tv) 20f else 12f, c.text3.copy(alpha = 0.7f), Modifier.clearAndSetSemantics { }, maxLines = 1)
                    }
                }
            }
        }
    }
}

/** A dimmed placeholder the size of a cover, with the volume's number. */
@Composable
private fun MissingVolume(number: Int, width: Float) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val shape = RoundedCornerShape(if (tv) 8.dp else 6.dp)
    Box(
        Modifier.semantics(mergeDescendants = true) { contentDescription = "Book $number, not in your library" }
            .focusable(interactionSource = i.source)
            .size(width.dp, (width * 1.5f).dp)
            .clip(shape)
            .background(c.raised.copy(alpha = 0.45f))
            .border(if (i.focused) 3.dp else 1.dp, if (i.focused) c.focusRing else c.hairline, shape),
        contentAlignment = Alignment.Center,
    ) {
        WpText("$number", width * 0.32f, c.text3.copy(alpha = 0.55f), Modifier.clearAndSetSemantics { }, book = true, weight = FontWeight.Medium)
    }
}

internal fun statusLine(b: ShelfBook): String = when (b.status) {
    "finished" -> "Finished"
    "reading" -> "Reading, ${b.progressPercent}%"
    else -> b.year?.toString() ?: "Not started"
}

internal fun formatNumber(n: Double): String = if (n % 1.0 == 0.0) n.toLong().toString() else n.toString()

private fun count(n: Int): String = n.toString().reversed().chunked(3).joinToString(",").reversed()

@Composable
private fun SectionHeading(text: String, action: String? = null, onAction: (() -> Unit)? = null) {
    val tv = wp.isTv
    Row(Modifier.fillMaxWidth().padding(top = if (tv) 18.dp else 12.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        WpText(text, if (tv) 22f else 13f, wp.colors.text3, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
        if (action != null && onAction != null) WpButton(action, onAction, kind = ButtonKind.SECONDARY, compact = true)
    }
}

/** A line of the reader's own numbers, its label at the start and its value at the end, as the prototype lists them. */
@Composable
private fun ReadingLine(label: String, value: String) {
    val tv = wp.isTv
    Row(Modifier.widthIn(max = if (tv) 640.dp else 420.dp).fillMaxWidth().padding(vertical = if (tv) 8.dp else 6.dp),
        verticalAlignment = Alignment.CenterVertically) {
        WpText(label, if (tv) 24f else 15f, wp.colors.text1, Modifier.weight(1f))
        WpText(value, if (tv) 24f else 15f, wp.colors.text3)
    }
}

/** Runs [onFocus] when the remote's focus lands inside, so a TV list shows the focused entry's detail beside it. */
@Composable
private fun FocusChoose(onFocus: () -> Unit, content: @Composable () -> Unit) {
    Box(Modifier.onFocusChanged { if (it.hasFocus) onFocus() }) { content() }
}
