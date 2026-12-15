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

/** Cells keep their identity through a move or an undo, including writing added after the move. */
internal class NoteTable(first: TextFieldState = TextFieldState()) {
    val cells = mutableStateListOf(
        listOf(first, TextFieldState()),
        listOf(TextFieldState(), TextFieldState()),
    )
    val columns get() = cells.first().size
    val title get() = cells.first().map { it.text.toString() }.filter(String::isNotBlank)
        .joinToString("  ·  ").ifBlank { "Table" }
    var selected by mutableStateOf(first)
    var controls by mutableStateOf(false)
    var target by mutableStateOf<TextFieldState?>(null)
    private var previous by mutableStateOf<List<List<TextFieldState>>?>(null)
    val canUndo get() = previous != null
    val row get() = cells.indexOfFirst { selected in it }.coerceAtLeast(0)
    val column get() = cells[row].indexOf(selected).coerceAtLeast(0)
    fun words() = cells.flatMap { line -> line.map { it.text.toString() } }

    private var changedSincePaste=emptyMap<TextFieldState,String>()
    var warning by mutableStateOf("")
    val paste = TextFieldState()
    var importing by mutableStateOf(false)
    fun pasteLines() = paste.text.toString().trimEnd('\r','\n').lines().map { it.split('\t') }
    fun appendRows() {
        if (paste.text.isBlank()) return
        val incoming=pasteLines()
        val width=maxOf(columns,incoming.maxOf { it.size })
        previous=cells.toList()
        for (i in cells.indices) cells[i]=cells[i]+List(width-cells[i].size) { TextFieldState() }
        val first=cells.size
        for (line in incoming) cells.add(List(width) { TextFieldState(line.getOrNull(it).orEmpty()) })
        val before=previous.orEmpty().flatten().toSet()
        changedSincePaste=cells.flatten().filterNot { it in before }.associateWith { it.text.toString() }
        warning=""
        target=cells[first].first()
        paste.setTextAndPlaceCursorAtEnd("")
        importing=false
    }

    fun tab(back: Boolean): Boolean {
        val at = row * columns + column + if (back) -1 else 1
        if (at < 0) return false
        if (at == cells.size * columns) addRow()
        target = cells[at / columns][at % columns]
        return true
    }

    fun addRow(at: Int = cells.size) {
        previous = null
        val line = List(columns) { TextFieldState() }
        cells.add(at.coerceIn(1,cells.size),line)
        target = line.first()
    }

    fun addColumn() {
        previous = null
        val index = column + 1
        val y = row
        for (i in cells.indices) cells[i] = cells[i].toMutableList().apply { add(index, TextFieldState()) }
        target = cells[y][index]
    }

    fun move(byRow: Boolean, distance: Int) {
        val from = if (byRow) row else column
        val to = from + distance
        if (byRow && (from == 0 || to !in 1..cells.lastIndex)) return
        if (!byRow && to !in 0 until columns) return
        previous = cells.toList()
        if (byRow) cells.add(to,cells.removeAt(from))
        else for (i in cells.indices) cells[i] = cells[i].toMutableList().apply { add(to,removeAt(from)) }
        target = selected
    }

    fun remove(byRow: Boolean) {
        val y = row
        val x = column
        if (byRow && (y == 0 || cells.size <= 2) || !byRow && columns <= 1) return
        previous = cells.toList()
        if (byRow) cells.removeAt(y)
        else for (i in cells.indices) cells[i] = cells[i].toMutableList().apply { removeAt(x) }
        selected = cells[minOf(y,cells.lastIndex)][minOf(x,columns-1)]
        target = selected
    }

    fun undo() {
        val old = previous ?: return
        previous = null
        val keep=old.flatten().toSet()
        if (cells.flatten().any { it !in keep && changedSincePaste[it]?.let { original -> original!=it.text.toString() }==true }) {
            warning="Kept the cells you edited after importing."
            return
        }
        cells.clear()
        cells.addAll(old)
        if (selected !in keep) selected=cells.first().first()
        target = selected
    }
}

