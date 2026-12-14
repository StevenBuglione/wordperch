package wordperch.ui.screens.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.Enrichment
import wordperch.client.WordPerchClient
import wordperch.client.XrayEntry
import wordperch.client.XrayIndex
import wordperch.client.XrayPerson
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_save
import wordperch.ui.screens.resources.reader_xray_all_mentions
import wordperch.ui.screens.resources.reader_xray_ask
import wordperch.ui.screens.resources.reader_xray_ask_about
import wordperch.ui.screens.resources.reader_xray_ask_what
import wordperch.ui.screens.resources.reader_xray_ask_who
import wordperch.ui.screens.resources.reader_xray_back
import wordperch.ui.screens.resources.reader_xray_book_guide
import wordperch.ui.screens.resources.reader_xray_catch_up_body
import wordperch.ui.screens.resources.reader_xray_catch_up_title
import wordperch.ui.screens.resources.reader_xray_chapter
import wordperch.ui.screens.resources.reader_xray_chapter_here
import wordperch.ui.screens.resources.reader_xray_count_failed
import wordperch.ui.screens.resources.reader_xray_count_up
import wordperch.ui.screens.resources.reader_xray_counting
import wordperch.ui.screens.resources.reader_xray_describe
import wordperch.ui.screens.resources.reader_xray_describe_note
import wordperch.ui.screens.resources.reader_xray_empty_book
import wordperch.ui.screens.resources.reader_xray_empty_chapter
import wordperch.ui.screens.resources.reader_xray_empty_page
import wordperch.ui.screens.resources.reader_xray_empty_title
import wordperch.ui.screens.resources.reader_xray_from_reading
import wordperch.ui.screens.resources.reader_xray_line_book
import wordperch.ui.screens.resources.reader_xray_line_chapter
import wordperch.ui.screens.resources.reader_xray_line_page
import wordperch.ui.screens.resources.reader_xray_line_so_far
import wordperch.ui.screens.resources.reader_xray_load_failed
import wordperch.ui.screens.resources.reader_xray_mentions
import wordperch.ui.screens.resources.reader_xray_mentions_first
import wordperch.ui.screens.resources.reader_xray_mentions_short
import wordperch.ui.screens.resources.reader_xray_moments
import wordperch.ui.screens.resources.reader_xray_no_mentions
import wordperch.ui.screens.resources.reader_xray_often_with
import wordperch.ui.screens.resources.reader_xray_people
import wordperch.ui.screens.resources.reader_xray_person_failed
import wordperch.ui.screens.resources.reader_xray_places
import wordperch.ui.screens.resources.reader_xray_preparing
import wordperch.ui.screens.resources.reader_xray_scope_book
import wordperch.ui.screens.resources.reader_xray_scope_chapter
import wordperch.ui.screens.resources.reader_xray_scope_page
import wordperch.ui.screens.resources.reader_xray_so_far
import wordperch.ui.screens.resources.reader_xray_start_body
import wordperch.ui.screens.resources.reader_xray_start_title
import wordperch.ui.screens.resources.reader_xray_stop
import wordperch.ui.screens.resources.reader_xray_stopped
import wordperch.ui.screens.resources.reader_xray_strip_description
import wordperch.ui.screens.resources.reader_xray_title
import wordperch.ui.screens.resources.reader_xray_unavailable
import wordperch.ui.screens.resources.reader_xray_unverified
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.reader_xray_describe_needs_account

/** Where the reader is looking, for X-Ray's This page and This chapter. */
internal class XrayPlace(val href: String?, val from: Int?, val to: Int?)

private val scopes = listOf("page" to Res.string.reader_xray_scope_page, "chapter" to Res.string.reader_xray_scope_chapter,
    "book" to Res.string.reader_xray_scope_book)

/** One line of X-Ray's list: who, and how often they come up. */
@Composable
internal fun xrayLine(e: XrayEntry, scope: String): String {
    val times = number(e.mentions)
    return when (scope) {
        "page" -> pluralStringResource(Res.plurals.reader_xray_line_page, e.mentions, times)
        "chapter" -> pluralStringResource(Res.plurals.reader_xray_line_chapter, e.mentions, times)
        "book" -> pluralStringResource(Res.plurals.reader_xray_line_book, e.mentions, times, e.firstChapter)
        else -> pluralStringResource(Res.plurals.reader_xray_line_so_far, e.mentions, times)
    }
}

/**
 * X-Ray (F-15): the people and places met so far, on this page, in this chapter or in the book so far,
 * and a page for each. Everything comes from the reader's server already cut at their place.
 */
