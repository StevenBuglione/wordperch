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

import androidx.compose.ui.geometry.Offset
import kotlin.math.*

internal class IdeaEdge(val from: JournalPage, val to: JournalPage, val label: TextFieldState)

/** Identity stays attached to the note even if it's renamed or moved to another book. */
@Composable
internal fun IdeaNetwork(item: ResearchItem, select: (Int) -> Unit) {
    val pages = item.sources
    val current = pages[item.index]
    val adjacent = item.edges.filter { it.from === current || it.to === current }
    val accent = gold
    val quiet = dim
    val surface = Color(0xFF232427)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val wide = maxWidth >= 540.dp
        val mapWidth = if (wide) maxWidth*.44f else maxWidth
        val diameter = minOf(mapWidth, if (wide) 276.dp else 220.dp)
        val limit = if(diameter>=232.dp) 10 else 8
        // At library scale show a neighbourhood. The index and the full edge list stay navigable.
        val nodes = if (pages.size<=limit) pages.toList() else
            (listOf(current)+adjacent.map { if(it.from===current) it.to else it.from }).distinct().take(limit)
        val radius = (diameter-54.dp)/2
        val centers = nodes.mapIndexed { i,_ ->
            val theta = PI * (2.0*i/nodes.size - .5)
            val r = if (nodes.size==1) 0f else radius.value
            Offset(r*cos(theta).toFloat(),r*sin(theta).toFloat())
        }
        @Composable fun network() {
            Box(Modifier.size(diameter),contentAlignment=Alignment.Center) {
                Canvas(Modifier.fillMaxSize()) {
                    drawCircle(quiet.copy(.16f),radius.toPx(),style=androidx.compose.ui.graphics.drawscope.Stroke(1.dp.toPx()))
                    for (edge in item.edges.sortedBy { it in adjacent }) {
                        val a = centers.getOrNull(nodes.indexOf(edge.from)) ?: continue
                        val b = centers.getOrNull(nodes.indexOf(edge.to)) ?: continue
                        val color = if (edge in adjacent) accent.copy(.8f) else quiet.copy(.44f)
                        val unit = (b-a)/(b-a).getDistance()
                        val start = center+a*density+unit*21.dp.toPx()
                        val end = center+b*density-unit*22.dp.toPx()
                        drawLine(color,start,end,1.5.dp.toPx())
                        val cross = Offset(unit.y,-unit.x)*3.5.dp.toPx()
                        val base = end-unit*7.dp.toPx()
                        drawLine(color,end,base+cross,1.6.dp.toPx())
                        drawLine(color,end,base-cross,1.6.dp.toPx())
                    }
                }
                nodes.forEachIndexed { i,page ->
                    val id = pages.indexOf(page)
                    val active = page===current
                    Box(Modifier.offset(centers[i].x.dp,centers[i].y.dp)
                        .size(46.dp).action("Explore "+page.name,pill) { select(id) }
                        .padding(3.dp).background(if(active) accent else surface,pill)
                        .border(1.dp,if(active) accent else quiet.copy(.37f),pill), contentAlignment=Alignment.Center) {
                        ThreadTitle((id+1).toString(),16,FontWeight.Medium,color=if(active) Color.Black else ink)
                    }
                }
            }
        }
        @Composable fun legend(modifier: Modifier) {
            Column(modifier) {
                ThreadTitle((item.index+1).toString()+"   "+current.name,19,FontWeight.Medium,color=gold)
                if (adjacent.isEmpty()) Prose("No connections yet.")
                for (link in adjacent) {
                    val out = link.from === current
                    val other = if(out) link.to else link.from
                    val id = pages.indexOf(other)
                    Row(Modifier.fillMaxWidth().action("Follow "+other.name,shape) { select(id) }
                        .heightIn(min=56.dp), verticalAlignment=Alignment.CenterVertically) {
                        ThreadTitle(if(out) "→" else "←",20,color=dim)
                        Column(Modifier.weight(1f).padding(horizontal=10.dp,vertical=5.dp)) {
                            ThreadTitle(link.label.text.toString().ifBlank { "Connected" },14,color=dim)
                            ThreadTitle((id+1).toString()+"   "+other.name,16)
                        }
                        WpIconView(WpIcons.chevronRight,16f,dim)
                    }
                }
            }
        }
        if (wide) Row(verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(18.dp)) {
            network()
            legend(Modifier.weight(1f))
        } else Column(horizontalAlignment=Alignment.CenterHorizontally) {
            network()
            legend(Modifier.fillMaxWidth())
        }
    }
    if (pages.size > 8) {
        Row(Modifier.horizontalScroll(rememberScrollState())) {
            pages.forEachIndexed { i, page ->
                Box(Modifier.action("Select "+page.name,shape) { select(i) }.padding(12.dp)) {
                    ThreadTitle((i+1).toString()+"  "+page.name,15,color=if (i==item.index) gold else dim)
                }
            }
        }
    }
}

@Composable
internal fun GraphControls(n: Journal,item: ResearchItem,focus: () -> Unit) {
    val current=item.sources[item.index]
    var open by remember(item) { mutableStateOf(false) }
    val label=rememberTextFieldState()
    val query=rememberTextFieldState()
    var target by remember(current) { mutableStateOf<JournalPage?>(null) }
    var duplicate by remember(current) { mutableStateOf(false) }
    Link(if(open) WpIcons.x else WpIcons.link,if(open) "Close connections" else "Edit connections",false) {
        focus()
        open=!open
    }
    if (!open) return
    ThreadTitle("From   "+current.name,17,color=gold)
    for (edge in item.edges.filter { it.from===current || it.to===current }) key(edge) {
        Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically) {
            val other=if (edge.from===current) "To   "+edge.to.name else "From   "+edge.from.name
            Column(Modifier.weight(1f)) {
                ThreadTitle(other,15,color=dim)
                BasicTextField(edge.label,Modifier.fillMaxWidth().heightIn(min=44.dp)
                    .semantics { contentDescription="Connection "+other }.padding(vertical=10.dp),
                    textStyle=TextStyle(ink,17.sp,fontFamily=wp.ui),cursorBrush=SolidColor(gold))
            }
            Button(WpIcons.minus,"Remove connection "+other,flat=true) { item.disconnect(edge) }
        }
    }
    if (item.removed!=null) Link(WpIcons.rotateCcw,"Restore connection") { item.restoreEdge() }
    Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
    Field(label,"Relationship",icon=WpIcons.penLine)
    val destination=target
    if (destination==null) {
        Field(query,"Find a destination")
        val matches=(item.sources + n.library).distinct().filter { it!==current && it!==n.current &&
            (query.text.isBlank() || it.searchable().any { word -> word.contains(query.text.trim(),true) }) }
        if (matches.isEmpty()) Prose("No matching notes.")
        for (page in matches.take(6)) Option("Connect to "+page.name,page.location,if(page in item.sources) WpIcons.link else WpIcons.plus) {
            target=page
            duplicate=false
        }
    } else {
        Option("To   "+destination.name,"Change destination",WpIcons.chevronDown) { target=null }
        if (duplicate) Prose("This connection already exists.")
        if (label.text.isNotBlank()) ChoicePill("Add connection",solid=true) {
            duplicate=!item.connect(current,destination,label.text.toString())
            if (!duplicate) {
                if (destination !in n.current.links) n.current.links.add(destination)
                label.setTextAndPlaceCursorAtEnd("")
                query.setTextAndPlaceCursorAtEnd("")
                target=null
                open=false
            }
        }
    }
}
