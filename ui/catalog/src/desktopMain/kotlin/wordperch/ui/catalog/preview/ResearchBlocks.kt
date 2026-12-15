package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.key.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

/** Local stand-ins for native interactive answer components. Keep references separate from
 * the editor's own words and preserve a readable representation for every view. */
internal class ResearchItem(pages: List<JournalPage>, initial: String, val thread: Int = -1) {
    var guide by mutableStateOf<JournalPage?>(null)
    var mode by mutableStateOf(initial)
    var index by mutableIntStateOf(0)
    var plain by mutableStateOf(false)
    var expanded by mutableStateOf(false)
    val caption = TextFieldState()
    val name get() = caption.text.toString().ifBlank { mode }
    val sources = pages.distinct().toMutableStateList()
    val annotations = sources.map { TextFieldState() }.toMutableStateList()
    val relations = sources.map { TextFieldState("Connects to") }
    val edges = sources.indices.drop(1).map { IdeaEdge(sources.first(),sources[it],relations[it]) }.toMutableStateList()
    var removed by mutableStateOf<IdeaEdge?>(null)
    val tree get() = sources.size <= 4 && edges.size == sources.size-1 &&
        edges.indices.all { edges[it].from === sources.first() && edges[it].to === sources[it+1] && edges[it].label === relations[it+1] }

    fun connect(from: JournalPage, to: JournalPage, label: String): Boolean {
        if (from !in sources || from === to || label.isBlank()) return false
        if (edges.any { it.from === from && it.to === to && it.label.text.toString().equals(label.trim(),true) }) return false
        if (to !in sources) {
            sources.add(to)
            annotations.add(TextFieldState())
        }
        edges.add(IdeaEdge(from, to, TextFieldState(label.trim())))
        removed = null
        return true
    }
    fun disconnect(edge: IdeaEdge) {
        if (edges.remove(edge)) removed = edge
    }
    fun restoreEdge() {
        removed?.let { edges.add(it) }
        removed = null
    }
    fun words() = listOf(mode, name) + edges.map { it.label.text.toString() } + annotations.map { it.text.toString() } +
        sources.flatMap { listOf(it.name, it.source, it.text.text.toString()) }
}
private val visualTypes = listOf("Comparison","Timeline","Idea map")
internal fun JournalPage.embed(pages: List<JournalPage>, mode: String, thread: Int = -1): ResearchItem {
    val item = ResearchItem(pages,mode,thread)
    for (page in pages) if (page !in links && page !== this) links.add(page)
    insert(NoteBlock("Research").apply { research=item })
    return item
}

@Composable
internal fun ResearchMenu(c: Conversation) {
    val n = c.journey.journal
    val query = rememberTextFieldState()
    val chosen = remember { mutableStateListOf<JournalPage>() }
    var mode by remember { mutableStateOf(visualTypes.first()) }
    Row(Modifier.horizontalScroll(rememberScrollState()),horizontalArrangement=Arrangement.spacedBy(6.dp)) {
        for (type in visualTypes) ChoicePill(type,solid=mode==type) { mode=type }
    }
    WpText(when(mode) {
        "Timeline" -> "Choose events in the order you want to tell the story."
        "Idea map" -> "Choose a central idea, then the notes around it."
        else -> "Choose two or more notes to read side by side."
    },16f,wp.colors.text2,Modifier.padding(vertical=8.dp))
    chosen.forEachIndexed { i, page ->
        Row(verticalAlignment=Alignment.CenterVertically) {
            ThreadTitle((i+1).toString()+"   "+page.name,16,modifier=Modifier.weight(1f),color=gold)
            if (i>0) Button(WpIcons.arrowUp,"Move source up "+(i+1),flat=true) { chosen.add(i-1,chosen.removeAt(i)) }
            Button(WpIcons.x,"Remove "+page.name,flat=true) { chosen.remove(page) }
        }
    }
    if(chosen.size>=2) ChoicePill("Insert "+mode.lowercase(),solid=true) {
        n.current.embed(chosen.toList(),mode)
        n.panel=null
    }
    if (mode=="Idea map" || chosen.size<6) {
        Field(query,"Find a source")
        val available=n.library.filter { page -> page !== n.current && page !in chosen &&
            page.searchable().any { it.contains(query.text.trim(),true) } }
        if (available.isEmpty()) Prose("No matching sources.")
        for (page in available.take(10)) Option(page.name,page.location,WpIcons.plus) { chosen.add(page) }
    }
}

