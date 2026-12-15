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
import kotlinx.coroutines.flow.first

import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInParent

@Composable
internal fun DocumentBlock(c: Conversation, p: JournalPage, b: NoteBlock, index: Int) {
    val n = c.journey.journal
    val d = p.draft
    val viewTarget = remember { BringIntoViewRequester() }
    val still = wp.reduceMotion
    val shortResearch = view.short && b.kind == "Research"
    val researchHeader = with(androidx.compose.ui.platform.LocalDensity.current) { 122.dp.roundToPx() }
    var start by remember { mutableIntStateOf(-1) }
    val input = remember { FocusRequester() }
    val arranging = c.journey.organizing
    val number = if (b == d.first) "opening" else (p.parts.indexOf(b)+1).toString()
    val label = b.kind + " " + number
    val active = b === d.active
    if (b.writable && '\n' in b.text.text && b.text.composition == null) {
        LaunchedEffect(b.text.text.toString(), b.text.selection) {
            kotlinx.coroutines.delay(220)
            p.splitLines(b)
        }
    }
    val match = d.match.isNotBlank() && b.words().any { it.contains(d.match,true) }
    LaunchedEffect(d.jumpId) {
        if (d.target == b) {
            if (d.focus && b.writable) input.requestFocus()
            if (b.kind == "Research" || b.kind == "Table") {
                // The whole component may exceed the available height. Reveal its beginning.
                val y = snapshotFlow { start }.first { it >= 0 }
                val top = if (shortResearch) y + researchHeader
                    else (y - p.scroll.viewportSize / 14).coerceAtLeast(0)
                if (still) p.scroll.scrollTo(top) else p.scroll.animateScrollTo(top)
            } else viewTarget.bringIntoView()
            d.target=null
            d.focus=false
        }
    }
    Column(Modifier.fillMaxWidth().bringIntoViewRequester(viewTarget)
        .onGloballyPositioned { start = it.positionInParent().y.toInt().coerceAtLeast(0) }
        .padding(start=(b.depth*18).dp)
        .background(if (match || active && arranging) gold.copy(.085f) else Color.Transparent,shape)) {
        if (arranging) Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically) {
            ThreadTitle((index+1).toString()+"   "+b.kind,14,modifier=Modifier.weight(1f),color=gold)
            if (index>0) Button(WpIcons.arrowUp,"Move up "+label,flat=true) { p.move(b,-1) }
            if (index<p.parts.size) Button(WpIcons.arrowDown,"Move down "+label,flat=true) { p.move(b,1) }
            if (b != d.first) Button(WpIcons.minus,"Remove "+label,flat=true) { p.removeBlock(b) }
        }
        Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.Top) {
            if (b.kind=="Heading" && !arranging && p.section(b).isNotEmpty()) {
                Button(if (b.folded) WpIcons.chevronRight else WpIcons.chevronDown,
                    (if (b.folded) "Expand " else "Collapse ")+b.label,flat=true,glyph=17) { p.fold(b) }
            }
            if (b.kind=="Checklist") Button(if (b.checked) WpIcons.circleCheck else WpIcons.square,
                (if (b.checked) "Uncheck " else "Check ")+label, flat=true,glyph=19) { b.checked = !b.checked }
            if (b.kind=="List") WpText("•",20f,gold,Modifier.padding(horizontal=10.dp,vertical=7.dp))
            if (b.kind=="Callout") Spacer(Modifier.padding(top=10.dp,end=12.dp).width(3.dp).height(24.dp).background(gold,pill))
            Box(Modifier.weight(1f)) {
                when (b.kind) {
                    "Passage" -> {
                        val source = b.citation ?: p
                        Quote(source.sourceLocation,source.source) {
                            n.desk.passage=source
                            n.sources=true
                        }
                    }
                    "Link to note" -> b.linked?.let { page ->
                        val destination=b.destination?.takeIf { it in page.order }
                        Link(WpIcons.link,page.name + (destination?.let { "  /  "+it.label } ?: "")) {
                            c.openNote(page,linked=true)
                            if (destination!=null) { page.reveal(destination); page.draft.jump(destination) }
                        }
                    }
                    "Link to character" -> Link(WpIcons.users,"Mara’s biography") { c.study.show(StudyPage.BIO) }
                    "Divider" -> Spacer(Modifier.padding(vertical=14.dp).fillMaxWidth().height(1.dp).background(hairline))
                    "Table" -> TableBlock(b,p)
                    "Research" -> b.research?.let { ResearchBlock(c,b,it) }
                    else -> {
                        val head = b.kind == "Heading"
                        val size = if (head) bodySize+8 else bodySize+2
                        val word = when(b.kind) {
                            "Checklist" -> "To do"
                            "Heading" -> "Heading"
                            "Callout" -> "Key idea"
                            "List" -> "List item"
                            else -> "Write a thought…"
                        }
                        BasicTextField(b.text, Modifier.fillMaxWidth().focusRequester(input).semantics { contentDescription = label }
                            .onFocusChanged {
                                if (it.isFocused) { d.active=b; d.typing=true;d.match="" }
                                else if (active) d.typing=false
                            }.onPreviewKeyEvent { key ->
                                if (key.type!=KeyEventType.KeyDown || key.isShiftPressed || b.text.composition!=null) false
                                else when (key.key) {
                                    Key.Enter -> {
                                        if (b.text.text.isEmpty() && b.kind != "Paragraph") b.kind = "Paragraph"
                                        else {
                                            b.text.edit {
                                                val at = selection.min
                                                replace(at, selection.max, "\n")
                                                selection = TextRange(at + 1)
                                            }
                                            p.splitLines(b)
                                        }
                                        true
                                    }
                                    Key.Backspace -> p.joinPrevious(b)
                                    else -> false
                                }
                            }.padding(vertical=if(head) 13.dp else 8.dp),
                            textStyle=TextStyle(if (b.checked) dim else ink,size.sp,fontFamily=if(head) wp.book else wp.ui,
                                lineHeight=(size*1.48f).sp, textDecoration=if (b.checked) androidx.compose.ui.text.style.TextDecoration.LineThrough else null),
                            cursorBrush=SolidColor(gold),decorator={ inner ->
                                Box { if (b.text.text.isEmpty()) WpText(word,size,dim,book=head); inner() }
                            })
                    }
                }
            }
        }
    }
}

