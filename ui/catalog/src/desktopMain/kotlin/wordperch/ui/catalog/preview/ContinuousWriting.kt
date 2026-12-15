package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.key.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

/** A contiguous stretch of personal prose can share one native selection. Embedded references
 * and interactive items delimit the stretch so a replacement can never erase evidence. */
internal fun JournalPage.writing(): List<NoteBlock> {
    val lines = order
    val index = lines.indexOf(draft.active)
    if (index < 0 || !lines[index].writable) return emptyList()
    var a = index
    var b = index
    while (a > 0 && lines[a-1].writable) a--
    while (b < lines.lastIndex && lines[b+1].writable) b++
    return lines.subList(a,b+1)
}

private data class RunStyle(val start: Int, val end: Int, val style: SpanStyle)

private fun TextFieldState.styles(): List<RunStyle> {
    var result = emptyList<RunStyle>()
    if (text.isNotEmpty()) edit {
        result = getSpanStyles(TextRange(0,length)).map { RunStyle(it.textRange.min,it.textRange.max,it.spanStyle) }
    }
    return result
}

private fun TextFieldBuffer.transfer(styles: List<RunStyle>, offset: Int) {
    for (span in styles) {
        val start = (span.start + offset).coerceAtLeast(0)
        val end = (span.end + offset).coerceAtMost(length)
        if (end > start) addStyle(span.style,TextRange(start,end),ExpandPolicy.AtEnd)
    }
}

internal class ContinuousWriting(private val page: JournalPage) {
    private val original = page.order.toList()
    private val blocks = page.writing()
    private val active = page.draft.active
    private val inputs = blocks.map { it.text }
    private val originalText = inputs.map { it.text.toString() }
    private val originalStyles = inputs.map { it.styles() }
    private val offset = original.indexOf(blocks.first())
    val field = TextFieldState(originalText.joinToString("\n"))
    private var applied = emptyList<NoteBlock>()
    private var appliedText = emptyList<String>()
    private var formatting = emptyList<List<RunStyle>>()
    var warning by mutableStateOf("")
    init {
        val styles = originalStyles
        field.edit {
            var start = 0
            for ((index,b) in blocks.withIndex()) {
                transfer(styles[index], start)
                if (b === active) {
                    val r = b.text.selection
                    selection = TextRange(start+r.start,start+r.end)
                }
                start += this@ContinuousWriting.originalText[index].length + 1
            }
        }
    }

    fun emphasize(name: String) {
        field.edit {
            val style = when (name) {
                "Bold" -> SpanStyle(fontWeight=FontWeight.Bold)
                "Italic" -> SpanStyle(fontStyle=FontStyle.Italic)
                else -> SpanStyle(background=Color(0x5CE5B760))
            }
            val range = if (selection.collapsed) TextRange(0,length) else TextRange(selection.min,selection.max)
            if (!range.collapsed) {
                val prior = getSpanStyles(range).filter { it.spanStyle == style }
                val remove = prior.any { it.textRange.min <= range.min && it.textRange.max >= range.max }
                for (span in prior) {
                    val old = span.textRange
                    removeStyle(span)
                    if (old.min < range.min) addStyle(style,TextRange(old.min,range.min),ExpandPolicy.AtEnd)
                    if (old.max > range.max) addStyle(style,TextRange(range.max,old.max),ExpandPolicy.AtEnd)
                }
                if (!remove) addStyle(style,range,ExpandPolicy.AtEnd)
            }
        }
    }

