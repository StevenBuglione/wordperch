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

/** Where the reader is looking, for X-Ray's This page and This chapter. */
internal class XrayPlace(val href: String?, val from: Int?, val to: Int?)

private val scopes = listOf("page" to "This page", "chapter" to "This chapter", "book" to "Book so far")

/** One line of X-Ray's list: who, and how often they come up. */
internal fun xrayLine(e: XrayEntry, scope: String): String {
    val here = when (scope) { "page" -> "on this page"; "chapter" -> "in this chapter"; else -> "so far" }
    val times = if (e.mentions == 1) "once" else "${e.mentions} times"
    return "$times $here" + if (scope == "book") ", first in Chapter ${e.firstChapter}" else ""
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
    WpSheet(open ?: "X-Ray", frame, back = open?.let { wordperch.ui.kit.StateAction("Back to X-Ray", { open = null }) }) {
        val name = open
        if (name != null) {
            XrayPersonView(model, client, bookId, title, name, onOpen = { open = it }, onJump = onJump, onMentions = onMentions, onSave = onSave)
            return@WpSheet
        }
        WpSegmented(scopes.map { it.second }, scope, { scope = it }, Modifier.fillMaxWidth())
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
            failed != null -> WpText("Couldn't load X-Ray. $failed", 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            x == null -> Skeletons(3)
            x.upTo == null -> if (!x.behind) WpStateBlock(WpIcons.sparkles, "Start reading first", "X-Ray shows the people and places you've met, so it fills in as you read.")
            x.entries.isEmpty() && (which != "book" || guide.isEmpty()) -> WpStateBlock(WpIcons.sparkles, "Nobody here yet",
                when (which) { "page" -> "No one you've met comes up on this page."; "chapter" -> "No one you've met comes up in this chapter so far."
                    else -> "X-Ray lists people and places once they've come up a few times in what you've read." })
            else -> LazyColumn(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                x.entries.groupBy { it.kind }.entries.sortedBy { if (it.key == "person") 0 else 1 }.forEach { (kind, group) ->
                    item(key = "h-$kind") { WpText(if (kind == "person") "People" else "Places", 13f, c.text3, Modifier.padding(top = 8.dp, bottom = 4.dp), weight = FontWeight.SemiBold) }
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
                    item(key = "guide") { WpText("Book guide", 13f, c.text3, Modifier.padding(top = 14.dp, bottom = 4.dp), weight = FontWeight.SemiBold) }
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

internal fun XrayPerson.mentionSummary(): String = when {
    total == 0 -> "No mentions in the pages you’ve read."
    total == 1 -> "One mention" + (firstChapter?.let { "  ·  Chapter $it" } ?: "")
    else -> "$total mentions" + (firstChapter?.let { "  ·  First in Chapter $it" } ?: "")
}

/** A fresh selection has no pending work. Only pressing Describe creates a request. */
internal class XraySelection {
    var person by mutableStateOf<XrayPerson?>(null)
    var error by mutableStateOf<String?>(null)
    var request by mutableStateOf<wordperch.study.XrayDescription?>(null)
    var result by mutableStateOf<XrayPerson?>(null)
    var notice by mutableStateOf<String?>(null)
    val action get() = when {
        request != null -> "Stop"
        person?.offer != null && result == null && notice == null -> "Describe"
        else -> "Ask about them"
    }
    fun activate(ask: () -> Unit) {
        val current = person ?: return
        val offer = current.offer
        if (request != null) {
            notice = "Stopped. The server may have started work."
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
            else state.notice = "No verified description. You can still read the passages."
        } catch (e: kotlinx.coroutines.CancellationException) { throw e }
        catch (_: Exception) {
            if (state.request == request) state.notice = "Description unavailable. You can still read the passages."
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
        if (failed != null) WpText("Couldn't load $name. $failed", 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }) else Skeletons(3)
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
                WpText("So far", 13f, c.text3, weight = FontWeight.SemiBold)
                about.subtitle?.let { WpText(it, 16f, c.text1, book = true, italic = true) }
                about.because?.let { WpText(it, 16f, c.text1, book = true, lineHeight = 1.5f) }
                about.facts.forEach { WpText("• $it", 15f, c.text2, lineHeight = 1.45f) }
                WpText("From your reading · ${p.offer?.model}", 13f, c.text3)
            }
            selection.request != null -> WpText("Preparing a description…", 14f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            selection.notice != null -> WpText(selection.notice.orEmpty(), 14f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            p.offer != null -> WpText("Describe uses ${p.offer?.model} on your server and the passages you’ve read.", 14f, c.text2)
            else -> wordperch.ui.screens.settings.ConnectAccountNote(model,
                "Describing someone needs an AI account. Connect one and choose it for X-Ray.")
        }
        if (p.chapters.count { it > 0 } > 1) ChapterStrip(p.chapters)
        if (p.connections.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WpText("Often with", 13f, c.text3, weight = FontWeight.SemiBold)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                p.connections.forEach { link -> WpChip(link.name, false, { onOpen(link.name) }) }
            }
        }
        if (p.moments.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            WpText("Moments", 13f, c.text3, weight = FontWeight.SemiBold)
            p.moments.forEach { m ->
                val i = rememberInteraction()
                Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusRow.dp)).background(if (i.focused || i.pressed) c.selected else c.raised)
                    .wpTap(i, { onJump(m.href, m.start) }).padding(vertical = 8.dp, horizontal = 6.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    WpText("Chapter ${m.chapter}", 13f, c.text3, weight = FontWeight.SemiBold)
                    WpText(m.quote, 15f, c.text2, book = true, italic = true, maxLines = 3, lineHeight = 1.45f)
                }
            }
        }
    }
    val tight = wp.isPhone
    // Keep a single row at ordinary phone sizes, and allow larger type to wrap.
    androidx.compose.foundation.layout.FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpButton(if (tight && selection.action == "Ask about them") "Ask" else selection.action, {
            selection.activate { model.ask(if (p.kind == "place") "What is ${p.name}?" else "Who is ${p.name}?", bookId, title) }
        }, kind = ButtonKind.SECONDARY, icon = if (!tight && selection.request == null) WpIcons.sparkles else null, compact = true)
        WpButton(if (tight) "Mentions" else "All mentions", { onMentions(p.name) }, kind = ButtonKind.SECONDARY,
            icon = if (tight) null else WpIcons.search, compact = true)
        WpButton("Save", { onSave(described ?: p) }, icon = if (tight) null else WpIcons.bookmark, compact = true)
    }
}

/** Mentions chapter by chapter, as bars. It ends at the reader's chapter: nothing past it is known here. */
@Composable
internal fun ChapterStrip(chapters: List<Int>) {
    if (chapters.isEmpty()) return
    val c = wp.colors
    val top = (chapters.maxOrNull() ?: 1).coerceAtLeast(1)
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(Modifier.fillMaxWidth().height(40.dp).semantics { contentDescription = "Mentions by chapter, Chapters 1 to ${chapters.size}" },
            horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.Bottom) {
            chapters.forEach { n ->
                Box(Modifier.weight(1f).fillMaxHeight(if (n == 0) 0.06f else 0.18f + 0.82f * n / top)
                    .clip(RoundedCornerShape(2.dp)).background(if (n == 0) c.fill2 else c.text3))
            }
        }
        Row(Modifier.fillMaxWidth()) {
            WpText("Chapter 1", 12f, c.text3, Modifier.weight(1f))
            WpText("Chapter ${chapters.size}, where you are", 12f, c.text3)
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
        WpText("X-Ray covers what you've read in WordPerch", if (tv) 22f else 15f, c.text1, weight = FontWeight.SemiBold)
        WpText(problem ?: "Your place is further on. If you read the part before it somewhere else, count it as read so X-Ray, Ask and search include it.",
            if (tv) 18f else 13f, c.text2, lineHeight = 1.4f)
        WpButton(if (busy) "Counting…" else "Count up to my place", {
            if (busy) return@WpButton
            busy = true
            scope.launch {
                runCatching { client.countReadToPlace(bookId, display) }
                    .onSuccess { problem = null; done() }.onFailure { problem = "Couldn't count it. ${failure(it).message}" }
                busy = false
            }
        }, kind = ButtonKind.SECONDARY, compact = !tv)
    }
}
