@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package wordperch.ui.screens.library

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import wordperch.client.DisplayBook
import wordperch.client.ShelfBook
import wordperch.reader.ReaderShelf
import wordperch.reader.ReaderShelves
import wordperch.reader.ShelfInput
import wordperch.reader.ShelfLibrary
import wordperch.reader.ShelfRules
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.SettingTrailing
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconButton
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpLargeTitle
import wordperch.ui.kit.WpListRow
import wordperch.ui.kit.WpSettingsRow
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.reader.ReadingSpeed

/*
 * Collections and smart shelves (#135). A collection is the reader's own books in their own order, which they may share
 * with the household to read. A smart shelf is saved rules, read again each time it's opened. A TV shows both and
 * changes neither: they're made and changed on the reader's phone, tablet or browser.
 */

/** The read states, ratings, formats and "added within" choices a smart shelf offers, as the editor names them. */
internal val shelfStates = listOf("unread" to "Not started", "reading" to "Reading", "finished" to "Finished")
internal val shelfRatings = listOf("loved" to "Loved it", "liked" to "Liked it", "not" to "Not for me", "unrated" to "Not rated")
internal val shelfFormats = listOf("epub" to "EPUB", "pdf" to "PDF", "comic" to "Comics")
internal val shelfAdded = listOf(null to "Any time", 7 to "Last week", 30 to "Last month", 90 to "Last 3 months", 365 to "Last year")
internal val shelfSorts = listOf("added" to "Recently added", "title" to "Title", "author" to "Author")

/** Hours as the editor writes them: 2, 1.5. */
internal fun hoursText(hours: Double?): String = when {
    hours == null -> ""
    hours == kotlin.math.floor(hours) -> hours.toLong().toString()
    else -> ((hours * 10).toLong() / 10.0).toString()
}

/** Hours the reader typed, with a comma or a point; null when blank. Throws nothing: [hoursValid] says whether it reads. */
internal fun hoursOf(text: String): Double? = text.trim().replace(',', '.').takeIf { it.isNotEmpty() }?.toDoubleOrNull()?.takeIf { it >= 0 && it <= 10_000 }
internal fun hoursValid(text: String): Boolean = text.isBlank() || hoursOf(text) != null

/**
 * A shelf being made or changed. Lists hold IDs; [names] keeps the names of the authors and series chosen, for their
 * chips. [kind] never changes once the shelf exists.
 */
internal data class ShelfDraft(
    val kind: String,
    val name: String = "",
    val description: String = "",
    val authors: List<String> = emptyList(),
    val series: List<String> = emptyList(),
    val genres: List<String> = emptyList(),
    val formats: Set<String> = emptySet(),
    val states: Set<String> = emptySet(),
    val ratings: Set<String> = emptySet(),
    val addedWithinDays: Int? = null,
    val minHours: String = "",
    val maxHours: String = "",
    val libraries: Set<String> = emptySet(),
    val sort: String = if (kind == ReaderShelf.SMART) "added" else "manual",
    val shared: Boolean = false,
    val home: Boolean = false,
    val names: Map<String, String> = emptyMap(),
) {
    val smart: Boolean get() = kind == ReaderShelf.SMART

    /** The rules this draft saves, in the order the editor shows their values; null for a collection. */
    fun rules(): ShelfRules? = if (!smart) null else ShelfRules(
        authors = authors, series = series, genres = genres, formats = shelfFormats.map { it.first }.filter { it in formats },
        states = shelfStates.map { it.first }.filter { it in states }, ratings = shelfRatings.map { it.first }.filter { it in ratings },
        addedWithinDays = addedWithinDays, minHours = hoursOf(minHours), maxHours = hoursOf(maxHours), libraries = libraries.sorted(),
    )

    fun input() = ShelfInput(kind, name.trim(), description.trim().ifEmpty { null }, rules(), sort, shared && !smart, home)

    /** What stops it being saved, in the reader's words; null when it can be. */
    fun problem(): String? = when {
        name.isBlank() -> "Give it a name."
        name.trim().length > 80 -> "Use a name of 80 characters or fewer."
        description.length > 500 -> "Keep the description to 500 characters."
        !hoursValid(minHours) || !hoursValid(maxHours) -> "Write a length in hours, such as 2 or 1.5."
        hoursOf(minHours) != null && hoursOf(maxHours) != null && hoursOf(minHours)!! > hoursOf(maxHours)!! -> "The shortest length is longer than the longest."
        listOf(authors, series, genres).any { it.size > ShelfRules.MAX_VALUES } -> "Choose up to ${ShelfRules.MAX_VALUES} of each."
        else -> null
    }

    companion object {
        fun of(shelf: ReaderShelf): ShelfDraft {
            val r = shelf.rules ?: ShelfRules()
            return ShelfDraft(
                kind = shelf.kind, name = shelf.name, description = shelf.description.orEmpty(), authors = r.authors, series = r.series,
                genres = r.genres, formats = r.formats.toSet(), states = r.states.toSet(), ratings = r.ratings.toSet(),
                addedWithinDays = r.addedWithinDays, minHours = hoursText(r.minHours), maxHours = hoursText(r.maxHours),
                libraries = r.libraries.toSet(), sort = shelf.sort, shared = shelf.shared, home = shelf.home,
            )
        }
    }
}