@Composable
internal fun ResearchBlock(c: Conversation, b: NoteBlock, item: ResearchItem) {
    val n = c.journey.journal
    val p = n.current
    val entries = item.sources
    fun focus() { p.draft.active = b }
    @Composable fun source(index: Int, modifier: Modifier, compact: Boolean = false) {
        val entry = entries[index]
        Column(modifier,verticalArrangement=Arrangement.spacedBy(6.dp)) {
            Row(Modifier.fillMaxWidth().action("Read "+entry.name,shape) {
                focus(); n.desk.passage=entry; n.sources=true
            }.padding(vertical=6.dp),verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(10.dp)) {
                if (!compact && !entry.loose) Jacket(entry.book,32)
                Column(Modifier.weight(1f)) {
                    if (!compact) ThreadTitle(entry.name,17,FontWeight.Medium)
                    ThreadTitle(if(entry.source.isNotBlank()) entry.sourceLocation else entry.location,14,color=gold)
                }
                WpIconView(WpIcons.chevronRight,16f,dim)
            }
            val line = entry.source.ifBlank { entry.text.text.toString() }
            WpText(if (entry.source.isBlank()) "Personal note" else "Book passage",14f,dim)
            WpText(line.ifBlank { "No text yet" },18f,ink,book=true,lineHeight=1.44f)
            if (item.plain) Prose(item.annotations[index].text.toString())
            else Box(Modifier.onFocusChanged { if(it.hasFocus) focus() }.focusGroup()) {
                PaperField(item.annotations[index],false)
            }
            if (item.expanded && entry.source.isNotEmpty() && entry.text.text.isNotBlank())
                WpText("Note   "+entry.text.text,16f,wp.colors.text2)
        }
    }
    Column(Modifier.fillMaxWidth().padding(vertical=12.dp),verticalArrangement=Arrangement.spacedBy(8.dp)) {
        Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
        Row(verticalAlignment=Alignment.CenterVertically) {
            BasicTextField(item.caption,Modifier.weight(1f).onFocusChanged { if(it.isFocused) focus() }
                .semantics { contentDescription="Research title" },cursorBrush=SolidColor(gold),
                textStyle=TextStyle(ink,23.sp,fontFamily=wp.book),
                decorator={ inner -> Box { if(item.caption.text.isBlank()) WpText(item.mode,23f,ink,book=true);inner() } })
            Button(if(item.plain) WpIcons.layoutGrid else WpIcons.type,if(item.plain) "Interactive view" else "Text view",flat=true) {
                focus();item.plain=!item.plain
            }
            Button(if(item.expanded) WpIcons.x else expand,if(item.expanded) "Hide original notes" else "Show original notes",flat=true) {
                focus();item.expanded=!item.expanded
            }
        }
        if(!item.plain) Row(Modifier.horizontalScroll(rememberScrollState()),horizontalArrangement=Arrangement.spacedBy(4.dp)) {
            for (choice in visualTypes) Box(Modifier.action(choice) { focus();item.mode=choice }.height(44.dp)
                .background(if(item.mode==choice) gold.copy(.11f) else Color.Transparent,pill)
                .padding(horizontal=12.dp),contentAlignment=Alignment.Center) {
                ThreadTitle(choice,15,color=if(item.mode==choice) gold else wp.colors.text2)
            }
        }
        if(item.plain) {
            if (item.mode=="Idea map") item.edges.forEach {
                Prose(it.from.name+"  →  "+it.label.text+"  →  "+it.to.name)
            }
            entries.indices.forEach {
                source(it,Modifier.fillMaxWidth())
            }
        } else when(item.mode) {
            "Comparison" -> BoxWithConstraints(Modifier.fillMaxWidth()) {
                val columns=if(maxWidth>=520.dp) 2 else 1
                Column(verticalArrangement=Arrangement.spacedBy(12.dp)) {
                    for (pair in entries.indices.toList().chunked(columns)) Row(horizontalArrangement=Arrangement.spacedBy(24.dp)) {
                        pair.forEach { idx -> source(idx,Modifier.weight(1f)) }
                    }
                }
            }
            "Timeline" -> {
                for ((i,entry) in entries.withIndex()) {
                    val selected = i == item.index
                    val accent = gold
                    val line = accent.copy(.36f)
                    Column(Modifier.fillMaxWidth().drawBehind {
                        val x = 13.dp.toPx()
                        val y = 24.dp.toPx()
                        if (i>0) drawLine(line,Offset(x,-8.dp.toPx()),Offset(x,y-8.dp.toPx()),1.dp.toPx())
                        if (i<entries.lastIndex) drawLine(line,Offset(x,y+8.dp.toPx()),Offset(x,size.height),1.dp.toPx())
                        drawCircle(if(selected) accent else line, (if(selected) 5 else 3).dp.toPx(),Offset(x,y))
                    }) {
                        Row(Modifier.fillMaxWidth().action("Event "+(i+1),shape) { focus();item.index=i }
                            .height(48.dp).padding(start=34.dp),verticalAlignment=Alignment.CenterVertically) {
                            ThreadTitle(entry.name,18,modifier=Modifier.weight(1f),color=if(selected) gold else ink)
                            if (!entry.loose) ThreadTitle("Ch. "+entry.chapter,14,color=dim)
                            WpIconView(if(selected) WpIcons.chevronDown else WpIcons.chevronRight,17f,dim,Modifier.padding(start=8.dp))
                        }
                        if (selected) source(i,Modifier.padding(start=34.dp),compact=true)
                    }
                }
            }
            else -> {
                if (item.tree) IdeaTree(item) { focus(); item.index=it }
                else IdeaNetwork(item) { focus(); item.index=it }
                GraphControls(n,item) { focus() }
                source(item.index,Modifier.fillMaxWidth(),compact=true)
            }
        }
        item.guide?.let { saved ->
            WpText("From Ask",14f,gold)
            PaperField(saved.text,false)
            Section("Test yourself")
            PaperField(saved.prompt.question,false)
            val guide=checkNotNull(saved.guide)
            Link(WpIcons.eye,if (guide.revealed) "Hide answer" else "Reveal answer") { guide.revealed=!guide.revealed }
            if(guide.revealed) PaperField(saved.prompt.answer,false)
        }
        if(item.thread>=0) Link(WpIcons.messageCircle,"Original conversation",false) {
            c.newAsk(); c.openSession(item.thread)
        }
        Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
    }
}


