package wordperch.ui.screens.study

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import wordperch.client.AskPart
import wordperch.client.KeyValueStore
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.ToolbarButton
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_cancel
import wordperch.ui.screens.resources.common_remove
import wordperch.ui.screens.resources.study_ask
import wordperch.ui.screens.resources.study_chapter
import wordperch.ui.screens.resources.study_duplicate
import wordperch.ui.screens.resources.study_earlier
import wordperch.ui.screens.resources.study_later
import wordperch.ui.screens.resources.study_part_not_quite
import wordperch.ui.screens.resources.study_part_of
import wordperch.ui.screens.resources.study_part_right
import wordperch.ui.screens.resources.study_part_score
import wordperch.ui.screens.resources.study_part_unsupported
import wordperch.ui.screens.resources.study_pin_view
import wordperch.ui.screens.resources.study_refine
import wordperch.ui.screens.resources.study_refine_chapter
import wordperch.ui.screens.resources.study_refine_people
import wordperch.ui.screens.resources.study_refine_placeholder
import wordperch.ui.screens.resources.study_refine_places
import wordperch.ui.screens.resources.study_refine_top
import wordperch.ui.screens.resources.study_restore_views
import wordperch.ui.screens.resources.study_sort_by
import wordperch.ui.screens.resources.study_unpin_view
import wordperch.ui.screens.resources.study_view_options
import wordperch.ui.screens.i18n.stringResource

/*
 * Ask's built views (F-16). Every part comes from a closed catalog; one this app doesn't know shows its title and
 * caption as text. A part can be pinned to the book's Ask page on this device, duplicated or removed.
 */

/** Parts pinned on this device for one book, kept as they were built (with the chapter they read up to). */
internal class PinnedParts(private val store: KeyValueStore, private val bookId: String) {
    private val json = Json { ignoreUnknownKeys = true }
    var parts by mutableStateOf(load())
        private set
    private fun load() = store.get("ask.pins.$bookId")?.let { runCatching { json.decodeFromString(ListSerializer(AskPart.serializer()), it) }.getOrNull() }.orEmpty()
    fun pinned(part: AskPart) = parts.any { it.id == part.id && it.caption == part.caption }
    fun pin(part: AskPart) { save(parts.filterNot { it.id == part.id } + part) }
    fun unpin(part: AskPart) { save(parts.filterNot { it.id == part.id }) }
    private fun save(list: List<AskPart>) { parts = list; store.put("ask.pins.$bookId", json.encodeToString(ListSerializer(AskPart.serializer()), list)) }
}

@Composable
internal fun AskParts(parts: List<AskPart>, pins: PinnedParts?, onAsk: ((String) -> Unit)?) {
    // The answer's parts as the reader arranges them: duplicates and removals last while the answer is open.
    var shown by remember(parts) { mutableStateOf(parts.mapIndexed { i, p -> "$i" to p }) }
    var nextKey by remember(parts) { mutableIntStateOf(parts.size) }
    for ((id, part) in shown) androidx.compose.runtime.key(id, part) {
        AskPartCard(part, pins, onRefine = onAsk?.let { ask -> { how: String -> ask("${part.title} $how") } },
            onRemove = { shown = shown.filterNot { it.first == id } },
            onDuplicate = {
                val at = shown.indexOfFirst { it.first == id }
                if (at >= 0) shown = shown.toMutableList().apply { add(at + 1, (nextKey++).toString() to part) }
            })
    }
    if (shown.isEmpty() && parts.isNotEmpty()) {
        WpButton(stringResource(Res.string.study_restore_views), { shown = parts.mapIndexed { i, part -> i.toString() to part } },
            kind = ButtonKind.SECONDARY, icon = WpIcons.rotateCcw, compact = true)
    }
}