/** A smart shelf's rules in a line, for its row and page: "Mystery · Not started · Under 4 hours". */
internal fun rulesSummary(rules: ShelfRules, libraries: List<ShelfLibrary> = emptyList()): String {
    fun names(values: List<String>, all: List<Pair<String, String>>) = all.filter { it.first in values }.joinToString(" or ") { it.second }
    fun count(n: Int, one: String, many: String) = if (n == 1) "1 $one" else "$n $many"
    val hours = when {
        rules.minHours != null && rules.maxHours != null -> "${hoursText(rules.minHours)} to ${hoursText(rules.maxHours)} hours"
        rules.maxHours != null -> "Under ${hoursText(rules.maxHours)} hours"
        rules.minHours != null -> "Over ${hoursText(rules.minHours)} hours"
        else -> null
    }
    val parts = listOfNotNull(
        rules.genres.takeIf { it.isNotEmpty() }?.joinToString(" or "),
        rules.authors.takeIf { it.isNotEmpty() }?.let { count(it.size, "author", "authors") },
        rules.series.takeIf { it.isNotEmpty() }?.let { count(it.size, "series", "series") },
        names(rules.formats, shelfFormats).ifEmpty { null },
        names(rules.states, shelfStates).ifEmpty { null },
        names(rules.ratings, shelfRatings).ifEmpty { null },
        shelfAdded.firstOrNull { it.first != null && it.first == rules.addedWithinDays }?.second
            ?: rules.addedWithinDays?.let { "Added in the last $it days" },
        hours,
        libraries.filter { it.id in rules.libraries }.joinToString(" or ") { it.name }.ifEmpty { null },
    )
    return parts.joinToString(" · ").ifEmpty { "Every book" }
}

/** What a shelf's row says under its name. */
internal fun shelfMeta(shelf: ReaderShelf, libraries: List<ShelfLibrary> = emptyList()): String = when {
    shelf.smart -> "Smart shelf · " + rulesSummary(shelf.rules ?: ShelfRules(), libraries)
    else -> listOfNotNull(
        shelf.books?.let { if (it == 1) "1 book" else "$it books" },
        shelf.owner?.let { "Shared by $it" } ?: "Shared with your household".takeIf { shelf.shared },
    ).joinToString(" · ")
}

/** The Library's Shelves view: the reader's collections and smart shelves, then those the household shares. */
internal fun LazyGridScope.shelfRows(model: AppModel, shelves: ReaderShelves?, tv: Boolean, failed: Load.Failed?, retry: () -> Unit) {
    if (shelves == null) {
        item(span = { GridItemSpan(maxLineSpan) }) { if (failed != null) Failed(model, failed, retry) else Skeletons(3) }
        return
    }
    if (!tv) item(span = { GridItemSpan(maxLineSpan) }) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpButton("New collection", { model.open(Route.Shelf("shelf-new", ReaderShelf.COLLECTION, "New collection")) }, icon = WpIcons.plus, compact = true)
            WpButton("New smart shelf", { model.open(Route.Shelf("shelf-new", ReaderShelf.SMART, "New smart shelf")) },
                kind = ButtonKind.SECONDARY, icon = WpIcons.sparkles, compact = true)
            // Their order is Library's and Home's.
            if (shelves.mine.size > 1) WpButton("Arrange", { model.open(Route.Shelf("shelves-arrange", "", "Arrange shelves")) },
                kind = ButtonKind.DIMMED, icon = WpIcons.gripVertical, compact = true)
        }
    }
    if (shelves.mine.isEmpty() && shelves.shared.isEmpty()) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            WpStateBlock(WpIcons.libraryBig, "No shelves yet",
                if (tv) "Make collections and smart shelves on your phone, tablet or browser. They show here too."
                else "A collection holds the books you choose, in your order. A smart shelf fills itself from rules, such as unread mysteries under four hours.")
        }
        return
    }
    items(shelves.mine, key = { "shelf-${it.id}" }, span = { GridItemSpan(maxLineSpan) }) { s ->
        WpListRow(s.name, shelfMeta(s, shelves.libraries), { model.open(Route.Shelf("shelf", s.id, s.name)) }, Modifier.fillMaxWidth())
    }
    if (shelves.shared.isNotEmpty()) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            WpText("Shared with you", if (tv) 26f else 15f, wp.colors.text2, Modifier.padding(top = if (tv) 24.dp else 14.dp), weight = FontWeight.SemiBold)
        }
        items(shelves.shared, key = { "shared-${it.id}" }, span = { GridItemSpan(maxLineSpan) }) { s ->
            WpListRow(s.name, shelfMeta(s, shelves.libraries), { model.open(Route.Shelf("shelf", s.id, s.name)) }, Modifier.fillMaxWidth())
        }
    }
}

