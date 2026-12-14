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
import androidx.compose.runtime.produceState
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
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.LocalUiLocale
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.plural
import wordperch.ui.screens.resources.common_discard_changes
import wordperch.ui.screens.resources.common_keep_editing
import wordperch.ui.screens.resources.common_save
import wordperch.ui.screens.resources.library_authors
import wordperch.ui.screens.resources.library_book_count
import wordperch.ui.screens.resources.library_book_fact_genres
import wordperch.ui.screens.resources.library_filter_finished
import wordperch.ui.screens.resources.library_filter_reading
import wordperch.ui.screens.resources.library_filter_unread
import wordperch.ui.screens.resources.library_finished_liked
import wordperch.ui.screens.resources.library_finished_loved
import wordperch.ui.screens.resources.library_finished_not_for_me
import wordperch.ui.screens.resources.library_home_edit
import wordperch.ui.screens.resources.library_library
import wordperch.ui.screens.resources.library_load_more_failed
import wordperch.ui.screens.resources.library_menu_add
import wordperch.ui.screens.resources.library_menu_list_added
import wordperch.ui.screens.resources.library_menu_list_shared
import wordperch.ui.screens.resources.library_menu_show_home
import wordperch.ui.screens.resources.library_no_books
import wordperch.ui.screens.resources.library_recently_added
import wordperch.ui.screens.resources.library_series
import wordperch.ui.screens.resources.library_shelf_add_genre
import wordperch.ui.screens.resources.library_shelf_added_any
import wordperch.ui.screens.resources.library_shelf_added_month
import wordperch.ui.screens.resources.library_shelf_added_three_months
import wordperch.ui.screens.resources.library_shelf_added_week
import wordperch.ui.screens.resources.library_shelf_added_year
import wordperch.ui.screens.resources.library_shelf_arrange
import wordperch.ui.screens.resources.library_shelf_arrange_note
import wordperch.ui.screens.resources.library_shelf_arrange_shelves
import wordperch.ui.screens.resources.library_shelf_arrange_shelves_note
import wordperch.ui.screens.resources.library_shelf_collection
import wordperch.ui.screens.resources.library_shelf_collections_note
import wordperch.ui.screens.resources.library_shelf_counting
import wordperch.ui.screens.resources.library_shelf_delete
import wordperch.ui.screens.resources.library_shelf_delete_collection
import wordperch.ui.screens.resources.library_shelf_delete_smart
import wordperch.ui.screens.resources.library_shelf_deleted
import wordperch.ui.screens.resources.library_shelf_description
import wordperch.ui.screens.resources.library_shelf_edit_rules
import wordperch.ui.screens.resources.library_shelf_edit_title
import wordperch.ui.screens.resources.library_shelf_empty_note
import wordperch.ui.screens.resources.library_shelf_empty_tv
import wordperch.ui.screens.resources.library_shelf_every_book
import wordperch.ui.screens.resources.library_shelf_find_author
import wordperch.ui.screens.resources.library_shelf_find_series
import wordperch.ui.screens.resources.library_shelf_format_comics
import wordperch.ui.screens.resources.library_shelf_format_epub
import wordperch.ui.screens.resources.library_shelf_format_pdf
import wordperch.ui.screens.resources.library_shelf_full
import wordperch.ui.screens.resources.library_shelf_home_note
import wordperch.ui.screens.resources.library_shelf_hours_least
import wordperch.ui.screens.resources.library_shelf_hours_most
import wordperch.ui.screens.resources.library_shelf_keep
import wordperch.ui.screens.resources.library_shelf_limit
import wordperch.ui.screens.resources.library_shelf_make_collection
import wordperch.ui.screens.resources.library_shelf_make_smart
import wordperch.ui.screens.resources.library_shelf_matching
import wordperch.ui.screens.resources.library_shelf_name_collection
import wordperch.ui.screens.resources.library_shelf_name_smart
import wordperch.ui.screens.resources.library_shelf_new_collection
import wordperch.ui.screens.resources.library_shelf_new_smart
import wordperch.ui.screens.resources.library_shelf_no_collections
import wordperch.ui.screens.resources.library_shelf_no_match
import wordperch.ui.screens.resources.library_shelf_no_match_note
import wordperch.ui.screens.resources.library_shelf_none
import wordperch.ui.screens.resources.library_shelf_none_note
import wordperch.ui.screens.resources.library_shelf_none_to_open
import wordperch.ui.screens.resources.library_shelf_none_to_open_note
import wordperch.ui.screens.resources.library_shelf_none_tv
import wordperch.ui.screens.resources.library_shelf_not_rated
import wordperch.ui.screens.resources.library_shelf_on_home
import wordperch.ui.screens.resources.library_shelf_order
import wordperch.ui.screens.resources.library_shelf_problem_description
import wordperch.ui.screens.resources.library_shelf_problem_hours
import wordperch.ui.screens.resources.library_shelf_problem_hours_order
import wordperch.ui.screens.resources.library_shelf_problem_name
import wordperch.ui.screens.resources.library_shelf_problem_name_long
import wordperch.ui.screens.resources.library_shelf_problem_too_many
import wordperch.ui.screens.resources.library_shelf_reading_speed
import wordperch.ui.screens.resources.library_shelf_rule_added
import wordperch.ui.screens.resources.library_shelf_rule_added_days
import wordperch.ui.screens.resources.library_shelf_rule_authors
import wordperch.ui.screens.resources.library_shelf_rule_format
import wordperch.ui.screens.resources.library_shelf_rule_hours_between
import wordperch.ui.screens.resources.library_shelf_rule_hours_over
import wordperch.ui.screens.resources.library_shelf_rule_hours_under
import wordperch.ui.screens.resources.library_shelf_rule_length
import wordperch.ui.screens.resources.library_shelf_rule_or
import wordperch.ui.screens.resources.library_shelf_rule_rating
import wordperch.ui.screens.resources.library_shelf_rule_series
import wordperch.ui.screens.resources.library_shelf_rule_state
import wordperch.ui.screens.resources.library_shelf_rules_note
import wordperch.ui.screens.resources.library_shelf_share
import wordperch.ui.screens.resources.library_shelf_share_note
import wordperch.ui.screens.resources.library_shelf_shared_by
import wordperch.ui.screens.resources.library_shelf_shared_household
import wordperch.ui.screens.resources.library_shelf_shared_with_you
import wordperch.ui.screens.resources.library_shelf_smart
import wordperch.ui.screens.resources.library_shelf_smart_meta
import wordperch.ui.screens.resources.library_shelf_sort_manual
import wordperch.ui.screens.resources.library_shelf_take_out
import wordperch.ui.screens.resources.library_shelf_taken_out
import wordperch.ui.screens.resources.library_shelf_unknown
import wordperch.ui.screens.resources.library_show_more
import wordperch.ui.screens.resources.library_sort_author
import wordperch.ui.screens.resources.library_sort_title
import wordperch.ui.screens.resources.library_up_next_failed_order
import wordperch.ui.screens.resources.library_up_next_move_down
import wordperch.ui.screens.resources.library_up_next_move_up

