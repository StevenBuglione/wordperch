package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.*

/** The existing reader and Ask paths still own the opening text. Inside the editor it participates
 * in the same order, selection, formatting, layout and movement as later writing. */
internal class NoteBlock(kind: String, val linked: JournalPage? = null, text: TextFieldState = TextFieldState()) {
    var text by mutableStateOf(text)
    var kind by mutableStateOf(kind)
    val table = if (kind == "Table") NoteTable(text) else null
    var cue by mutableStateOf("")
    var folded by mutableStateOf(false)
    var checked by mutableStateOf(false)
    var depth by mutableIntStateOf(0)
    var citation by mutableStateOf<JournalPage?>(null)
    var destination by mutableStateOf<NoteBlock?>(null)
    var research by mutableStateOf<ResearchItem?>(null)
    val writable get() = kind in proseKinds
    val label get() = linked?.name ?: research?.name ?: table?.title ?: text.text.toString().ifBlank { cue.ifBlank { kind } }
    fun words() = listOf(if (text.text.isBlank() && cue.isNotBlank()) "" else label) + table?.words().orEmpty() +
        listOfNotNull(citation?.source) + research?.words().orEmpty()
}
internal val proseKinds = listOf("Paragraph", "Heading", "List", "Checklist", "Callout")
internal fun blockOf(type: String, text: String) = NoteBlock(type, text = TextFieldState(text))

internal class PageDraft(text: TextFieldState) {
    val first = NoteBlock("Paragraph", text = text)
    var firstAt by mutableIntStateOf(0)
    var active by mutableStateOf(first)
    var target by mutableStateOf<NoteBlock?>(null)
    var focus by mutableStateOf(false)
    var jumpId by mutableIntStateOf(0)
    var typing by mutableStateOf(false)
    var removed by mutableStateOf<Pair<Int, NoteBlock>?>(null)
    val pins = mutableStateListOf<JournalPage>()
    var continuous by mutableStateOf<ContinuousWriting?>(null)
    var previousWriting by mutableStateOf<ContinuousWriting?>(null)
    var notice by mutableStateOf("")
    var match by mutableStateOf("")
    val selected get() = active.text.let { it.text.substring(it.selection.min, it.selection.max) }
    fun jump(block: NoteBlock, write: Boolean = false) {
        active = block
        target = block
        focus = write && block.writable
        jumpId++
    }
}

/** A heading owns everything up to the next heading of equal or shallower depth. */
internal fun JournalPage.section(heading: NoteBlock): List<NoteBlock> {
    val lines = order
    val start = lines.indexOf(heading)
    if (start < 0 || heading.kind != "Heading") return emptyList()
    return lines.drop(start + 1).takeWhile { it.kind != "Heading" || it.depth > heading.depth }
}

internal fun JournalPage.fold(heading: NoteBlock) {
    heading.folded = !heading.folded
    if (heading.folded && draft.active in section(heading)) draft.jump(heading)
}

internal fun JournalPage.reveal(block: NoteBlock) {
    order.takeWhile { it !== block }.filter { it.folded && block in section(it) }.forEach { it.folded = false }
}

internal fun JournalPage.breakLine(b: NoteBlock) {
    if (b.text.text.isEmpty() && b.kind != "Paragraph") b.kind = "Paragraph"
    else {
        b.text.edit {
            val at = selection.min
            replace(at, selection.max, "\n")
            selection = TextRange(at + 1)
        }
        splitLines(b)
    }
}

/** Enter splits immediately. For multiline paste or composition, wait for input
 * to settle before promoting complete lines to blocks. Keep the same field mounted under the caret. */
internal fun JournalPage.splitLines(block: NoteBlock) {
    val input = block.text
    val original = input.text.toString()
    val cursor = input.selection
    if ('\n' !in original || input.composition != null || !cursor.collapsed) return
    val blocks = order
    val at = blocks.indexOf(block)
    if (at < 0 || !block.writable) return
    val lines = original.split('\n')
    val current = original.take(cursor.start).count { it == '\n' }
    val continuation = if (block.kind in listOf("List", "Checklist")) block.kind else "Paragraph"
    val items = lines.indices.map { i ->
        if (i == 0) block else NoteBlock(continuation).apply { depth = block.depth }
    }
    val fields = lines.mapIndexed { i, line -> if (i == current) input else TextFieldState(line) }
    input.edit {
        val styles = getSpanStyles(TextRange(0,length)).map { Triple(it.spanStyle,it.textRange,it.expandPolicy) }
        var start = 0
        var activeStart = 0
        for ((i,line) in lines.withIndex()) {
            if (i == current) activeStart = start
            else if (styles.isNotEmpty()) fields[i].edit {
                for ((style,range,policy) in styles) {
                    val left = maxOf(0, range.min - start)
                    val right = minOf(length, range.max - start)
                    if (right > left) addStyle(style, TextRange(left,right), policy)
                }
            }
            start += line.length + 1
        }
        delete(activeStart + lines[current].length, length)
        delete(0, activeStart)
        selection = TextRange(cursor.start - activeStart)
    }
    for ((i,item) in items.withIndex()) item.text = fields[i]
    block.folded = false
    blocks.addAll(at+1,items.drop(1))
    arrange(blocks)
    if (draft.active === block) draft.jump(items[current],draft.typing)
}