/**
 * One collection or smart shelf as a cover grid, paged through the catalog: a collection in its own order unless the
 * reader chose another, a smart shelf in its saved order. The reader's own shelf can be changed from here.
 */
@Composable
internal fun ReaderShelfPage(model: AppModel, route: Route.Shelf) {
    val client = model.client ?: return
    val tv = model.isTv
    val scope = rememberCoroutineScope()
    var info by remember(route.id) { mutableStateOf<ReaderShelf?>(null) }
    var books by remember(route.id) { mutableStateOf(emptyList<LibraryItem>()) }
    var total by remember(route.id) { mutableStateOf<Int?>(null) }
    var cursor by remember(route.id) { mutableStateOf<String?>(null) }
    var state by remember(route.id) { mutableStateOf<Load<Unit>>(Load.Loading) }
    var attempt by remember { mutableIntStateOf(0) }
    var confirmDelete by remember { mutableStateOf(false) }
    val wpm = ReadingSpeed.wpm
    suspend fun load(next: String?) {
        val page = if (tv) client.displayShelf(next, sort = "shelf", shelf = route.id, wpm = wpm)
            else client.shelf(next, sort = "shelf", shelf = route.id, wpm = wpm)
        books = (if (next == null) emptyList() else books) + page.books.map { it.item() }
        if (next == null) total = page.total
        cursor = page.nextCursor
    }
    LaunchedEffect(route.id, attempt) {
        state = Load.Loading
        state = try {
            info = client.shelfInfo(route.id, display = tv)
            load(null)
            Load.Ready(Unit)
        } catch (e: Throwable) { failure(e) }
    }
    val g = grid()
    val pageState = state
    val shelf = info
    ShelfGrid(g, header = {
        WpLargeTitle(shelf?.name ?: route.name, back = "Library", onBack = { model.back() })
        shelf?.let { s ->
            val line = listOfNotNull(
                total?.let { if (it == 1) "1 book" else "$it books" },
                if (s.smart) rulesSummary(s.rules ?: ShelfRules()) else s.owner?.let { "Shared by $it" } ?: "Shared with your household".takeIf { s.shared },
            ).joinToString(" · ")
            WpText(line, if (tv) 22f else 14f, wp.colors.text3, Modifier.padding(top = 6.dp))
            s.description?.let { WpText(it, if (tv) 22f else 15f, wp.colors.text2, Modifier.padding(top = 4.dp).widthIn(max = 760.dp)) }
            if (s.mine && !tv) Row(Modifier.padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpButton("Edit", { model.open(Route.Shelf("shelf-edit", s.id, s.name)) }, kind = ButtonKind.SECONDARY, icon = WpIcons.penLine, compact = true)
                if (!s.smart && (s.books ?: 0) > 1) WpButton("Arrange", { model.open(Route.Shelf("shelf-arrange", s.id, s.name)) },
                    kind = ButtonKind.SECONDARY, icon = WpIcons.gripVertical, compact = true)
                WpButton("Delete", { confirmDelete = true }, kind = ButtonKind.DIMMED, icon = WpIcons.trash2, compact = true)
            }
            if (confirmDelete) Column(Modifier.padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WpText(if (s.smart) "Delete this smart shelf? Its books stay in your library." else "Delete this collection? Its books stay in your library.",
                    15f, wp.colors.text1)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Keep it", { confirmDelete = false }, kind = ButtonKind.SECONDARY, compact = true)
                    WpButton("Delete", {
                        scope.launch {
                            runCatching { client.removeShelf(s.id) }
                                .onSuccess { model.notice = "Deleted ${s.name}."; model.back() }
                                .onFailure { model.notice = failure(it).message }
                        }
                    }, compact = true)
                }
            }
        }
    }) {
        when (val s = pageState) {
            Load.Loading -> if (books.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { Skeletons() }
            is Load.Failed -> item(span = { GridItemSpan(maxLineSpan) }) { Failed(model, s, { attempt++ }) }
            is Load.Ready -> if (books.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
                when {
                    shelf?.smart == true -> WpStateBlock(WpIcons.sparkles, "Nothing matches yet", "Books that match these rules show here as your library and reading change.",
                        primary = if (shelf.mine && !tv) StateAction("Edit rules", { model.open(Route.Shelf("shelf-edit", shelf.id, shelf.name)) }, WpIcons.penLine) else null)
                    shelf?.mine == false -> WpStateBlock(WpIcons.libraryBig, "Nothing here you can open", "This collection holds books from libraries you can't see.")
                    else -> WpStateBlock(WpIcons.libraryBig, "No books yet", if (tv) "Add books on your phone, tablet or browser." else "Choose Add to collection from a book's menu.")
                }
            }
        }
        items(books, key = { it.id }) { b -> LibraryTile(model, b, g) {} }
        if (cursor != null) item(span = { GridItemSpan(maxLineSpan) }) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
                WpButton("Show more", { scope.launch { runCatching { load(cursor) }.onFailure { model.notice = "Couldn’t load more books. Try again." } } },
                    kind = ButtonKind.SECONDARY)
            }
        }
    }
}