/*
 * Collections and smart shelves (#135). A collection is the reader's own books in their own order, which they may share
 * with the household to read. A smart shelf is saved rules, read again each time it's opened. A TV shows both and
 * changes neither: they're made and changed on the reader's phone, tablet or browser.
 */

/** The read states, ratings, formats and "added within" choices a smart shelf offers, as the editor names them. */
internal val shelfStates = listOf("unread" to Res.string.library_filter_unread, "reading" to Res.string.library_filter_reading,
    "finished" to Res.string.library_filter_finished)
internal val shelfRatings = listOf("loved" to Res.string.library_finished_loved, "liked" to Res.string.library_finished_liked,
    "not" to Res.string.library_finished_not_for_me, "unrated" to Res.string.library_shelf_not_rated)
internal val shelfFormats = listOf("epub" to Res.string.library_shelf_format_epub, "pdf" to Res.string.library_shelf_format_pdf,
    "comic" to Res.string.library_shelf_format_comics)
internal val shelfAdded = listOf(null to Res.string.library_shelf_added_any, 7 to Res.string.library_shelf_added_week,
    30 to Res.string.library_shelf_added_month, 90 to Res.string.library_shelf_added_three_months, 365 to Res.string.library_shelf_added_year)
internal val shelfSorts = listOf("added" to Res.string.library_recently_added, "title" to Res.string.library_sort_title,
    "author" to Res.string.library_sort_author)