@Composable
internal fun AskPartCard(part: AskPart, pins: PinnedParts?, onRemove: (() -> Unit)? = null, onDuplicate: (() -> Unit)? = null,
                         modifier: Modifier = Modifier.fillMaxWidth(), onRefine: ((String) -> Unit)? = null) {
    val c = wp.colors
    val tv = wp.isTv
    var refining by remember(part.id) { mutableStateOf(false) }
    var more by remember(part.id) { mutableStateOf(false) }
    Column(modifier.clip(RoundedCornerShape(16.dp)).background(c.raised).border(1.dp, c.hairline, RoundedCornerShape(16.dp))
        .padding(if (tv) 30.dp else 18.dp), verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                WpText(part.title, if (tv) 32f else 20f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
                part.caption?.let { WpText(it, if (tv) 18f else 13f, c.text3) }
            }
            if (!tv && pins != null) {
                val on = pins.pinned(part)
                ToolbarButton(if (on) WpIcons.bookmark else WpIcons.bookmarkPlus,
                    if (on) stringResource(Res.string.study_unpin_view) else stringResource(Res.string.study_pin_view), primary = on) {
                    if (on) pins.unpin(part) else pins.pin(part)
                }
            }
        }
        when (part.kind) {
            "table" -> PartTable(part)
            "glossary", "chapters" -> if (part.kind == "chapters") PartChapters(part) else PartGlossary(part)
            "chart" -> PartChart(part)
            "notes" -> for (n in part.notes) Column(Modifier.padding(vertical = 4.dp)) {
                WpText("“${n.quote.trim().trim('"', '“', '”')}”", if (tv) 20f else 15f, c.text1, book = true, lineHeight = 1.4f, maxLines = 4)
                WpText(listOfNotNull(n.chapter?.let { stringResource(Res.string.study_chapter, it) }, n.body.takeIf { it.isNotBlank() && it != n.quote }).joinToString(". "), if (tv) 18f else 13f, c.text2)
            }
            "quiz" -> PartQuiz(part)
            // A part this app doesn't know falls back to its words.
            else -> WpText(stringResource(Res.string.study_part_unsupported), 14f, c.text3)
        }
        if (refining && onRefine != null) RefineRow(part, onRefine) { refining = false }
        if (!tv && (onDuplicate != null || onRemove != null || onRefine != null)) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically) {
                if (onRefine != null) WpButton(if (refining) stringResource(Res.string.common_cancel) else stringResource(Res.string.study_refine), {
                    refining = !refining
                    more = false
                }, icon = if (refining) WpIcons.x else WpIcons.sparkles, kind = ButtonKind.SECONDARY, compact = true)
                Box(Modifier.weight(1f))
                if (onDuplicate != null || onRemove != null) ToolbarButton(WpIcons.ellipsis, stringResource(Res.string.study_view_options), primary = more) {
                    more = !more
                    refining = false
                }
            }
            if (more) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                onDuplicate?.let { WpButton(stringResource(Res.string.study_duplicate), { more = false; it() }, kind = ButtonKind.DIMMED, compact = true) }
                onRemove?.let { WpButton(stringResource(Res.string.common_remove), it, kind = ButtonKind.DIMMED, compact = true) }
            }
        }
    }
}

@Composable
private fun PartTable(part: AskPart) {
    val c = wp.colors
    val tv = wp.isTv
    // Sorted by a column when its heading is chosen; again reverses it.
    var by by remember(part) { mutableIntStateOf(-1) }
    var down by remember(part) { mutableStateOf(true) }
    val numeric = { i: Int -> part.rows.all { r -> r.getOrNull(i)?.filter { it.isDigit() }?.isNotEmpty() == true } }
    val rows = if (by < 0) part.rows else part.rows.sortedWith(Comparator { a, b ->
        val x = a.getOrNull(by).orEmpty(); val y = b.getOrNull(by).orEmpty()
        val r = if (numeric(by)) (x.filter { it.isDigit() }.toIntOrNull() ?: 0).compareTo(y.filter { it.isDigit() }.toIntOrNull() ?: 0) else x.compareTo(y, true)
        if (down) -r else r
    })
    Row(Modifier.fillMaxWidth()) {
        part.columns.forEachIndexed { i, name ->
            val tap = rememberInteraction()
            val sortBy = stringResource(Res.string.study_sort_by, name)
            Box(Modifier.weight(if (i == 0) 1.6f else 1f).wpTap(tap, { if (by == i) down = !down else { by = i; down = numeric(i) } }, role = Role.Button)
                .heightIn(min = if (tv) 62.dp else 44.dp).clip(RoundedCornerShape(10.dp))
                .background(when { tap.focused -> c.primary; tap.hovered -> c.selected; else -> c.raised })
                .semantics { contentDescription = sortBy }, contentAlignment = Alignment.CenterStart) {
                WpText(name + if (by == i) (if (down) " ↓" else " ↑") else "", if (tv) 21f else 13f,
                    if (tap.focused) c.textOnPrimary else if (by == i) c.text1 else c.text2, weight = FontWeight.SemiBold)
            }
        }
    }
    for (row in rows) Row(Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
        row.forEachIndexed { i, cell -> Box(Modifier.weight(if (i == 0) 1.6f else 1f)) { WpText(cell, if (tv) 20f else 15f, if (i == 0) c.text1 else c.text2, maxLines = 1) } }
    }
}

