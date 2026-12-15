package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

@Composable
internal fun IdeaVisual(lab: Brainstorm, f: IdeaFrame, art: Boolean) {
    val space=gap*.53f
    Column(Modifier.fillMaxWidth(),verticalArrangement=Arrangement.spacedBy(space)) {
        when(f.page) {
            IDEAS, HANDSET, LIVEVOICE, KINSHIP -> Constellation(lab,f,art)
            THREADLINE -> EventLine(lab,art)
            FORK -> Branches(lab,art)
            CONTRAST -> listOf(0,3).forEach { i ->
                Row(Modifier.fillMaxWidth().action(sources[i].label,shape) { lab.go(PROOF,proof=i) }.frost(shape).padding(gap),
                    verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(gap)) {
                    Jacket(i,if (wp.isTv) 110 else if (view.split) 81 else 54)
                    Column(Modifier.weight(1f)) {
                        WpText(sources[i].label,meta,accent)
                        WpText(if (i==0) "“One hour for each line,” she said." else sources[i].passage,
                            bodySize,ink,Modifier.padding(top=6.dp),book=true,lineHeight=1.28f)
                    }
                }
            }
            RESEARCH -> {
                if (art) Art(3,Modifier.fillMaxWidth().height(if (view.split) 206.dp else 116.dp).clip(shape))
                Item("Preview one search","Fictional result only",WpIcons.search,true) { lab.go(FINDINGS) }
                Link(WpIcons.x,"Keep it in my books") { lab.back() }
            }
            FINDINGS, ANCHOR_IDEA, UNAVAILABLE, PROOF -> {
                val i=referenceFor(f)
                val evidence=sources.getOrNull(i) ?: EvidenceLine(lab.origin,lab.quote)
                Column(Modifier.fillMaxWidth().frost(shape).padding(gap*1.1f)) {
                    WpIconView(WpIcons.textQuote,bodySize*1.5f,gold)
                    Spacer(Modifier.height(gap*.55f))
                    WpText(evidence.passage,if (view.short) 18f else bodySize*1.26f,ink,book=true,lineHeight=1.36f)
                    WpText(evidence.label,meta,accent,Modifier.padding(top=gap))
                }
                if (f.page==PROOF) ChoicePill("Return",true,true,WpIcons.chevronLeft) { lab.back() }
            }
            SIMULATE, CRITIQUE -> Membership(lab,f)
            MANUSCRIPT -> Proposal(lab)
            SLIDES -> Presentation(lab,f,art)
            LESSON -> {
                val model=lab.modelContext
                val options=if (model) listOf("80 members","81 members","90 members")
                    else listOf("The watch bells","The tide lines","The ferry lights")
                options.forEachIndexed { i,name ->
                    Item(name,first=false,checked=if (f.choice<0) false else i==f.choice) { lab.change(f.copy(choice=i)) }
                }
                if (f.choice>=0) Prose(when {
                    f.choice!=1 -> if (model) "Try again. The second month starts with 90 members." else "Try again. Think of the lines on the map."
                    model -> "Exactly. Ten percent of 90 is nine. The club keeps 81 members."
                    else -> "Exactly. Each line on the map stands for one hour."
                })
            }
            DISCOVERIES -> {
                if (lab.saved.isEmpty()) {
                    Prose("Save a discovery with the bookmark at the top of a conversation.")
                    ChoicePill("Explore a story",true,true) { lab.go(IDEAS) }
                }
                lab.saved.forEachIndexed { i,item ->
                    Row(verticalAlignment=Alignment.CenterVertically) {
                        Box(Modifier.weight(1f)) {
                            Item(item.title,item.path.size.toString()+" steps   ·   "+item.origin,WpIcons.bookmark,i==0) {
                                lab.reopen(item)
                            }
                        }
                        Button(WpIcons.trash2,"Remove "+item.title,flat=true) { lab.removing=i;lab.tray=Tray.REMOVE }
                    }
                }
            }
            NUDGE -> {
                listOf("Off","Only when I ask","When I pause").forEachIndexed { i,mode ->
                    Item(mode,first=i==lab.suggestionMode,checked=i==lab.suggestionMode) {
                        lab.suggestionMode=i
                        lab.dismissed=false
                    }
                }
                if (lab.suggestionMode==2 && !lab.dismissed) {
                    Section("After a pause")
                    Item("A connection in A World of Tides","Compare two passages",WpIcons.bookOpen) { lab.go(CONTRAST) }
                    Link(WpIcons.x,"Dismiss") { lab.dismissed=true }
                }
            }
            else -> error("Not an exploration visual")
        }
    }
}