/** A list of choices with their names in the interface's language. */
@Composable
private fun <T> List<Pair<T, StringResource>>.named(): List<Pair<T, String>> = map { it.first to stringResource(it.second) }

/**
 * Text a suspend function words, such as one that counts with plural(), shown once it's ready. It's ready within a
 * frame: every string is already loaded.
 */
@Composable
private fun worded(vararg keys: Any?, words: suspend () -> String): String {
    val locale = LocalUiLocale.current
    return produceState("", locale, *keys) { value = words() }.value
}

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
        name.isBlank() -> tr(Res.string.library_shelf_problem_name)
        name.trim().length > 80 -> tr(Res.string.library_shelf_problem_name_long)
        description.length > 500 -> tr(Res.string.library_shelf_problem_description)
        !hoursValid(minHours) || !hoursValid(maxHours) -> tr(Res.string.library_shelf_problem_hours)
        hoursOf(minHours) != null && hoursOf(maxHours) != null && hoursOf(minHours)!! > hoursOf(maxHours)!! -> tr(Res.string.library_shelf_problem_hours_order)
        listOf(authors, series, genres).any { it.size > ShelfRules.MAX_VALUES } -> tr(Res.string.library_shelf_problem_too_many, ShelfRules.MAX_VALUES)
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

/**
 * A smart shelf's rules in a line, for its row and page: "Mystery · Not started · Under 4 hours". Suspends while it
 * picks each count's plural form.
 */
internal suspend fun rulesSummary(rules: ShelfRules, libraries: List<ShelfLibrary> = emptyList()): String {
    fun either(values: List<String>) = values.reduceOrNull { a, b -> tr(Res.string.library_shelf_rule_or, a, b) }
    fun names(values: List<String>, all: List<Pair<String, StringResource>>) = either(all.filter { it.first in values }.map { tr(it.second) })
    val hours = when {
        rules.minHours != null && rules.maxHours != null ->
            tr(Res.string.library_shelf_rule_hours_between, hoursText(rules.minHours), hoursText(rules.maxHours))
        rules.maxHours != null -> tr(Res.string.library_shelf_rule_hours_under, hoursText(rules.maxHours))
        rules.minHours != null -> tr(Res.string.library_shelf_rule_hours_over, hoursText(rules.minHours))
        else -> null
    }
    val parts = listOfNotNull(
        either(rules.genres),
        rules.authors.takeIf { it.isNotEmpty() }?.let { plural(Res.plurals.library_shelf_rule_authors, it.size, it.size) },
        rules.series.takeIf { it.isNotEmpty() }?.let { plural(Res.plurals.library_shelf_rule_series, it.size, it.size) },
        names(rules.formats, shelfFormats),
        names(rules.states, shelfStates),
        names(rules.ratings, shelfRatings),
        shelfAdded.firstOrNull { it.first != null && it.first == rules.addedWithinDays }?.second?.let { tr(it) }
            ?: rules.addedWithinDays?.let { plural(Res.plurals.library_shelf_rule_added_days, it, it) },
        hours,
        either(libraries.filter { it.id in rules.libraries }.map { it.name }),
    )
    return parts.joinToString(" · ").ifEmpty { tr(Res.string.library_shelf_every_book) }
}