@Composable
internal fun XraySheet(
    model: AppModel, client: WordPerchClient, bookId: String, title: String, place: XrayPlace, guide: List<Enrichment>,
    onJump: (href: String, offset: Int) -> Unit, onMentions: (String) -> Unit, onSave: (XrayPerson) -> Unit, start: String? = null,
) {
    val c = wp.colors
    var scope by remember { mutableIntStateOf(1) }
    var open by remember { mutableStateOf(start) }
    val frame = when {
        !wp.isPhone -> Modifier.width(440.dp).heightIn(max = 620.dp)
        open != null -> Modifier.fillMaxWidth().heightIn(max = 620.dp)
        else -> Modifier.fillMaxWidth().fillMaxHeight(0.78f)
    }
    val backLabel = stringResource(Res.string.reader_xray_back)
    WpSheet(open ?: stringResource(Res.string.reader_xray_title), frame, back = open?.let { wordperch.ui.kit.StateAction(backLabel, { open = null }) }) {
        val name = open
        if (name != null) {
            XrayPersonView(model, client, bookId, title, name, onOpen = { open = it }, onJump = onJump, onMentions = onMentions, onSave = onSave)
            return@WpSheet
        }
        WpSegmented(scopes.map { stringResource(it.second) }, scope, { scope = it }, Modifier.fillMaxWidth())
        val which = scopes[scope].first
        var round by remember { mutableIntStateOf(0) }
        var index by remember(which, place.href, place.from, round) { mutableStateOf<XrayIndex?>(null) }
        var failed by remember(which, place.href, place.from, round) { mutableStateOf<String?>(null) }
        LaunchedEffect(which, place.href, place.from, round) {
            runCatching { client.xray(bookId, which, place.href, place.from, place.to) }
                .onSuccess { index = it }.onFailure { failed = failure(it).message }
        }
        val x = index
        if (x?.behind == true) CatchUp(client, bookId, display = false) { round++ }
        when {
            failed != null -> WpText(stringResource(Res.string.reader_xray_load_failed, failed.orEmpty()), 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            x == null -> Skeletons(3)
            x.upTo == null -> if (!x.behind) WpStateBlock(WpIcons.sparkles, stringResource(Res.string.reader_xray_start_title), stringResource(Res.string.reader_xray_start_body))
            x.entries.isEmpty() && (which != "book" || guide.isEmpty()) -> WpStateBlock(WpIcons.sparkles, stringResource(Res.string.reader_xray_empty_title),
                when (which) { "page" -> stringResource(Res.string.reader_xray_empty_page); "chapter" -> stringResource(Res.string.reader_xray_empty_chapter)
                    else -> stringResource(Res.string.reader_xray_empty_book) })
            else -> LazyColumn(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                x.entries.groupBy { it.kind }.entries.sortedBy { if (it.key == "person") 0 else 1 }.forEach { (kind, group) ->
                    item(key = "h-$kind") { WpText(stringResource(if (kind == "person") Res.string.reader_xray_people else Res.string.reader_xray_places), 13f, c.text3, Modifier.padding(top = 8.dp, bottom = 4.dp), weight = FontWeight.SemiBold) }
                    items(group, key = { "${it.kind}-${it.name}" }) { e ->
                        val i = rememberInteraction()
                        Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusRow.dp)).background(if (i.focused || i.pressed) c.selected else c.raised)
                            .wpTap(i, { open = e.name }).padding(vertical = 10.dp, horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                WpText(e.name, 17f, c.text1, weight = FontWeight.Medium, book = true, maxLines = 1)
                                WpText(xrayLine(e, which), 13f, c.text3, maxLines = 1)
                            }
                            wordperch.ui.kit.WpIconView(WpIcons.chevronRight, 16f, c.text3)
                        }
                    }
                }
                // A guide built on the server (chapter recaps and the like) sits under the book so far.
                if (which == "book" && guide.isNotEmpty()) {
                    item(key = "guide") { WpText(stringResource(Res.string.reader_xray_book_guide), 13f, c.text3, Modifier.padding(top = 14.dp, bottom = 4.dp), weight = FontWeight.SemiBold) }
                    items(guide, key = { "g-" + it.fieldKey }) { e ->
                        Column(Modifier.padding(vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            WpText(e.title, 17f, c.text1, weight = FontWeight.Medium, book = true)
                            WpText(e.valueText, 15f, c.text2, lineHeight = 22f / 15f, maxLines = 8)
                            if (e.quote.isNotBlank()) {
                                val i = rememberInteraction()
                                Row(Modifier.wpTap(i, { onJump(e.quoteHref, 0) }).height(IntrinsicSize.Min)) {
                                    Box(Modifier.width(2.dp).fillMaxHeight().background(c.text4))
                                    WpText("“${e.quote}”", 15f, c.text3, Modifier.padding(start = 10.dp), book = true, italic = true, maxLines = 3, lineHeight = 1.45f)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun XrayPerson.mentionSummary(): String {
    val first = firstChapter
    return when {
        total == 0 -> stringResource(Res.string.reader_xray_no_mentions)
        first == null -> pluralStringResource(Res.plurals.reader_xray_mentions, total, number(total))
        else -> pluralStringResource(Res.plurals.reader_xray_mentions_first, total, number(total), first)
    }
}

/** A fresh selection has no pending work. Only pressing Describe creates a request. */
internal class XraySelection {
    var person by mutableStateOf<XrayPerson?>(null)
    var error by mutableStateOf<String?>(null)
    var request by mutableStateOf<wordperch.study.XrayDescription?>(null)
    var result by mutableStateOf<XrayPerson?>(null)
    var notice by mutableStateOf<String?>(null)
    /** Which action the button takes: "stop", "describe" or "ask". */
    val actionId get() = when {
        request != null -> "stop"
        person?.offer != null && result == null && notice == null -> "describe"
        else -> "ask"
    }
    /** The button's label for [actionId]. */
    val action get() = when (actionId) {
        "stop" -> tr(Res.string.reader_xray_stop)
        "describe" -> tr(Res.string.reader_xray_describe)
        else -> tr(Res.string.reader_xray_ask_about)
    }
    fun activate(ask: () -> Unit) {
        val current = person ?: return
        val offer = current.offer
        if (request != null) {
            notice = tr(Res.string.reader_xray_stopped)
            request = null
        } else if (offer != null && result == null && notice == null) {
            request = wordperch.study.XrayDescription(current.name, offer, operationUuid())
        } else ask()
    }
}

@Composable
internal fun rememberXraySelection(model: AppModel, client: WordPerchClient, book: String, name: String): XraySelection {
    val state = remember(model.session, client, book, name) { XraySelection() }
    LaunchedEffect(state) {
        try { state.person = client.xrayPerson(book, name, display = model.isTv) }
        catch (e: kotlinx.coroutines.CancellationException) { throw e }
        catch (e: Exception) { state.error = failure(e).message }
    }
    val request = state.request
    LaunchedEffect(state, request) {
        if (request == null) return@LaunchedEffect
        try {
            val answer = client.describePerson(book, request, display = model.isTv)
            if (state.request != request) return@LaunchedEffect
            if (answer.name == name && answer.about?.written == true) state.result = answer
            else state.notice = tr(Res.string.reader_xray_unverified)
        } catch (e: kotlinx.coroutines.CancellationException) { throw e }
        catch (_: Exception) {
            if (state.request == request) state.notice = tr(Res.string.reader_xray_unavailable)
        } finally {
            if (state.request == request) state.request = null
        }
    }
    return state
}

/** A person or place: how often they come up chapter by chapter (stopping at the reader's), who they're with, and moments. */
@Composable
private fun androidx.compose.foundation.layout.ColumnScope.XrayPersonView(
    model: AppModel, client: WordPerchClient, bookId: String, title: String, name: String,
    onOpen: (String) -> Unit, onJump: (String, Int) -> Unit, onMentions: (String) -> Unit, onSave: (XrayPerson) -> Unit,
) {
    val c = wp.colors
    val selection = rememberXraySelection(model, client, bookId, name)
    val described = selection.result
    val failed = selection.error
    val p = selection.person
    if (p == null) {
        if (failed != null) WpText(stringResource(Res.string.reader_xray_person_failed, name, failed), 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }) else Skeletons(3)
        return
    }
    val scroll = rememberScrollState()
    LaunchedEffect(selection, described, selection.request, selection.notice) { scroll.scrollTo(0) }
    Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(scroll), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        WpText(p.mentionSummary(), 15f, c.text2, lineHeight = 1.45f)
        val about = described?.about
        when {
            // Each change here is announced: the wait, a Stop, a refusal and the description itself (#31).
            about != null && (about.because != null || about.facts.isNotEmpty()) -> Column(
                Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                WpText(stringResource(Res.string.reader_xray_so_far), 13f, c.text3, weight = FontWeight.SemiBold)
                about.subtitle?.let { WpText(it, 16f, c.text1, book = true, italic = true) }
                about.because?.let { WpText(it, 16f, c.text1, book = true, lineHeight = 1.5f) }
                about.facts.forEach { WpText("• $it", 15f, c.text2, lineHeight = 1.45f) }
                WpText(stringResource(Res.string.reader_xray_from_reading, p.offer?.model.toString()), 13f, c.text3)
            }
            selection.request != null -> WpText(stringResource(Res.string.reader_xray_preparing), 14f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            selection.notice != null -> WpText(selection.notice.orEmpty(), 14f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            p.offer != null -> WpText(stringResource(Res.string.reader_xray_describe_note, p.offer?.model.toString()), 14f, c.text2)
            else -> wordperch.ui.screens.settings.ConnectAccountNote(model, stringResource(Res.string.reader_xray_describe_needs_account))
        }
        if (p.chapters.count { it > 0 } > 1) ChapterStrip(p.chapters)
        if (p.connections.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WpText(stringResource(Res.string.reader_xray_often_with), 13f, c.text3, weight = FontWeight.SemiBold)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                p.connections.forEach { link -> WpChip(link.name, false, { onOpen(link.name) }) }
            }
        }
        if (p.moments.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            WpText(stringResource(Res.string.reader_xray_moments), 13f, c.text3, weight = FontWeight.SemiBold)
            p.moments.forEach { m ->
                val i = rememberInteraction()
                Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusRow.dp)).background(if (i.focused || i.pressed) c.selected else c.raised)
                    .wpTap(i, { onJump(m.href, m.start) }).padding(vertical = 8.dp, horizontal = 6.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    WpText(stringResource(Res.string.reader_xray_chapter, m.chapter), 13f, c.text3, weight = FontWeight.SemiBold)
                    WpText(m.quote, 15f, c.text2, book = true, italic = true, maxLines = 3, lineHeight = 1.45f)
                }
            }
        }
    }
    val tight = wp.isPhone
    // Keep a single row at ordinary phone sizes, and allow larger type to wrap.
    androidx.compose.foundation.layout.FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpButton(if (tight && selection.actionId == "ask") stringResource(Res.string.reader_xray_ask) else selection.action, {
            selection.activate { model.ask(tr(if (p.kind == "place") Res.string.reader_xray_ask_what else Res.string.reader_xray_ask_who, p.name), bookId, title) }
        }, kind = ButtonKind.SECONDARY, icon = if (!tight && selection.request == null) WpIcons.sparkles else null, compact = true)
        WpButton(stringResource(if (tight) Res.string.reader_xray_mentions_short else Res.string.reader_xray_all_mentions), { onMentions(p.name) }, kind = ButtonKind.SECONDARY,
            icon = if (tight) null else WpIcons.search, compact = true)
        WpButton(stringResource(Res.string.common_save), { onSave(described ?: p) }, icon = if (tight) null else WpIcons.bookmark, compact = true)
    }
}

/** Mentions chapter by chapter, as bars. It ends at the reader's chapter: nothing past it is known here. */
@Composable
internal fun ChapterStrip(chapters: List<Int>) {
    if (chapters.isEmpty()) return
    val c = wp.colors
    val top = (chapters.maxOrNull() ?: 1).coerceAtLeast(1)
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        val described = stringResource(Res.string.reader_xray_strip_description, chapters.size)
        Row(Modifier.fillMaxWidth().height(40.dp).semantics { contentDescription = described },
            horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.Bottom) {
            chapters.forEach { n ->
                Box(Modifier.weight(1f).fillMaxHeight(if (n == 0) 0.06f else 0.18f + 0.82f * n / top)
                    .clip(RoundedCornerShape(2.dp)).background(if (n == 0) c.fill2 else c.text3))
            }
        }
        Row(Modifier.fillMaxWidth()) {
            WpText(stringResource(Res.string.reader_xray_chapter, 1), 12f, c.text3, Modifier.weight(1f))
            WpText(stringResource(Res.string.reader_xray_chapter_here, chapters.size), 12f, c.text3)
        }
    }
}

/**
 * Offered when the reader's place is further on than what they've read in WordPerch: they read the
 * earlier part in Kavita, in WordPerch 1, or before reading was kept. X-Ray, Ask and search only ever
 * reach what was read, so the reader may count everything before their own place, and only that.
 */
@Composable
internal fun CatchUp(client: WordPerchClient, bookId: String, display: Boolean, modifier: Modifier = Modifier, done: () -> Unit) {
    val c = wp.colors
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val tv = wp.isTv
    Column(modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusRow.dp)).background(c.fill2).padding(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpText(stringResource(Res.string.reader_xray_catch_up_title), if (tv) 22f else 15f, c.text1, weight = FontWeight.SemiBold)
        WpText(problem ?: stringResource(Res.string.reader_xray_catch_up_body),
            if (tv) 18f else 13f, c.text2, lineHeight = 1.4f)
        WpButton(stringResource(if (busy) Res.string.reader_xray_counting else Res.string.reader_xray_count_up), {
            if (busy) return@WpButton
            busy = true
            scope.launch {
                runCatching { client.countReadToPlace(bookId, display) }
                    .onSuccess { problem = null; done() }.onFailure { problem = tr(Res.string.reader_xray_count_failed, failure(it).message.toString()) }
                busy = false
            }
        }, kind = ButtonKind.SECONDARY, compact = !tv)
    }
}