@Composable
private fun PartGlossary(part: AskPart) {
    val c = wp.colors
    var tab by remember(part) { mutableIntStateOf(0) }
    if (part.tabs.size > 1) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        part.tabs.forEachIndexed { i, t -> WpChip(t.name, tab == i, { tab = i }, count = t.entries.size) }
    }
    for (e in part.tabs.getOrNull(tab)?.entries.orEmpty()) Column(Modifier.padding(vertical = 3.dp)) {
        WpText(e.term, if (wp.isTv) 20f else 15f, c.text1, weight = FontWeight.Medium)
        WpText(e.detail, if (wp.isTv) 18f else 13f, c.text2)
    }
}

@Composable
private fun PartChart(part: AskPart) {
    val c = wp.colors
    val most = part.bars.maxOfOrNull { it.value }?.coerceAtLeast(1) ?: 1
    for (b in part.bars) Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}, verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Box(Modifier.width(if (wp.isTv) 180.dp else 110.dp)) { WpText(b.label, if (wp.isTv) 18f else 13f, c.text2, maxLines = 1) }
        BoxWithConstraints(Modifier.weight(1f).height(if (wp.isTv) 18.dp else 12.dp)) {
            Box(Modifier.fillMaxWidth().height(maxHeight).clip(RoundedCornerShape(6.dp)).background(c.hairline))
            Box(Modifier.width(maxWidth * (b.value / most.toFloat())).height(maxHeight).clip(RoundedCornerShape(6.dp)).background(c.text2))
        }
        Box(Modifier.width(36.dp)) { WpText(b.value.toString(), if (wp.isTv) 18f else 13f, c.text1) }
    }
}

private fun chapterIndex(x: Float, width: Int, count: Int): Int =
    (x / width.coerceAtLeast(1) * (count - 1) + 0.5f).toInt().coerceIn(0, count - 1)