    fun apply() {
        if (page.order != original || inputs.map { it.styles() } != originalStyles || inputs.map { it.text.toString() } != originalText) {
            warning = "The page changed. Your draft is still here to copy."
            return
        }
        val text = field.text.toString()
        val lines = text.split('\n')
        val styles = field.styles()
        val position = field.selection.end
        val row = text.take(position).count { it == '\n' }
        val col = text.take(position).substringAfterLast('\n').length
        // Preserve unchanged tails when a new paragraph is inserted in the middle.
        val prefix = lines.zip(originalText).takeWhile { it.first == it.second }.size
        val suffix = lines.drop(prefix).asReversed().zip(originalText.drop(prefix).asReversed())
            .takeWhile { it.first == it.second }.size
        val next = lines.indices.map { i ->
            when {
                i >= lines.size - suffix -> blocks[i+blocks.size-lines.size]
                i < blocks.size - suffix -> blocks[i]
                else -> NoteBlock("Paragraph")
            }
        }.toMutableList()
        if (page.draft.first in blocks && page.draft.first !in next) {
            next[blocks.indexOf(page.draft.first).coerceAtMost(next.lastIndex)] = page.draft.first
        }
        var start = 0
        for ((i,b) in next.withIndex()) {
            b.text = TextFieldState(lines[i]).apply {
                edit {
                    transfer(styles,-start)
                    if (row == i) selection = TextRange(col)
                }
            }
            start += lines[i].length + 1
        }
        applied = next
        formatting = next.map { it.text.styles() }
        appliedText = lines
        page.arrange(original.take(offset)+next+original.drop(offset+blocks.size))
        page.draft.continuous = null
        page.draft.previousWriting = this
        page.reveal(next[row])
        page.draft.jump(next[row],true)
    }

    fun undo() {
        val now = page.order
        val start = now.indexOf(applied.first())
        if (start < 0 || now.drop(start).take(applied.size) != applied ||
            applied.map { it.text.text.toString() } != appliedText || applied.map { it.text.styles() } != formatting) {
            page.draft.notice = "Kept your newer edits. Undo would replace them."
        } else {
            blocks.forEachIndexed { i,b -> b.text = inputs[i] }
            page.arrange(now.take(start)+blocks+now.drop(start+applied.size))
            page.draft.jump(active,true)
        }
        page.draft.previousWriting = null
    }
}

@Composable
internal fun ContinuousEditor(p: JournalPage, session: ContinuousWriting) {
    val input = remember { FocusRequester() }
    val state = session.field
    fun emphasize(label: String) { session.emphasize(label); input.requestFocus() }
    Column(Modifier.fillMaxSize().widthIn(max=804.dp).then(view.safe).padding(horizontal=18.dp)) {
        Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically) {
            Button(WpIcons.x,"Cancel text edit",flat=true) { p.draft.continuous = null }
            ThreadTitle(p.name,18,FontWeight.Medium,Modifier.weight(1f).padding(horizontal=10.dp))
            ChoicePill("Done",solid=true) { session.apply() }
        }
        if (session.warning.isNotBlank()) WpText(session.warning,16f,gold)
        Row(Modifier.horizontalScroll(rememberScrollState()),verticalAlignment=Alignment.CenterVertically) {
            for (label in listOf("Bold","Italic","Highlight","Select all")) {
                Box(Modifier.action(label,shape) {
                    if (label == "Select all") {
                        state.edit { selection = TextRange(0,length) }
                        input.requestFocus()
                    } else emphasize(label)
                }.height(44.dp).padding(horizontal=10.dp),contentAlignment=Alignment.Center) {
                    ThreadTitle(label,15,color=if(label=="Highlight") gold else ink)
                }
            }
        }
        Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
        BasicTextField(state,Modifier.weight(1f).fillMaxWidth().focusRequester(input)
            .semantics { contentDescription = "Continuous writing" }
            .onPreviewKeyEvent {
                if (it.type != KeyEventType.KeyDown || !(it.isCtrlPressed || it.isMetaPressed)) false
                else when (it.key) {
                    Key.B -> { emphasize("Bold"); true }
                    Key.I -> { emphasize("Italic"); true }
                    Key.S -> { session.apply(); true }
                    else -> false
                }
            }.padding(vertical=12.dp),
            textStyle=TextStyle(ink,(bodySize+2).sp,fontFamily=wp.ui,lineHeight=(bodySize*1.65f).sp),
            cursorBrush=SolidColor(gold))
        val range = state.selection
        val lines = state.text.count { it=='\n' }+1
        ThreadTitle(if (range.collapsed) "$lines paragraphs" else
            state.text.substring(range.min,range.max).split(Regex("\\s+")).count(String::isNotBlank).toString()+" words selected",
            15,modifier=Modifier.padding(vertical=10.dp),color=dim)
    }
    LaunchedEffect(Unit) { input.requestFocus() }
}