/**
 * Making or changing a collection or smart shelf. A smart shelf's rules count the books they match as they change, at
 * this device's reading speed, so the reader sees what the shelf will hold before saving it.
 */
@Composable
internal fun ShelfEditorPage(model: AppModel, route: Route.Shelf) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    val editing = route.kind == "shelf-edit"
    var draft by remember(route.id) { mutableStateOf<ShelfDraft?>(if (editing) null else ShelfDraft(route.id)) }
    var original by remember(route.id) { mutableStateOf<ShelfDraft?>(draft) }
    var shelves by remember { mutableStateOf<ReaderShelves?>(null) }
    var authors by remember { mutableStateOf<List<Pair<String, String>>>(emptyList()) }
    var series by remember { mutableStateOf<List<Pair<String, String>>>(emptyList()) }
    var loadFailed by remember { mutableStateOf<Load.Failed?>(null) }
    var attempt by remember { mutableIntStateOf(0) }
    var count by remember { mutableStateOf<Int?>(null) }
    var saving by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val wpm = ReadingSpeed.wpm
    LaunchedEffect(route.id, attempt) {
        loadFailed = null
        try {
            shelves = client.shelves()
            if (editing) ShelfDraft.of(client.shelfInfo(route.id)).let { draft = it; original = it }
        } catch (e: Throwable) { loadFailed = failure(e) }
    }
    val smart = draft?.smart == true
    LaunchedEffect(smart) {
        if (!smart) return@LaunchedEffect
        runCatching { client.authors().authors.map { it.id to it.name } }.onSuccess { authors = it }
        runCatching { client.series().series.map { it.id to it.name } }.onSuccess { series = it }
    }
    // The count follows the rules a moment after the reader stops changing them.
    LaunchedEffect(smart) {
        if (!smart) return@LaunchedEffect
        snapshotFlow { draft?.takeIf { it.problem() == null || it.name.isBlank() }?.rules() }.collectLatest { rules ->
            if (rules == null) return@collectLatest
            delay(350)
            count = runCatching { client.previewShelf(rules, wpm).books }.getOrNull()
        }
    }
    val d = draft
    val c = wp.colors
    val margin = wp.sizes.spaceMarginX.dp
    val name = rememberTextFieldState()
    val about = rememberTextFieldState()
    LaunchedEffect(original) { original?.let { name.setTextAndPlaceCursorAtEnd(it.name); about.setTextAndPlaceCursorAtEnd(it.description) } }
    LaunchedEffect(Unit) {
        snapshotFlow { name.text.toString() to about.text.toString() }.collectLatest { (n, a) -> draft = draft?.copy(name = n, description = a) }
    }
    val dirty = d != null && d != original
    val guard = wordperch.ui.kit.rememberDraftGuard(dirty && !saving)
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = margin, end = margin, top = pageTop(), bottom = 40.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        item {
            WpLargeTitle(if (editing) "Edit ${route.name}" else route.name, back = if (editing) route.name else "Library", onBack = { model.back() })
            wordperch.ui.kit.DraftPrompt(guard, "Discard your changes?", "Keep editing") { model.back() }
        }
        when {
            loadFailed != null -> item { Failed(model, loadFailed!!, { attempt++ }) }
            d == null -> item { Skeletons(3) }
            else -> {
                item {
                    Column(Modifier.widthIn(max = 640.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        WpField(name, if (d.smart) "Name, such as Short mysteries" else "Name, such as Summer reading", Modifier.fillMaxWidth(), icon = null)
                        WpField(about, "Description (optional)", Modifier.fillMaxWidth(), icon = null, lines = 3)
                    }
                }
                if (d.smart) {
                    item { RuleChips("Read state", shelfStates, d.states) { draft = d.copy(states = d.states.toggle(it)) } }
                    item { RuleChips("Your rating", shelfRatings, d.ratings) { draft = d.copy(ratings = d.ratings.toggle(it)) } }
                    item { RuleChips("Format", shelfFormats, d.formats) { draft = d.copy(formats = d.formats.toggle(it)) } }
                    item {
                        RuleSection("Added to your library") {
                            for ((days, label) in shelfAdded) WpChip(label, d.addedWithinDays == days, { draft = d.copy(addedWithinDays = days) })
                        }
                    }
                    item { LengthRule(d, wpm) { lo, hi -> draft = draft?.copy(minHours = lo, maxHours = hi) } }
                    item { GenreRule(d) { draft = it } }
                    item { PickRule("Authors", "Find an author", authors, d.authors, d.names) { ids, names -> draft = d.copy(authors = ids, names = d.names + names) } }
                    item { PickRule("Series", "Find a series", series, d.series, d.names) { ids, names -> draft = d.copy(series = ids, names = d.names + names) } }
                    shelves?.libraries?.takeIf { it.size > 1 }?.let { libs ->
                        item { RuleChips("Library", libs.map { it.id to it.name }, d.libraries) { draft = d.copy(libraries = d.libraries.toggle(it)) } }
                    }
                    item {
                        val n = count
                        WpText(when { n == null -> "Counting the books that match…"; n == 1 -> "1 book matches now."; else -> "$n books match now." },
                            16f, c.text1, weight = FontWeight.SemiBold)
                        WpText("Every rule must match. Within a rule, any choice matches. The shelf updates itself as your library and reading change.",
                            13f, c.text3, Modifier.padding(top = 4.dp).widthIn(max = 640.dp))
                    }
                }
                item {
                    RuleSection("Order") {
                        val sorts = if (d.smart) shelfSorts else listOf("manual" to "Your order") + shelfSorts
                        for ((id, label) in sorts) WpChip(label, d.sort == id, { draft = d.copy(sort = id) })
                    }
                }
                item {
                    Column(Modifier.widthIn(max = 640.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        WpSettingsRow("Show on Home", SettingTrailing.Switch(d.home), description = "A row of its books on your Home, after Up next.",
                            onClick = { draft = d.copy(home = !d.home) })
                        if (!d.smart) WpSettingsRow("Share with your household", SettingTrailing.Switch(d.shared),
                            description = "Others in your household can open it, but not change it. Each sees only the books they can open.",
                            onClick = { draft = d.copy(shared = !d.shared) })
                    }
                }
                item {
                    problem?.let { WpText(it, 14f, c.text2, Modifier.padding(bottom = 8.dp)) }
                    WpButton(if (editing) "Save" else if (d.smart) "Make smart shelf" else "Make collection", {
                        val why = d.problem()
                        if (why != null) { problem = why; return@WpButton }
                        saving = true
                        scope.launch {
                            runCatching { if (editing) client.updateShelf(route.id, d.input()) else client.createShelf(d.input()) }
                                .onSuccess { s ->
                                    original = draft
                                    model.back()
                                    if (!editing) model.open(Route.Shelf("shelf", s.id, s.name))
                                }
                                .onFailure { e ->
                                    saving = false
                                    problem = when ((e as? wordperch.client.ApiException)?.code) {
                                        "shelf_limit" -> "You have ${shelves?.maxShelves ?: ReaderShelves.MAX_SHELVES} shelves, the most there can be. Delete one first."
                                        else -> failure(e).message
                                    }
                                }
                        }
                    }, enabled = !saving)
                }
            }
        }
    }
}