internal fun JournalPage.arrange(next: List<NoteBlock>) {
    val position = next.indexOf(draft.first)
    require(position >= 0)
    draft.firstAt = position
    parts.clear()
    parts.addAll(next.filterNot { it === draft.first })
}

internal fun JournalPage.move(block: NoteBlock, delta: Int) {
    val line = order
    val i = line.indexOf(block)
    if (i >= 0 && i + delta in line.indices) {
        line.add(i + delta, line.removeAt(i))
        arrange(line)
        draft.jump(block)
    }
}

internal fun JournalPage.removeBlock(block: NoteBlock) {
    if (block == draft.first) return
    val blocks = order
    val i = blocks.indexOf(block)
    if (i < 0) return
    draft.removed = i to block
    blocks.removeAt(i)
    arrange(blocks)
    draft.jump(blocks[(i-1).coerceAtLeast(0)])
}

internal fun JournalPage.restoreBlock() {
    val (index,block) = draft.removed ?: return
    arrange(order.apply { add(index.coerceAtMost(size),block) })
    draft.removed = null
    draft.jump(block)
}

/** Insert at the caret, carrying the suffix into another paragraph. A selected phrase becomes
 * the inserted prose. A non-text item never consumes the reader's selection. */
internal fun JournalPage.insert(block: NoteBlock, at: NoteBlock = draft.active, split: Boolean = true) {
    val lines = order
    var index = lines.indexOf(at).takeIf { it >= 0 } ?: lines.lastIndex
    val input = at.text
    val cursor = input.selection
    val raw = input.text.toString()
    if (at.folded) at.folded = false
    val canSplit = split && at.writable && at in lines
    if (canSplit && block.writable && block.kind!="Paragraph" && block.text.text.isBlank() && raw.isEmpty()) {
        at.kind = block.kind
        draft.jump(at,true)
        return
    }
    if (canSplit) {
        val consume = block.writable && block.text.text.isEmpty() && !cursor.collapsed
        val start = if (consume) cursor.min else cursor.max
        if (consume) block.text.setTextAndPlaceCursorAtEnd(raw.substring(cursor.min,cursor.max))
        if (start == 0 && raw.isNotEmpty()) {
            if (consume) input.edit { delete(0,cursor.max) }
            index--
        } else if (start < raw.length) {
            val tail = raw.substring(cursor.max)
            input.edit { delete(start,length) }
            if (tail.isNotEmpty() && block.kind == "Paragraph" && block.text.text.isEmpty()) {
                block.text.edit { append(tail); selection = TextRange(0) }
            } else if (tail.isNotEmpty()) lines.add(index+1,blockOf("Paragraph",tail))
        }
    }
    lines.add(index+1,block)
    arrange(lines)
    draft.jump(block, true)
}
internal fun JournalPage.joinPrevious(b: NoteBlock): Boolean {
    val previous = order.getOrNull(order.indexOf(b)-1) ?: return false
    if (!previous.writable || !b.text.selection.collapsed || b.text.selection.start != 0) return false
    val boundary = previous.text.text.length
    if (b == draft.first) {
        b.text.edit { insert(0,previous.text.text.toString()); selection = TextRange(boundary) }
        b.kind = previous.kind
        removeBlock(previous)
        draft.jump(b,true)
    } else {
        previous.text.edit { append(b.text.text);selection = TextRange(boundary) }
        removeBlock(b)
        draft.jump(previous,true)
    }
    draft.removed = null
    return true
}

internal fun JournalPage.styleText(effect: String) {
    val b = draft.active
    if (!b.writable) return
    if (effect in proseKinds) { b.kind = effect; b.folded = false }
    else b.text.edit {
        val range = if (selection.collapsed) TextRange(0,length) else selection
        val style = when(effect) {
            "Bold" -> SpanStyle(fontWeight = FontWeight.Bold)
            "Italic" -> SpanStyle(fontStyle = FontStyle.Italic)
            else -> SpanStyle(background = Color(0x5CE5B760))
        }
        val prior = getSpanStyles(range).filter { it.spanStyle == style }
        if (prior.isNotEmpty()) prior.forEach { removeStyle(it) }
        else if (!range.collapsed) addStyle(style, TextRange(range.min,range.max),ExpandPolicy.AtEnd)
    }
    draft.jump(b,true)
}