@Composable
private fun TableBlock(b: NoteBlock,p: JournalPage) {
    Column(Modifier.padding(vertical=10.dp).fillMaxWidth()) {
        @Composable fun cells(a: TextFieldState,z: TextFieldState, i: Int) {
            Row(Modifier.fillMaxWidth().background(if (i == 0) ink.copy(.08f) else Color.Transparent)
                .border(1.dp,hairline),verticalAlignment = Alignment.CenterVertically) {
                listOf(a,z).forEachIndexed { column,f ->
                    val hint=if(i==0) listOf("Claim","Evidence")[column] else "Cell $i, "+(column+1)
                    BasicTextField(f,Modifier.weight(1f).onFocusChanged { if (it.isFocused) p.draft.active=b }
                        .semantics { contentDescription=hint }.padding(12.dp),
                        textStyle=TextStyle(ink,16.sp,fontFamily=wp.ui,fontWeight=if (i==0) FontWeight.Medium else FontWeight.Normal),
                        cursorBrush=SolidColor(gold),decorator={ inner ->
                            Box { if(f.text.isEmpty()) ThreadTitle(if(i==0) hint else "…",16,color=dim);inner() }
                        })
                }
                if(i>0) Button(WpIcons.minus,"Remove row $i",flat=true) { b.rows.removeAt(i-1) }
                else Spacer(Modifier.width(44.dp))
            }
        }
        cells(b.text,b.column,0)
        b.rows.forEachIndexed { index,pair -> key(pair) { cells(pair.first,pair.second,index+1) } }
        Link(WpIcons.plus,"Add row",false) { b.rows.add(TextFieldState() to TextFieldState()) }
    }
}