private fun <T> Set<T>.toggle(value: T) = if (value in this) this - value else this + value

@Composable
private fun RuleSection(label: String, chips: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(label, 15f, wp.colors.text2, weight = FontWeight.SemiBold)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { chips() }
    }
}

@Composable
private fun RuleChips(label: String, choices: List<Pair<String, String>>, chosen: Set<String>, toggle: (String) -> Unit) =
    RuleSection(label) { for ((id, name) in choices) WpChip(name, id in chosen, { toggle(id) }) }

/** Length in hours, at this device's reading speed. */
@Composable
private fun LengthRule(d: ShelfDraft, wpm: Int, change: (String, String) -> Unit) {
    val shortest = rememberTextFieldState(d.minHours)
    val longest = rememberTextFieldState(d.maxHours)
    LaunchedEffect(Unit) {
        snapshotFlow { shortest.text.toString() to longest.text.toString() }.collectLatest { (lo, hi) -> change(lo, hi) }
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText("Length", 15f, wp.colors.text2, weight = FontWeight.SemiBold)
        Row(Modifier.widthIn(max = 640.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            WpField(shortest, "At least (hours)", Modifier.weight(1f), icon = null, keyboard = androidx.compose.ui.text.input.KeyboardType.Decimal)
            WpField(longest, "At most (hours)", Modifier.weight(1f), icon = null, keyboard = androidx.compose.ui.text.input.KeyboardType.Decimal)
        }
        WpText("At your reading speed of $wpm words a minute. Change it in Settings.", 13f, wp.colors.text3)
    }
}

/** Genres by name: typed, then shown as chips that take them off again. */
@Composable
private fun GenreRule(d: ShelfDraft, change: (ShelfDraft) -> Unit) {
    val typed = rememberTextFieldState()
    fun add() {
        val g = typed.text.toString().trim().trimStart('#').trim()
        if (g.isNotEmpty() && d.genres.none { it.equals(g, ignoreCase = true) }) change(d.copy(genres = d.genres + g))
        typed.setTextAndPlaceCursorAtEnd("")
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText("Genres", 15f, wp.colors.text2, weight = FontWeight.SemiBold)
        Row(Modifier.widthIn(max = 640.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            WpField(typed, "Add a genre, such as Mystery", Modifier.weight(1f), icon = null, onDone = ::add)
            WpButton("Add", ::add, kind = ButtonKind.SECONDARY, enabled = typed.text.isNotBlank(), compact = true)
        }
        if (d.genres.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (g in d.genres) WpChip("$g  ×", true, { change(d.copy(genres = d.genres - g)) })
        }
    }
}

/** Authors or series, found by name among the reader's own: chosen ones first, then a few that match what's typed. */
@Composable
private fun PickRule(label: String, hint: String, all: List<Pair<String, String>>, chosen: List<String>, names: Map<String, String>,
                     change: (List<String>, Map<String, String>) -> Unit) {
    val typed = rememberTextFieldState()
    val known = all.toMap()
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(label, 15f, wp.colors.text2, weight = FontWeight.SemiBold)
        WpField(typed, hint, Modifier.widthIn(max = 640.dp).fillMaxWidth())
        val query = typed.text.toString().trim().lowercase()
        val matches = if (query.isEmpty()) emptyList() else all.filter { it.first !in chosen && query in it.second.lowercase() }.take(8)
        if (chosen.isNotEmpty() || matches.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (id in chosen) WpChip((known[id] ?: names[id] ?: "Unknown") + "  ×", true, { change(chosen - id, emptyMap()) })
            for ((id, name) in matches) WpChip(name, false, { change(chosen + id, mapOf(id to name)); typed.setTextAndPlaceCursorAtEnd("") })
        }
    }
}

/** A collection's books in the reader's order: move one up or down, or take it out. */
@Composable
internal fun ArrangeShelfPage(model: AppModel, route: Route.Shelf) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    val c = wp.colors
    var books by remember(route.id) { mutableStateOf<List<ShelfBook>?>(null) }
    var failed by remember { mutableStateOf<Load.Failed?>(null) }
    var attempt by remember { mutableIntStateOf(0) }
    LaunchedEffect(route.id, attempt) {
        failed = null
        try {
            val all = ArrayList<ShelfBook>()
            var next: String? = null
            do {
                val page = client.shelf(next, sort = "shelf", shelf = route.id)
                all += page.books
                next = page.nextCursor
            } while (next != null && all.size < ReaderShelves.MAX_BOOKS)
            books = all
        } catch (e: Throwable) { failed = failure(e) }
    }
    fun save(next: List<ShelfBook>) {
        val before = books
        books = next
        scope.launch {
            runCatching { client.orderShelfBooks(route.id, next.map { it.id }) }
                .onFailure { books = before; model.notice = "Couldn't change the order. ${failure(it).message}" }
        }
    }
    val margin = wp.sizes.spaceMarginX.dp
    val list = books
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = margin, end = margin, top = pageTop(), bottom = 32.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            WpLargeTitle("Arrange", back = route.name, onBack = { model.back() })
            WpText("The order ${route.name} shows on every device.", 14f, c.text3, Modifier.padding(top = 6.dp, bottom = 12.dp))
        }
        when {
            failed != null -> item { Failed(model, failed!!, { attempt++ }) }
            list == null -> item { Skeletons(3) }
            else -> items(list.size, key = { list[it].id }) { i ->
                val b = list[i]
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusRow.dp)).background(c.raised).padding(10.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpText("${i + 1}", 15f, c.text3, Modifier.width(26.dp))
                    WpCover(b.title, dimensions = DpSize(40.dp, 60.dp), radius = 4.dp, onClick = { model.open(Route.Book(b.id, b.title)) }) { CoverArt(model, b.id) }
                    Column(Modifier.weight(1f)) {
                        WpText(b.title, 16f, c.text1, weight = FontWeight.Medium, maxLines = 1)
                        b.author?.let { WpText(it, 13f, c.text3, maxLines = 1) }
                    }
                    WpIconButton(WpIcons.chevronDown, "Move ${b.title} up", {
                        if (i > 0) save(list.toMutableList().apply { add(i - 1, removeAt(i)) })
                    }, Modifier.graphicsLayer { rotationZ = 180f })
                    WpIconButton(WpIcons.chevronDown, "Move ${b.title} down", {
                        if (i < list.size - 1) save(list.toMutableList().apply { add(i + 1, removeAt(i)) })
                    })
                    WpIconButton(WpIcons.x, "Take ${b.title} out of ${route.name}", {
                        scope.launch {
                            runCatching { client.changeShelfBooks(route.id, remove = listOf(b.id)) }
                                .onSuccess { books = list.filter { it.id != b.id } }
                                .onFailure { model.notice = failure(it).message }
                        }
                    })
                }
            }
        }
    }
}