/** A chapter slider: drag along it, or step with the buttons or arrow keys. */
@Composable
private fun PartChapters(part: AskPart) {
    val c = wp.colors
    val entries = part.tabs.firstOrNull()?.entries.orEmpty()
    if (entries.isEmpty()) return
    var at by remember(part) { mutableIntStateOf(entries.lastIndex) }
    val e = entries[at]
    WpText(e.term, if (wp.isTv) 36f else 26f, c.text1, Modifier.padding(top = 8.dp), book = true)
    WpText(e.detail, if (wp.isTv) 24f else 17f, c.text2, lineHeight = 1.4f)
    if (entries.size == 1) return
    val fraction = at / (entries.size - 1f)
    val place = stringResource(Res.string.study_part_of, e.term, entries.size)
    BoxWithConstraints(Modifier.fillMaxWidth().height(44.dp).semantics { contentDescription = place }
        .pointerInput(entries.size) {
            detectTapGestures { p -> at = chapterIndex(p.x, size.width, entries.size) }
        }
        .pointerInput(entries.size) {
            detectHorizontalDragGestures { change, _ -> at = chapterIndex(change.position.x, size.width, entries.size) }
        }, contentAlignment = Alignment.CenterStart) {
        Box(Modifier.fillMaxWidth().height(4.dp).clip(RoundedCornerShape(2.dp)).background(c.hairline))
        Box(Modifier.width(maxWidth * fraction).height(4.dp).clip(RoundedCornerShape(2.dp)).background(c.text2))
        Box(Modifier.offset(x = (maxWidth - 18.dp) * fraction).size(18.dp).clip(CircleShape).background(c.text1))
    }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        WpButton(stringResource(Res.string.study_earlier), { if (at > 0) at-- }, kind = ButtonKind.DIMMED, compact = true, enabled = at > 0)
        WpButton(stringResource(Res.string.study_later), { if (at < entries.lastIndex) at++ }, kind = ButtonKind.DIMMED, compact = true, enabled = at < entries.lastIndex)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PartQuiz(part: AskPart) {
    val c = wp.colors
    val picked = remember(part) { mutableStateMapOf<Int, Int>() }
    part.quiz.forEachIndexed { qi, item ->
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            WpText("${qi + 1}. ${item.question}", if (wp.isTv) 20f else 15f, c.text1, weight = FontWeight.Medium)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                item.choices.forEachIndexed { ci, choice -> WpChip(choice, picked[qi] == ci, { picked[qi] = ci }) }
            }
            picked[qi]?.let { WpText(stringResource(if (it == item.answer) Res.string.study_part_right else Res.string.study_part_not_quite, item.explain), if (wp.isTv) 18f else 13f, c.text2) }
        }
    }
    if (picked.size == part.quiz.size && part.quiz.isNotEmpty())
        WpText(stringResource(Res.string.study_part_score, part.quiz.indices.count { picked[it] == part.quiz[it].answer }, part.quiz.size), if (wp.isTv) 20f else 15f, c.text1, weight = FontWeight.SemiBold)
}

/** The parts pinned for a book, laid out as a workspace: side by side where the screen is wide enough. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun PinnedWorkspace(pins: PinnedParts) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val gap = 12.dp
        val across = when { maxWidth >= 1100.dp -> 3; maxWidth >= 700.dp -> 2; else -> 1 }
        val width = (maxWidth - gap * (across - 1)) / across
        FlowRow(horizontalArrangement = Arrangement.spacedBy(gap), verticalArrangement = Arrangement.spacedBy(gap)) {
            for (p in pins.parts) AskPartCard(p, pins, modifier = Modifier.width(width))
        }
    }
}

/**
 * Refine (F-16): narrows a part and asks again, as the next turn of the same conversation. The choices are the
 * refinements the server's built views understand; anything else typed is asked as it is.
 */
@Composable
private fun RefineRow(part: AskPart, onRefine: (String) -> Unit, done: () -> Unit) {
    val upTo = part.caption?.let { Regex("""Chapter (\d+)""").find(it)?.groupValues?.get(1)?.toIntOrNull() }
    // Each choice is sent as the server's built views understand it, in English; the chip shows it translated.
    val top = "top 5" to stringResource(Res.string.study_refine_top) // i18n-ignore: sent to the server
    val people = "only people" to stringResource(Res.string.study_refine_people) // i18n-ignore: sent to the server
    val places = "only places" to stringResource(Res.string.study_refine_places) // i18n-ignore: sent to the server
    val chapter = upTo?.let { "only Chapter $it" to stringResource(Res.string.study_refine_chapter, it) } // i18n-ignore: sent to the server
    val choices = when (part.kind) {
        "table", "chart" -> listOfNotNull(top, chapter)
        "glossary" -> listOfNotNull(people, places, chapter)
        else -> emptyList()
    }
    val text = androidx.compose.foundation.text.input.rememberTextFieldState()
    androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for ((choice, label) in choices) WpChip(label, false, { done(); onRefine(choice) })
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        wordperch.ui.kit.WpField(text, stringResource(Res.string.study_refine_placeholder), Modifier.weight(1f), icon = null)
        WpButton(stringResource(Res.string.study_ask), { val how = text.text.toString().trim(); if (how.length >= 2) { done(); onRefine(how) } },
            enabled = text.text.isNotBlank(), compact = true)
    }
}