/** What a shelf's row says under its name. Suspends while it picks each count's plural form. */
internal suspend fun shelfMeta(shelf: ReaderShelf, libraries: List<ShelfLibrary> = emptyList()): String = when {
    shelf.smart -> tr(Res.string.library_shelf_smart_meta, rulesSummary(shelf.rules ?: ShelfRules(), libraries))
    else -> listOfNotNull(
        shelf.books?.let { plural(Res.plurals.library_book_count, it, it) },
        shelf.owner?.let { tr(Res.string.library_shelf_shared_by, it) } ?: tr(Res.string.library_shelf_shared_household).takeIf { shelf.shared },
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
            val collection = stringResource(Res.string.library_shelf_new_collection)
            val smart = stringResource(Res.string.library_shelf_new_smart)
            val arrange = stringResource(Res.string.library_shelf_arrange_shelves)
            WpButton(collection, { model.open(Route.Shelf("shelf-new", ReaderShelf.COLLECTION, collection)) }, icon = WpIcons.plus, compact = true)
            WpButton(smart, { model.open(Route.Shelf("shelf-new", ReaderShelf.SMART, smart)) },
                kind = ButtonKind.SECONDARY, icon = WpIcons.sparkles, compact = true)
            // Their order is Library's and Home's.
            if (shelves.mine.size > 1) WpButton(stringResource(Res.string.library_shelf_arrange), { model.open(Route.Shelf("shelves-arrange", "", arrange)) },
                kind = ButtonKind.DIMMED, icon = WpIcons.gripVertical, compact = true)
        }
    }
    if (shelves.mine.isEmpty() && shelves.shared.isEmpty()) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            WpStateBlock(WpIcons.libraryBig, stringResource(Res.string.library_shelf_none),
                if (tv) stringResource(Res.string.library_shelf_none_tv)
                else stringResource(Res.string.library_shelf_none_note))
        }
        return
    }
    items(shelves.mine, key = { "shelf-${it.id}" }, span = { GridItemSpan(maxLineSpan) }) { s ->
        WpListRow(s.name, worded(s, shelves.libraries) { shelfMeta(s, shelves.libraries) }, { model.open(Route.Shelf("shelf", s.id, s.name)) }, Modifier.fillMaxWidth())
    }
    if (shelves.shared.isNotEmpty()) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            WpText(stringResource(Res.string.library_shelf_shared_with_you), if (tv) 26f else 15f, wp.colors.text2, Modifier.padding(top = if (tv) 24.dp else 14.dp), weight = FontWeight.SemiBold)
        }
        items(shelves.shared, key = { "shared-${it.id}" }, span = { GridItemSpan(maxLineSpan) }) { s ->
            WpListRow(s.name, worded(s, shelves.libraries) { shelfMeta(s, shelves.libraries) }, { model.open(Route.Shelf("shelf", s.id, s.name)) }, Modifier.fillMaxWidth())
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
        WpLargeTitle(shelf?.name ?: route.name, back = stringResource(Res.string.library_library), onBack = { model.back() })
        shelf?.let { s ->
            val rules = worded(s.rules) { rulesSummary(s.rules ?: ShelfRules()) }
            val line = listOfNotNull(
                total?.let { pluralStringResource(Res.plurals.library_book_count, it, number(it)) },
                if (s.smart) rules else s.owner?.let { stringResource(Res.string.library_shelf_shared_by, it) }
                    ?: stringResource(Res.string.library_shelf_shared_household).takeIf { s.shared },
            ).joinToString(" · ")
            WpText(line, if (tv) 22f else 14f, wp.colors.text3, Modifier.padding(top = 6.dp))
            s.description?.let { WpText(it, if (tv) 22f else 15f, wp.colors.text2, Modifier.padding(top = 4.dp).widthIn(max = 760.dp)) }
            if (s.mine && !tv) Row(Modifier.padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpButton(stringResource(Res.string.library_home_edit), { model.open(Route.Shelf("shelf-edit", s.id, s.name)) }, kind = ButtonKind.SECONDARY, icon = WpIcons.penLine, compact = true)
                if (!s.smart && (s.books ?: 0) > 1) WpButton(stringResource(Res.string.library_shelf_arrange), { model.open(Route.Shelf("shelf-arrange", s.id, s.name)) },
                    kind = ButtonKind.SECONDARY, icon = WpIcons.gripVertical, compact = true)
                WpButton(stringResource(Res.string.library_shelf_delete), { confirmDelete = true }, kind = ButtonKind.DIMMED, icon = WpIcons.trash2, compact = true)
            }
            if (confirmDelete) Column(Modifier.padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WpText(if (s.smart) stringResource(Res.string.library_shelf_delete_smart) else stringResource(Res.string.library_shelf_delete_collection),
                    15f, wp.colors.text1)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(stringResource(Res.string.library_shelf_keep), { confirmDelete = false }, kind = ButtonKind.SECONDARY, compact = true)
                    WpButton(stringResource(Res.string.library_shelf_delete), {
                        scope.launch {
                            runCatching { client.removeShelf(s.id) }
                                .onSuccess { model.notice = tr(Res.string.library_shelf_deleted, s.name); model.back() }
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
                    shelf?.smart == true -> WpStateBlock(WpIcons.sparkles, stringResource(Res.string.library_shelf_no_match), stringResource(Res.string.library_shelf_no_match_note),
                        primary = if (shelf.mine && !tv) StateAction(stringResource(Res.string.library_shelf_edit_rules), { model.open(Route.Shelf("shelf-edit", shelf.id, shelf.name)) }, WpIcons.penLine) else null)
                    shelf?.mine == false -> WpStateBlock(WpIcons.libraryBig, stringResource(Res.string.library_shelf_none_to_open), stringResource(Res.string.library_shelf_none_to_open_note))
                    else -> WpStateBlock(WpIcons.libraryBig, stringResource(Res.string.library_no_books),
                        if (tv) stringResource(Res.string.library_shelf_empty_tv) else stringResource(Res.string.library_shelf_empty_note))
                }
            }
        }
        items(books, key = { it.id }) { b -> LibraryTile(model, b, g) {} }
        if (cursor != null) item(span = { GridItemSpan(maxLineSpan) }) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center) {
                WpButton(stringResource(Res.string.library_show_more), { scope.launch { runCatching { load(cursor) }.onFailure { model.notice = tr(Res.string.library_load_more_failed) } } },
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
            WpLargeTitle(if (editing) stringResource(Res.string.library_shelf_edit_title, route.name) else route.name,
                back = if (editing) route.name else stringResource(Res.string.library_library), onBack = { model.back() })
            wordperch.ui.kit.DraftPrompt(guard, stringResource(Res.string.common_discard_changes), stringResource(Res.string.common_keep_editing)) { model.back() }
        }
        when {
            loadFailed != null -> item { Failed(model, loadFailed!!, { attempt++ }) }
            d == null -> item { Skeletons(3) }
            else -> {
                item {
                    Column(Modifier.widthIn(max = 640.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        WpField(name, if (d.smart) stringResource(Res.string.library_shelf_name_smart) else stringResource(Res.string.library_shelf_name_collection),
                            Modifier.fillMaxWidth(), icon = null)
                        WpField(about, stringResource(Res.string.library_shelf_description), Modifier.fillMaxWidth(), icon = null, lines = 3)
                    }
                }
                if (d.smart) {
                    item { RuleChips(stringResource(Res.string.library_shelf_rule_state), shelfStates.named(), d.states) { draft = d.copy(states = d.states.toggle(it)) } }
                    item { RuleChips(stringResource(Res.string.library_shelf_rule_rating), shelfRatings.named(), d.ratings) { draft = d.copy(ratings = d.ratings.toggle(it)) } }
                    item { RuleChips(stringResource(Res.string.library_shelf_rule_format), shelfFormats.named(), d.formats) { draft = d.copy(formats = d.formats.toggle(it)) } }
                    item {
                        RuleSection(stringResource(Res.string.library_shelf_rule_added)) {
                            for ((days, label) in shelfAdded.named()) WpChip(label, d.addedWithinDays == days, { draft = d.copy(addedWithinDays = days) })
                        }
                    }
                    item { LengthRule(d, wpm) { lo, hi -> draft = draft?.copy(minHours = lo, maxHours = hi) } }
                    item { GenreRule(d) { draft = it } }
                    item { PickRule(stringResource(Res.string.library_authors), stringResource(Res.string.library_shelf_find_author), authors, d.authors, d.names) { ids, names -> draft = d.copy(authors = ids, names = d.names + names) } }
                    item { PickRule(stringResource(Res.string.library_series), stringResource(Res.string.library_shelf_find_series), series, d.series, d.names) { ids, names -> draft = d.copy(series = ids, names = d.names + names) } }
                    shelves?.libraries?.takeIf { it.size > 1 }?.let { libs ->
                        item { RuleChips(stringResource(Res.string.library_library), libs.map { it.id to it.name }, d.libraries) { draft = d.copy(libraries = d.libraries.toggle(it)) } }
                    }
                    item {
                        val n = count
                        WpText(if (n == null) stringResource(Res.string.library_shelf_counting) else pluralStringResource(Res.plurals.library_shelf_matching, n, number(n)),
                            16f, c.text1, weight = FontWeight.SemiBold)
                        WpText(stringResource(Res.string.library_shelf_rules_note),
                            13f, c.text3, Modifier.padding(top = 4.dp).widthIn(max = 640.dp))
                    }
                }
                item {
                    RuleSection(stringResource(Res.string.library_shelf_order)) {
                        val sorts = if (d.smart) shelfSorts else listOf("manual" to Res.string.library_shelf_sort_manual) + shelfSorts
                        for ((id, label) in sorts.named()) WpChip(label, d.sort == id, { draft = d.copy(sort = id) })
                    }
                }
                item {
                    Column(Modifier.widthIn(max = 640.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        WpSettingsRow(stringResource(Res.string.library_menu_show_home), SettingTrailing.Switch(d.home), description = stringResource(Res.string.library_shelf_home_note),
                            onClick = { draft = d.copy(home = !d.home) })
                        if (!d.smart) WpSettingsRow(stringResource(Res.string.library_shelf_share), SettingTrailing.Switch(d.shared),
                            description = stringResource(Res.string.library_shelf_share_note),
                            onClick = { draft = d.copy(shared = !d.shared) })
                    }
                }
                item {
                    problem?.let { WpText(it, 14f, c.text2, Modifier.padding(bottom = 8.dp)) }
                    WpButton(if (editing) stringResource(Res.string.common_save) else if (d.smart) stringResource(Res.string.library_shelf_make_smart)
                        else stringResource(Res.string.library_shelf_make_collection), {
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
                                        "shelf_limit" -> (shelves?.maxShelves ?: ReaderShelves.MAX_SHELVES).let { plural(Res.plurals.library_shelf_limit, it, it) }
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
        WpText(stringResource(Res.string.library_shelf_rule_length), 15f, wp.colors.text2, weight = FontWeight.SemiBold)
        Row(Modifier.widthIn(max = 640.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            WpField(shortest, stringResource(Res.string.library_shelf_hours_least), Modifier.weight(1f), icon = null, keyboard = androidx.compose.ui.text.input.KeyboardType.Decimal)
            WpField(longest, stringResource(Res.string.library_shelf_hours_most), Modifier.weight(1f), icon = null, keyboard = androidx.compose.ui.text.input.KeyboardType.Decimal)
        }
        WpText(pluralStringResource(Res.plurals.library_shelf_reading_speed, wpm, number(wpm)), 13f, wp.colors.text3)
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
        WpText(stringResource(Res.string.library_book_fact_genres), 15f, wp.colors.text2, weight = FontWeight.SemiBold)
        Row(Modifier.widthIn(max = 640.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            WpField(typed, stringResource(Res.string.library_shelf_add_genre), Modifier.weight(1f), icon = null, onDone = ::add)
            WpButton(stringResource(Res.string.library_menu_add), ::add, kind = ButtonKind.SECONDARY, enabled = typed.text.isNotBlank(), compact = true)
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
            val unknown = stringResource(Res.string.library_shelf_unknown)
            for (id in chosen) WpChip((known[id] ?: names[id] ?: unknown) + "  ×", true, { change(chosen - id, emptyMap()) })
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
                .onFailure { books = before; model.notice = tr(Res.string.library_up_next_failed_order, failure(it).message) }
        }
    }
    val margin = wp.sizes.spaceMarginX.dp
    val list = books
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = margin, end = margin, top = pageTop(), bottom = 32.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            WpLargeTitle(stringResource(Res.string.library_shelf_arrange), back = route.name, onBack = { model.back() })
            WpText(stringResource(Res.string.library_shelf_arrange_note, route.name), 14f, c.text3, Modifier.padding(top = 6.dp, bottom = 12.dp))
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
                    WpIconButton(WpIcons.chevronDown, stringResource(Res.string.library_up_next_move_up, b.title), {
                        if (i > 0) save(list.toMutableList().apply { add(i - 1, removeAt(i)) })
                    }, Modifier.graphicsLayer { rotationZ = 180f })
                    WpIconButton(WpIcons.chevronDown, stringResource(Res.string.library_up_next_move_down, b.title), {
                        if (i < list.size - 1) save(list.toMutableList().apply { add(i + 1, removeAt(i)) })
                    })
                    WpIconButton(WpIcons.x, stringResource(Res.string.library_shelf_take_out, b.title, route.name), {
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
                .onFailure { shelves = before; model.notice = tr(Res.string.library_up_next_failed_order, failure(it).message) }
        }
    }
    val margin = wp.sizes.spaceMarginX.dp
    val list = shelves
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = margin, end = margin, top = pageTop(), bottom = 32.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            WpLargeTitle(stringResource(Res.string.library_shelf_arrange_shelves), back = stringResource(Res.string.library_library), onBack = { model.back() })
            WpText(stringResource(Res.string.library_shelf_arrange_shelves_note), 14f, c.text3,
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
                        WpText(listOfNotNull(stringResource(if (s.smart) Res.string.library_shelf_smart else Res.string.library_shelf_collection),
                            stringResource(Res.string.library_shelf_on_home).takeIf { s.home }).joinToString(" · "), 13f, c.text3, maxLines = 1)
                    }
                    WpIconButton(WpIcons.chevronDown, stringResource(Res.string.library_up_next_move_up, s.name), {
                        if (i > 0) save(list.toMutableList().apply { add(i - 1, removeAt(i)) })
                    }, Modifier.graphicsLayer { rotationZ = 180f })
                    WpIconButton(WpIcons.chevronDown, stringResource(Res.string.library_up_next_move_down, s.name), {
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
    WpText(stringResource(Res.string.library_shelf_collections_note), if (tv) 22f else 13f, wp.colors.text3, Modifier.fillMaxWidth())
    val all = shelves
    if (all == null) WpText("…", 16f, wp.colors.text3)
    else Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        all.forEachIndexed { i, s ->
            val has = s.holds == true
            row(if (has) WpIcons.check else WpIcons.libraryBig, if (s.shared) stringResource(Res.string.library_menu_list_shared, s.name) else s.name, i == 0) {
                scope.launch {
                    runCatching { if (has) client.changeShelfBooks(s.id, remove = listOf(bookId)) else client.changeShelfBooks(s.id, add = listOf(bookId)) }
                        .onSuccess { changed -> shelves = all.map { if (it.id == s.id) changed.copy(holds = !has) else it }; note(if (has) tr(Res.string.library_shelf_taken_out, s.name) else tr(Res.string.library_menu_list_added, s.name)) }
                        .onFailure { e -> note(if ((e as? wordperch.client.ApiException)?.code == "shelf_full") tr(Res.string.library_shelf_full, s.name) else failure(e).message) }
                }
            }
        }
        if (all.isEmpty()) WpText(stringResource(Res.string.library_shelf_no_collections), 15f, wp.colors.text2)
    }
    val name = rememberTextFieldState()
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        WpField(name, stringResource(Res.string.library_shelf_new_collection), Modifier.weight(1f), icon = null)
        WpButton(stringResource(Res.string.library_menu_add), {
            val t = name.text.toString().trim()
            scope.launch {
                runCatching { client.createShelf(ShelfInput(name = t)).also { client.changeShelfBooks(it.id, add = listOf(bookId)) } }
                    .onSuccess { made -> shelves = all.orEmpty() + made.copy(books = 1, holds = true); note(tr(Res.string.library_menu_list_added, t)); name.setTextAndPlaceCursorAtEnd("") }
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