/** The reader's own shelves in their order, which Library and Home follow: move one up or down. */
@Composable
internal fun ArrangeShelvesPage(model: AppModel) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    val c = wp.colors
    var shelves by remember { mutableStateOf<List<ReaderShelf>?>(null) }
    var failed by remember { mutableStateOf<Load.Failed?>(null) }
    var attempt by remember { mutableIntStateOf(0) }
    LaunchedEffect(attempt) {
        failed = null
        runCatching { client.shelves().mine }.onSuccess { shelves = it }.onFailure { failed = failure(it) }
    }
    fun save(next: List<ReaderShelf>) {
        val before = shelves
        shelves = next
        scope.launch {
            runCatching { client.orderShelves(next.map { it.id }) }
                .onFailure { shelves = before; model.notice = "Couldn't change the order. ${failure(it).message}" }
        }
    }
    val margin = wp.sizes.spaceMarginX.dp
    val list = shelves
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = margin, end = margin, top = pageTop(), bottom = 32.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            WpLargeTitle("Arrange shelves", back = "Library", onBack = { model.back() })
            WpText("Library lists your shelves in this order, and Home shows the ones you put there in it too.", 14f, c.text3,
                Modifier.padding(top = 6.dp, bottom = 12.dp))
        }
        when {
            failed != null -> item { Failed(model, failed!!, { attempt++ }) }
            list == null -> item { Skeletons(3) }
            else -> items(list.size, key = { list[it].id }) { i ->
                val s = list[i]
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusRow.dp)).background(c.raised).padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpText("${i + 1}", 15f, c.text3, Modifier.width(26.dp))
                    Column(Modifier.weight(1f)) {
                        WpText(s.name, 16f, c.text1, weight = FontWeight.Medium, maxLines = 1)
                        WpText(listOfNotNull(if (s.smart) "Smart shelf" else "Collection", "On Home".takeIf { s.home }).joinToString(" · "), 13f, c.text3, maxLines = 1)
                    }
                    WpIconButton(WpIcons.chevronDown, "Move ${s.name} up", {
                        if (i > 0) save(list.toMutableList().apply { add(i - 1, removeAt(i)) })
                    }, Modifier.graphicsLayer { rotationZ = 180f })
                    WpIconButton(WpIcons.chevronDown, "Move ${s.name} down", {
                        if (i < list.size - 1) save(list.toMutableList().apply { add(i + 1, removeAt(i)) })
                    })
                }
            }
        }
    }
}