@Composable
private fun IdeaTree(item: ResearchItem, select: (Int) -> Unit) {
    val entries = item.sources
    val accent = gold
                    val line = accent.copy(.48f)
    @Composable fun node(index: Int, modifier: Modifier) {
        val selected = index == item.index
        val entry = entries[index]
        Row(modifier.heightIn(min=50.dp).background(if(selected) gold.copy(.13f) else tile,shape)
            .action("Explore "+entry.name, shape) { select(index) }.padding(horizontal=12.dp,vertical=10.dp),
            verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(9.dp)) {
            if(!entry.loose) Jacket(entry.book,25)
            ThreadTitle(entry.name,16,FontWeight.Medium,Modifier.weight(1f),color=if(selected) gold else ink)
        }
    }
    @Composable fun relationship(index: Int) {
        BasicTextField(item.relations[index],Modifier.fillMaxWidth().heightIn(min=40.dp)
            .onFocusChanged { if(it.isFocused) select(index) }.semantics { contentDescription="Relationship "+index }
            .padding(vertical=9.dp),textStyle=TextStyle(gold,15.sp,fontFamily=wp.ui,
                textAlign=androidx.compose.ui.text.style.TextAlign.Center),cursorBrush=SolidColor(gold))
    }
    BoxWithConstraints(Modifier.fillMaxWidth().padding(vertical=10.dp)) {
        val count=entries.size-1
        if(count<=3 && maxWidth >= (count*192).dp) {
            Column(horizontalAlignment=Alignment.CenterHorizontally) {
                node(0,Modifier.widthIn(max=260.dp).fillMaxWidth())
                Canvas(Modifier.fillMaxWidth().height(32.dp)) {
                    for (i in 1..count) {
                        val x=size.width*(i-.5f)/count
                        val path=Path().apply {
                            moveTo(center.x,0f)
                            cubicTo(center.x,size.height*.8f,x,size.height*.2f,x,size.height)
                        }
                        drawPath(path,if(item.index==i) accent else line,style=androidx.compose.ui.graphics.drawscope.Stroke(1.5.dp.toPx()))
                    }
                }
                Row(Modifier.fillMaxWidth()) {
                    for (i in 1..count) Column(Modifier.weight(1f).padding(horizontal=5.dp),horizontalAlignment=Alignment.CenterHorizontally) {
                        relationship(i)
                        node(i,Modifier.fillMaxWidth())
                    }
                }
            }
        } else {
            Column {
                node(0,Modifier.fillMaxWidth())
                for (i in 1..count) Column(Modifier.fillMaxWidth().drawBehind {
                    val x=16.dp.toPx()
                    val y=size.height-29.dp.toPx()
                    drawLine(line,Offset(x,0f),Offset(x,if(i==count) y else size.height),1.dp.toPx())
                    drawLine(line,Offset(x,y),Offset(36.dp.toPx(),y),1.dp.toPx())
                    drawCircle(if(item.index==i) accent else line,3.dp.toPx(),Offset(x,y))
                }.padding(start=36.dp)) {
                    relationship(i)
                    node(i,Modifier.fillMaxWidth())
                }
            }
        }
    }
}
