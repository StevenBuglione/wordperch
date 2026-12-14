package wordperch.ui.screens.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.debounce
import wordperch.client.BlockDescriptor
import wordperch.client.WordPerchClient
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.reader_search_first_places
import wordperch.ui.screens.resources.reader_search_looking
import wordperch.ui.screens.resources.reader_search_nothing
import wordperch.ui.screens.resources.reader_search_placeholder
import wordperch.ui.screens.resources.reader_search_places
import wordperch.ui.screens.resources.reader_search_title
import wordperch.ui.screens.resources.reader_search_too_short

/** One place a search found: the passage, a few words around the match, and where in the text the match starts. */
private class Hit(val index: Int, val before: String, val match: String, val after: String)

/** At most this many places are listed; past it the reader is asked to search for something narrower. */
private const val MOST = 200

/**
 * Search in the book: the reader types, and every passage that holds the words is listed with its chapter, in book
 * order. The book's text comes from the reader's own server one passage at a time, as the reader itself loads it, and
 * what's fetched is kept for the reader. Choosing a place closes the sheet and goes there.
 */
@OptIn(FlowPreview::class)
@Composable
internal fun ReaderSearchSheet(
    client: WordPerchClient,
    edition: String,
    blocks: List<BlockDescriptor>,
    texts: MutableMap<String, String>,
    chapterOf: (String) -> String?,
    initial: String = "",
    /** The block the reader is at, the limit when how far they've read can't be asked. */
    place: Int = blocks.lastIndex,
    display: Boolean = false,
    onPick: (Int) -> Unit,
) {
    val c = wp.colors
    val query = rememberTextFieldState(initial)
    val hits = remember { mutableStateListOf<Hit>() }
    var searched by remember { mutableStateOf(0) }
    var looking by remember { mutableStateOf(false) }
    var asked by remember { mutableStateOf("") }
    // Only what the reader has read is searched (F-07): each block's length to search, past which nothing shows.
    var reach by remember { mutableStateOf<List<Int>?>(null) }
    LaunchedEffect(Unit) {
        val read = runCatching { client.reach(edition, display) }.getOrNull()
        reach = searchable(blocks, read, place)
    }
    LaunchedEffect(Unit) {
        snapshotFlow { query.text.toString().trim() to reach }.debounce(350).collectLatest { (words, lengths) ->
            hits.clear(); searched = 0; asked = words
            if (words.length < 2 || lengths == null) { looking = false; return@collectLatest }
            looking = true
            for ((n, block) in blocks.withIndex()) {
                val limit = lengths.getOrElse(n) { 0 }
                if (limit <= 0) break
                val full = texts[block.id] ?: runCatching { client.block(edition, block.id).text }.getOrNull()?.also { texts[block.id] = it }
                searched = n + 1
                if (full == null) continue
                val text = if (limit >= full.length) full else full.take(limit)
                var at = text.indexOf(words, ignoreCase = true)
                while (at >= 0 && hits.size < MOST) {
                    // The words around the match, from its own paragraph only.
                    val para = (text.lastIndexOf('\n', at) + 1)
                    val paraEnd = text.indexOf('\n', at + words.length).takeIf { it >= 0 } ?: text.length
                    val from = maxOf(para, at - 60).let { s -> if (s == para) s else text.indexOf(' ', s).takeIf { it in s until at } ?: s }
                    val to = minOf(paraEnd, at + words.length + 80)
                    hits += Hit(n, (if (from > para) "…" else "") + text.substring(from, at).trimStart(), text.substring(at, at + words.length),
                        text.substring(at + words.length, to) + if (to < paraEnd) "…" else "")
                    at = text.indexOf(words, at + words.length, ignoreCase = true)
                }
                if (hits.size >= MOST) break
            }
            looking = false
        }
    }
    val frame = if (wp.isPhone) Modifier.fillMaxWidth() else Modifier.width(420.dp)
    val results = if (hits.isEmpty()) Modifier else if (wp.isPhone) Modifier.fillMaxHeight(0.8f) else Modifier.height(620.dp)
    WpSheet(stringResource(Res.string.reader_search_title), frame.then(results)) {
        WpField(query, stringResource(Res.string.reader_search_placeholder), Modifier.fillMaxWidth(), icon = WpIcons.search, autoFocus = !wp.isTv)
        val status = when {
            asked.length < 2 -> stringResource(Res.string.reader_search_too_short)
            looking -> stringResource(Res.string.reader_search_looking)
            hits.isEmpty() -> stringResource(Res.string.reader_search_nothing, asked)
            hits.size >= MOST -> stringResource(Res.string.reader_search_first_places, number(MOST))
            else -> pluralStringResource(Res.plurals.reader_search_places, hits.size, number(hits.size))
        }
        WpText(status, 13f, c.text3, Modifier.padding(top = 10.dp, bottom = 6.dp))
        LazyColumn(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            items(hits) { hit ->
                val i = rememberInteraction()
                Column(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).wpTap(i, { onPick(hit.index) }, role = Role.Button)
                        .background(c.fill2).padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    chapterOf(blocks[hit.index].href)?.let { WpText(it, 12f, c.text3, weight = FontWeight.SemiBold, maxLines = 1) }
                    // The match itself is marked with the same quiet wash as a highlight; gold stays the reading position's.
                    val text = hit.before + hit.match + hit.after
                    WpText(text, 15f, c.text1, book = true, maxLines = 3, lineHeight = 1.4f,
                        marks = listOf(hit.before.length until hit.before.length + hit.match.length), mark = c.reading.copy(alpha = 0.2f))
                }
            }
        }
    }
}

/**
 * How much of each block search may read: all of a block before where the reader's reading reaches,
 * the part before it in the block it reaches into, and none after. Without an answer from the server
 * (offline), the reader's place stands in for it. Nothing read yet searches nothing.
 */
internal fun searchable(blocks: List<BlockDescriptor>, read: wordperch.client.ReadingReach?, place: Int): List<Int> {
    if (read == null) return blocks.mapIndexed { i, b -> if (i < place) b.end - b.start else 0 }
    if (read.done) return blocks.map { it.end - it.start }
    val href = read.href ?: return blocks.map { 0 }
    val first = blocks.indexOfFirst { it.href == href }
    if (first < 0) return blocks.map { 0 }
    return blocks.mapIndexed { i, b ->
        when {
            i < first -> b.end - b.start
            b.href != href -> 0
            else -> (read.offset - b.start).coerceIn(0, b.end - b.start)
        }
    }
}

/** Whether text up to [end] of section [href] is within what the reader has read (see [searchable]). */
internal fun reachedTo(blocks: List<BlockDescriptor>, read: wordperch.client.ReadingReach?, place: Int, href: String, end: Int): Boolean {
    val i = blocks.indexOfFirst { it.href == href && end > it.start && end <= it.end }
    if (i < 0) return false
    return blocks[i].start + searchable(blocks, read, place)[i] >= end
}