/** The reader's collections for a book's menu: each says whether it holds the book, and a name starts a new one. */
@Composable
internal fun CollectionsMenu(model: AppModel, bookId: String, note: (String?) -> Unit, row: @Composable (icon: wordperch.ui.kit.WpIcon, label: String, first: Boolean, go: () -> Unit) -> Unit) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    val tv = wp.isTv
    var shelves by remember(bookId) { mutableStateOf<List<ReaderShelf>?>(null) }
    LaunchedEffect(bookId) {
        runCatching { client.shelves(book = bookId).mine.filter { !it.smart } }.onSuccess { shelves = it }.onFailure { note(failure(it).message) }
    }
    WpText("Collections are yours, in the order you choose, on every device.", if (tv) 22f else 13f, wp.colors.text3, Modifier.fillMaxWidth())
    val all = shelves
    if (all == null) WpText("…", 16f, wp.colors.text3)
    else Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        all.forEachIndexed { i, s ->
            val has = s.holds == true
            row(if (has) WpIcons.check else WpIcons.libraryBig, s.name + if (s.shared) " (shared)" else "", i == 0) {
                scope.launch {
                    runCatching { if (has) client.changeShelfBooks(s.id, remove = listOf(bookId)) else client.changeShelfBooks(s.id, add = listOf(bookId)) }
                        .onSuccess { changed -> shelves = all.map { if (it.id == s.id) changed.copy(holds = !has) else it }; note(if (has) "Taken out of ${s.name}." else "Added to ${s.name}.") }
                        .onFailure { e -> note(if ((e as? wordperch.client.ApiException)?.code == "shelf_full") "${s.name} is full." else failure(e).message) }
                }
            }
        }
        if (all.isEmpty()) WpText("You have no collections yet. Name one to start it.", 15f, wp.colors.text2)
    }
    val name = rememberTextFieldState()
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        WpField(name, "New collection", Modifier.weight(1f), icon = null)
        WpButton("Add", {
            val t = name.text.toString().trim()
            scope.launch {
                runCatching { client.createShelf(ShelfInput(name = t)).also { client.changeShelfBooks(it.id, add = listOf(bookId)) } }
                    .onSuccess { made -> shelves = all.orEmpty() + made.copy(books = 1, holds = true); note("Added to $t."); name.setTextAndPlaceCursorAtEnd("") }
                    .onFailure { note(failure(it).message) }
            }
        }, enabled = name.text.isNotBlank() && name.text.length <= 80, compact = true)
    }
}