@Composable
internal fun TableBlock(b: NoteBlock, p: JournalPage) {
    val grid = checkNotNull(b.table)
    Column(Modifier.padding(vertical=10.dp).fillMaxWidth()) {
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val width = maxOf(140.dp, maxWidth / grid.columns)
            Column(Modifier.horizontalScroll(rememberScrollState())) {
                grid.cells.forEachIndexed { y, line ->
                    Row(Modifier.background(if (y == 0) ink.copy(.08f) else Color.Transparent)) {
                        line.forEachIndexed { x, field ->
                            key(field) {
                                val requester = remember { FocusRequester() }
                                val label = if (y == 0) when (x) {
                                    0 -> "Claim"
                                    1 -> "Evidence"
                                    else -> "Column " + (x+1)
                                } else "Cell $y, "+(x+1)
                                if (grid.target === field) LaunchedEffect(field) {
                                    requester.requestFocus()
                                    grid.target = null
                                }
                                val active = p.draft.active === b && grid.selected === field
                                BasicTextField(field, Modifier.width(width).heightIn(min = 46.dp)
                                    .border(1.dp, if (active) gold.copy(.6f) else hairline)
                                    .focusRequester(requester)
                                    .onFocusChanged {
                                        if (it.isFocused) {
                                            grid.selected = field
                                            p.draft.active = b
                                        }
                                    }.onPreviewKeyEvent {
                                        when {
                                            it.type != KeyEventType.KeyDown || field.composition != null -> false
                                            it.key == Key.Tab -> grid.tab(it.isShiftPressed)
                                            it.key == Key.Enter && (it.isCtrlPressed || it.isMetaPressed) -> {
                                                grid.addRow(y + 1)
                                                true
                                            }
                                            else -> false
                                        }
                                    }.semantics { contentDescription = label }.padding(12.dp),
                                    textStyle=TextStyle(ink,16.sp,fontFamily=wp.ui,
                                        fontWeight=if (y==0) FontWeight.Medium else FontWeight.Normal),
                                    cursorBrush=SolidColor(gold),decorator={ inner ->
                                        Box {
                                            if (field.text.isEmpty()) ThreadTitle(if(y==0) label else "…",16,color=dim)
                                            inner()
                                        }
                                    })
                            }
                        }
                    }
                }
            }
        }
        Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically) {
            Link(WpIcons.plus,"Add row",false) { grid.addRow() }
            Spacer(Modifier.weight(1f))
            if (grid.canUndo) Button(WpIcons.rotateCcw,"Undo table change",flat=true) { grid.undo() }
            Button(if (grid.controls) WpIcons.x else WpIcons.layoutGrid,
                if (grid.controls) "Close table tools" else "Table tools",flat=true) {
                p.draft.active = b
                grid.controls = !grid.controls
            }
        }
        if (grid.controls) {
            for (rows in listOf(false,true)) {
                val at = if (rows) grid.row else grid.column
                val last = if (rows) grid.cells.lastIndex else grid.columns - 1
                val start = if (rows) 1 else 0
                val label = if (rows) "row" else "column"
                Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically) {
                    ThreadTitle(when {
                        !rows -> "Column "+(at+1)
                        at == 0 -> "Header"
                        else -> "Row $at"
                    },15,modifier=Modifier.weight(1f),color=gold)
                    if (at > start) Button(if(rows) WpIcons.arrowUp else WpIcons.chevronLeft,
                        "Move $label earlier",flat=true) { grid.move(rows,-1) }
                    if (at >= start && at < last) Button(if(rows) WpIcons.arrowDown else WpIcons.chevronRight,
                        "Move $label later",flat=true) { grid.move(rows,1) }
                    if (at >= start && last > start) Button(WpIcons.minus,"Remove $label",flat=true) { grid.remove(rows) }
                    Button(WpIcons.plus,if(rows) "Insert row below" else "Add column",flat=true) {
                        if(rows) grid.addRow(at+1) else grid.addColumn()
                    }
                }
            }
            Link(if (grid.importing) WpIcons.x else WpIcons.plus, if (grid.importing) "Cancel paste" else "Paste rows",false) {
                grid.importing=!grid.importing
            }
            if (grid.importing) {
                Field(grid.paste,"Paste spreadsheet cells",5,WpIcons.layoutGrid)
                WpText("Each line adds a row. Tabs separate columns. Existing cells stay in place.",15f,wp.colors.text2)
                if (grid.paste.text.isNotBlank()) {
                    val count=grid.pasteLines().size
                    ChoicePill(if (count==1) "Append 1 row" else "Append $count rows",solid=true) { grid.appendRows() }
                }
            }
            if (grid.warning.isNotEmpty()) Link(WpIcons.x,grid.warning,false) { grid.warning="" }
        }
    }
}
