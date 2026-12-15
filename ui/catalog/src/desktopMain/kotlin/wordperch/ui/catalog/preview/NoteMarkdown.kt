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


import androidx.compose.foundation.text.selection.SelectionContainer

/** A local, readable copy. Custom components flatten to their source material and labels. */
internal fun JournalPage.markdown(): String = buildString {
    fun quoted(value: String) = "\"" + value.replace("\\","\\\\").replace("\"","\\\"").replace("\n","\\n")+"\""
    fun link(page: JournalPage, destination: NoteBlock? = null): String {
        val suffix = if (destination?.kind=="Heading" && destination in page.order) "#"+destination.label else ""
        return "[["+page.name+suffix+"]]"
    }
    fun cite(page: JournalPage) {
        if (page.source.isEmpty()) return
        page.source.lines().forEach { appendLine("> $it") }
        appendLine("> — "+page.sourceLocation)
    }
    appendLine("---")
    appendLine("title: "+quoted(name))
    if (!loose) {
        appendLine("book: "+quoted(titles[book]))
        appendLine("chapter: $chapter")
    }
    if (topics.isNotEmpty()) appendLine("tags: "+topics.joinToString(", ","[","]",transform=::quoted))
    if (folder.isNotBlank()) appendLine("folder: "+quoted(folder))
    appendLine("---")
    appendLine("# $name")
    appendLine()
    if (source.isNotBlank()) { cite(this@markdown); appendLine() }
    guide?.let {
        appendLine("## From Ask")
        appendLine(it.story.text)
        appendLine(it.science.text)
        appendLine(prompt.question.text)
        appendLine(prompt.answer.text)
        appendLine()
    }
    val included=mutableSetOf<JournalPage>()
    for (b in order) {
        val value=b.text.text.toString()
        val indent="    ".repeat(b.depth)
        when (b.kind) {
            "Heading" -> appendLine("#".repeat((b.depth+2).coerceAtMost(6))+" "+value)
            "Callout" -> { appendLine("> [!note]"); value.lines().forEach { appendLine("> $it") } }
            "List" -> appendLine(indent+"- "+value)
            "Checklist" -> appendLine(indent+(if(b.checked) "- [x] " else "- [ ] ")+value)
            "Divider" -> appendLine("---")
            "Passage" -> b.citation?.let(::cite)
            "Link to note" -> b.linked?.let { appendLine(link(it,b.destination)); included.add(it) }
            "Link to character" -> appendLine("[[Mara]]")
            "Table" -> b.table?.let { grid ->
                grid.cells.forEachIndexed { index,row ->
                    appendLine(row.joinToString(" | ","| "," |") { it.text.toString().replace("|","\\|").replace("\n","<br>") })
                    if (index==0) appendLine("|"+" --- |".repeat(grid.columns))
                }
            }
            "Research" -> b.research?.let { item ->
                appendLine("### "+item.name)
                item.sources.forEachIndexed { index,page ->
                    included.add(page)
                    appendLine((index+1).toString()+". "+link(page))
                    cite(page)
                    val annotation=item.annotations[index].text
                    if (annotation.isNotBlank()) appendLine(annotation)
                }
                if (item.mode=="Idea map") for(edge in item.edges)
                    appendLine("- "+link(edge.from)+" → "+edge.label.text+" → "+link(edge.to))
            }
            else -> appendLine(value)
        }
        appendLine()
    }
    val references=links.filterNot { it in included }
    if (references.isNotEmpty()) {
        appendLine("## Related")
        for (page in references) appendLine("- "+link(page))
    }
}

@Composable
internal fun MarkdownPreview(page: JournalPage) {
    val markdown=page.markdown()
    @Suppress("DEPRECATION") val clipboard=androidx.compose.ui.platform.LocalClipboardManager.current
    WpText("Personal writing and quoted passages are included. Interactive views become text. Inline styling and edit history stay here.",16f,wp.colors.text2)
    Link(WpIcons.copy,"Copy Markdown") { clipboard.setText(AnnotatedString(markdown)) }
    SelectionContainer {
        androidx.compose.foundation.text.BasicText(markdown,
            style=TextStyle(ink,15.sp,fontFamily=FontFamily.Monospace,lineHeight=22.sp))
    }
}