/** One of the reader's shelves as a Home row: its name and its first books. */
internal data class HomeShelfRow(val id: String, val name: String, val books: List<DisplayBook>)

/** A shelf's book as Home's rows draw it. */
internal fun ShelfBook.display() = DisplayBook(id = id, title = title, library = library, author = author, progressPercent = progressPercent, coverPath = "")

/** The shelves the reader put on Home, in their order, each with its first books; none until they load. */
@Composable
internal fun rememberHomeShelves(model: AppModel): List<HomeShelfRow> {
    val client = model.client ?: return emptyList()
    val tv = model.isTv
    var rows by remember(client) { mutableStateOf(model.homeShelves) }
    val wpm = ReadingSpeed.wpm
    LaunchedEffect(client, wpm) {
        val shelves = runCatching { client.shelves(display = tv).mine.filter { it.home }.take(8) }.getOrNull() ?: return@LaunchedEffect
        rows = shelves.mapNotNull { s ->
            val page = runCatching {
                if (tv) client.displayShelf(sort = "shelf", shelf = s.id, wpm = wpm) else client.shelf(sort = "shelf", shelf = s.id, wpm = wpm)
            }.getOrNull() ?: return@mapNotNull null
            HomeShelfRow(s.id, s.name, page.books.take(20).map { it.display() })
        }
        model.homeShelves = rows
    }
    return rows
}