@Composable
private fun Constellation(lab: Brainstorm,f: IdeaFrame,art: Boolean) {
    val pair=f.page==KINSHIP
    val tv=wp.isTv
    val h=when { tv -> 525;view.short -> 205; view.wide -> 382;view.split -> 365;else -> 237 }
    val tone=accent
    val goldLine=gold
    val scale=when { tv -> 165;view.short -> 65;view.split -> 124;else -> 76 }
    val paper=canvas
    val ids=listOf(0,2,1)
    val reduced=wp.reduceMotion
    val progress=remember { Animatable(if (reduced) 1f else 0f) }
    LaunchedEffect(Unit) { if (!reduced) progress.animateTo(1f,tween(610)) }
    Box(Modifier.fillMaxWidth().height(h.dp)) {
        val zoom by animateFloatAsState(if (pair) 1f else 0f,tween(if (reduced) 0 else 440))
        fun x(id: Int): Float {
            val from=when (id) { 0 -> .5f;1 -> .79f;else -> .21f }
            return from + ((if (id==0) .26f else .74f)-from)*zoom
        }
        fun y(id: Int): Float {
            val from=if (id==0) .23f else .73f
            return from + (.44f-from)*zoom
        }
        fun visible(id: Int) = !pair || id==0 || (id==2)==f.family
        Canvas(Modifier.fillMaxSize()) {
            val center=Offset(size.width*.5f,size.height*.48f)
            repeat(3) { i -> drawCircle(tone.copy(.09f),size.minDimension*(.23f+i*.12f),center,style=Stroke(1.dp.toPx())) }
            ids.drop(1).filter(::visible).forEach { id ->
                val a=Offset(size.width*x(0),size.height*y(0))
                val b=Offset(size.width*x(id),size.height*y(id))
                val color=if (id==2) goldLine else tone
                drawLine(color.copy(.7f),a,a+(b-a)*progress.value,2.dp.toPx())
                drawCircle(color,4.dp.toPx(),(a+b)*.5f)
            }
        }
        BoxWithConstraints(Modifier.fillMaxSize()) {
            ids.filter(::visible).forEach { id ->
                val side=(scale*((if (id==0) 1.06f else 1f)+.13f*zoom)).dp
                val label=people[id].name
                val line=if (id==2) goldLine else tone
                val width=side+26.dp
                Column(Modifier.offset(maxWidth*x(id)-width/2,maxHeight*y(id)-side/2)
                    .width(width).action(label,shape) {
                        if (id==0 || pair) lab.go(THREADLINE)
                        else lab.go(KINSHIP,if (id==2) "What did Elin teach her?" else "Why trust Jory?",family=id==2)
                    },horizontalAlignment=Alignment.CenterHorizontally) {
                    Box(Modifier.size(side).border(1.5.dp,line.copy(.9f),pill).padding(5.dp).clip(pill)
                        .background(paper),Alignment.Center) {
                        if (art) Art(id,Modifier.fillMaxSize()) else WpText(label.take(1),bodySize*1.6f,ink,book=true)
                    }
                    WpText(label,bodySize,ink,weight=FontWeight.Medium)
                }
            }
        }
        if (pair) WpText(if (f.family) "Mother and daughter" else "A key entrusted",meta,gold,
            Modifier.align(Alignment.BottomCenter).padding(bottom=gap))
    }
}

@Composable
private fun EventLine(lab: Brainstorm,art: Boolean) {
    val line=accent
    val height=when { wp.isTv -> 118.dp;view.short -> 62.dp;view.split -> 89.dp;else -> 65.dp }
    Column(Modifier.fillMaxWidth(),verticalArrangement=Arrangement.spacedBy(5.dp)) {
        moments.forEachIndexed { i,m ->
            Row(Modifier.fillMaxWidth().action(m.title,shape) { lab.go(PROOF,proof=i) }
                .padding(vertical=6.dp),verticalAlignment=Alignment.CenterVertically,
                horizontalArrangement=Arrangement.spacedBy(gap*.64f)) {
                Canvas(Modifier.width(20.dp).height(height)) {
                    val delta=Offset(0f,size.height/2+10.dp.toPx())
                    if (i!=0) drawLine(line.copy(.52f),center-delta,center,1.dp.toPx())
                    if (i!=2) drawLine(line.copy(.52f),center,center+delta,1.dp.toPx())
                    drawCircle(line,5.dp.toPx())
                    drawCircle(line.copy(.28f),9.dp.toPx(),style=Stroke(1.dp.toPx()))
                }
                if (art) Art(i+3,Modifier.size(height*1.13f,height).clip(RoundedCornerShape(13.dp)))
                Column(Modifier.weight(1f)) {
                    WpText("Chapter "+m.chapter,meta,accent)
                    WpText(m.title,bodySize*1.18f,ink,book=true,lineHeight=1.19f)
                }
                WpIconView(WpIcons.chevronRight,meta,dim)
            }
        }
    }
}

@Composable
private fun Branches(lab: Brainstorm,art: Boolean) {
    val line=accent
    Column(Modifier.fillMaxWidth(),horizontalAlignment=Alignment.CenterHorizontally) {
        WpText("The watch ends",bodySize,ink,book=true)
        Canvas(Modifier.fillMaxWidth().height(gap*1.65f)) {
            for (fraction in listOf(.24f,.76f)) {
                val path=Path().apply {
                    moveTo(center.x,0f)
                    cubicTo(center.x,center.y,size.width*fraction,center.y,size.width*fraction,size.height)
                }
                drawPath(path,line.copy(.65f),style=Stroke(1.5.dp.toPx()))
            }
        }
        Row(horizontalArrangement=Arrangement.spacedBy(gap*.55f)) {
            listOf("In the book","What if?").forEachIndexed { i,label ->
                Column(Modifier.weight(1f).action(label+" branch",shape) {
                    if (i==0) lab.go(PROOF,proof=1) else lab.go(MANUSCRIPT)
                }.frost(shape)) {
                    if (art) Art(5-i,Modifier.fillMaxWidth().aspectRatio(1.56f))
                    Column(Modifier.padding(gap*.74f)) {
                        WpText(label,meta,if(i==0) accent else gold)
                        WpText(if (i==0) "Jory stays" else "Jory leaves",bodySize*1.17f,ink,book=true)
                        WpText(if (i==0) "Check the text" else "Draft a theory",meta,dim,Modifier.padding(top=6.dp))
                    }
                }
            }
        }
    }
}
