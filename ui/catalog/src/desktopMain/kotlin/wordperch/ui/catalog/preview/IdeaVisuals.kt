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
            IDEAS, HANDSET, LIVEVOICE -> CharactersInContext(lab,art)
            KINSHIP -> {
                CharacterPlate(lab,f,art)
                val b = bondFor(f.family)
                if (f.evidenceOpen) {
                    EvidenceLineage(f.family,f.laterEvidence) { lab.change(f.copy(laterEvidence=it)) }
                    val id = b.source(f.laterEvidence)
                    Quote("Read Chapter " + moments[id].chapter, if(f.laterEvidence) b.later else b.fact) {
                        lab.go(PROOF,proof=id)
                    }
                    Section("One interpretation")
                    Prose(b.reading)
                }
                Link(if(f.evidenceOpen) WpIcons.minus else WpIcons.plus,if(f.evidenceOpen) "Hide evidence" else "Trace this relationship",false) {
                    lab.change(f.copy(evidenceOpen=!f.evidenceOpen))
                }
            }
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
                if (art && i in moments.indices && !view.short) {
                    Art(i + 3, Modifier.fillMaxWidth().height(when { wp.isTv -> 230.dp; view.split -> 176.dp; else -> 125.dp }).clip(shape))
                }
                Column(Modifier.fillMaxWidth().padding(vertical = gap*.6f)) {
                    WpText(evidence.passage,if (view.short) 18f else bodySize*1.26f,ink,book=true,lineHeight=1.36f)
                    if (f.page != PROOF) WpText(evidence.label,meta,accent,Modifier.padding(top=gap))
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

/** A captioned illustration from the book. A tap opens the passage behind the claim. */
@Composable
private fun CharacterPlate(lab: Brainstorm, f: IdeaFrame, art: Boolean) {
    val person = if (f.family) people[2] else people[1]
    val tv = wp.isTv
    val artId = if (f.family) 2 else 1
    val paper = if (art) Color(0xff081c1f) else tile
    val text = if (art) Color(0xfffcf6e8) else ink
    val caption = if (f.family) "Mara’s mother" else "Keeper of the gate"
    val height = when {
        tv -> 348.dp
        view.short -> 154.dp
        view.split && lab.expanded -> 254.dp
        else -> 159.dp
    }
    Box(Modifier.fillMaxWidth().height(height).action(person.name, shape) { lab.go(PROOF,proof=person.source) }
        .background(paper), Alignment.CenterStart) {
        if (art) {
            Box(Modifier.fillMaxWidth(.57f).fillMaxHeight(), Alignment.Center) {
                Art(artId, Modifier.fillMaxSize())
                Spacer(Modifier.fillMaxSize().background(Brush.horizontalGradient(
                    0f to Color.Transparent, .6f to Color.Transparent, 1f to paper)))
            }
        }
        Column(Modifier.align(Alignment.CenterEnd).fillMaxWidth(if (art) .50f else .9f)) {
            WpText(person.name, when { tv -> 73f; view.split -> 43f; else -> 33f }, text, book = true)
            WpText(caption, if (tv) 27f else 15f, text.copy(.84f), Modifier.padding(end=8.dp))
            Row(Modifier.padding(top = if (tv) 26.dp else 14.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                val accent = if (art) Color(0xffebc588) else gold
                WpText("Chapter " + moments[person.source].chapter, meta, accent)
                WpIconView(WpIcons.chevronRight, meta, accent)
            }
        }
    }
}

@Composable
private fun CharactersInContext(lab: Brainstorm, art: Boolean) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement=Arrangement.spacedBy(if (wp.isTv) 22.dp else 10.dp)) {
        for (id in listOf(2,0,1)) {
            val person = people[id]
            Column(Modifier.weight(1f).action(person.name, shape) {
                if (id == 0) lab.go(THREADLINE, "How did this unfold?")
                else lab.go(KINSHIP, if (id == 2) "Who taught her?" else "Why did Mara trust Jory?", family = id == 2)
            }) {
                if (art) Art(id, Modifier.fillMaxWidth().aspectRatio(if (view.short) 1f else .9f)
                    .clip(RoundedCornerShape(if (wp.isTv) 22.dp else 12.dp)))
                WpText(person.name, if (wp.isTv) 42f else 22f, ink, Modifier.padding(top=8.dp), book=true)
                WpText(listOf("Daughter","Gatekeeper","Mother")[id],meta,wp.colors.text2)
            }
        }
    }
}

@Composable
private fun EventLine(lab: Brainstorm, art: Boolean) {
    val tv = wp.isTv
    val height = when { tv -> 99.dp; view.short -> 49.dp; view.split -> 70.dp; else -> 56.dp }
    Column(Modifier.fillMaxWidth()) {
        moments.forEachIndexed { i, m ->
            if (i > 0) Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
            Row(Modifier.fillMaxWidth().action(m.title, RoundedCornerShape(12.dp)) { lab.go(PROOF, proof=i) }
                .padding(vertical = if (view.short) 7.dp else if (tv) 18.dp else 11.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap*.84f)) {
                if (art) Art(i+3,Modifier.size(height*1.29f,height).clip(RoundedCornerShape(10.dp)))
                Column(Modifier.weight(1f)) {
                    WpText("Chapter " + m.chapter,meta-1,wp.colors.text2)
                    WpText(m.title,bodySize*1.2f,ink,Modifier.padding(top=3.dp), book=true,lineHeight=1.14f)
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
                    if (art) Art(5-i,Modifier.fillMaxWidth().aspectRatio(if (view.split) 2.05f else 1.56f))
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
