package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.StudyPage.*
import wordperch.ui.kit.*

internal val explorerPages = setOf(ENCYCLOPEDIA,BIO,BOND,INQUIRY,ENTRY)
private val lives = listOf(
    "As a child, Mara learned to count hours in the spaces between tide lines. At the river gate, the lesson becomes a deadline. She puts the key in Jory’s hand and turns back to her map.",
    "Jory keeps watch at the river gate. His shift ends before Mara arrives, yet he waits. By the time the river rises, he’s holding the key she has entrusted to him.",
    "Elin is a mapmaker and Mara’s mother. At the kitchen table she taught her daughter a practical way to read the harbour. Years later, Mara still counts the hours in her mother’s words."
)
private val events = listOf(listOf(0,2),listOf(1,2),listOf(0,2))
private data class Finding(val title: String, val answer: String, val source: Int)
private val questionsForCast = listOf(
    Finding("Why give Jory the key?", "He waited past the end of his watch. Mara seems to trust the choice he made when he was free to leave. She never says so outright.",1),
    Finding("Was Jory following orders?", "No one asked him to stay. His reason is still open, but the text rules out a simple duty to stand watch.",1),
    Finding("How does Elin guide Mara now?", "Mara counts the hours exactly as Elin taught her. Even without Elin at the gate, her lesson shapes what Mara does next.",2),
    Finding("What does Mara see in the map?", "She sees time. Counting the lines lets her work out how long the gate will stay open. The map gives her a deadline as well as a route.",0),
    Finding("What changes for Jory?", "The watch was his job. Keeping the key is a responsibility Mara gives him personally. We haven’t seen what he does with it yet.",2),
    Finding("Why teach with a map?", "Elin turns something abstract into something Mara can count. One line for one hour is a rule a child can remember under pressure.",0)
)
private data class Entry(val label: String,val detail: String,val art: Int,val source: Int,val person: Int)
private val lore = listOf(
    Entry("River gate","The last crossing before high tide. Jory keeps watch here long after his shift has ended.",4,1,1),
    Entry("Harbour map","A map and a clock. Each line marks an hour until the gate closes. Elin taught Mara how to use it.",3,0,2),
    Entry("Gate key","Mara leaves it in Jory’s hand as the water rises. Who gave it to Mara hasn’t been revealed yet.",5,2,0)
)

@Composable
internal fun BookExplorer(c: Conversation, stop: Stop, art: Boolean) {
    val s = c.study
    val split = view.wide || view.short
    val id = stop.index
    val page = stop.page
    val wideArt = art && page in listOf(BIO,ENTRY,INQUIRY)
    val tint = canvas
    val motion = !wp.reduceMotion
    val inset = if (wp.isTv) 54.dp else gutter
    val picture = if (page == ENTRY) lore[id].art else id%3
    CompositionLocalProvider(LocalTarget provides wp.isTv) {
        key(stop) {
            val reveal = remember { Animatable(if (motion) 0f else 1f) }
            LaunchedEffect(Unit) { if (motion) reveal.animateTo(1f,tween(285)) }
            Box(Modifier.fillMaxSize().background(tint).graphicsLayer { alpha=reveal.value }) {
                if (wideArt && split) Box(Modifier.align(Alignment.CenterEnd).fillMaxHeight().fillMaxWidth(.51f)
                    .graphicsLayer { scaleX=1f+.025f*(1f-reveal.value);scaleY=scaleX }) {
                    Art(picture,Modifier.fillMaxSize())
                    Spacer(Modifier.fillMaxSize().background(Brush.horizontalGradient(
                        0f to tint,.27f to tint.copy(.19f),.65f to Color.Transparent)))
                    Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(
                        0f to tint.copy(.58f),.28f to Color.Transparent,.7f to Color.Transparent,1f to tint)))
                }
                Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal=inset)) {
                    Top(c,if (page == ENCYCLOPEDIA) "Library" else "Book explorer") {
                        if (page != ENCYCLOPEDIA) Button(WpIcons.users,"Browse all",size=if (wp.isTv) 64 else 44) {
                            s.browse()
                        }
                        Button(WpIcons.x,"Close explorer",size=if (wp.isTv) 64 else 44) { s.close() }
                    }
                    Box(Modifier.fillMaxWidth().weight(1f),if (wideArt && split) Alignment.CenterStart else Alignment.Center) {
                        if (page == BOND && split) {
                            Row(Modifier.fillMaxWidth(),horizontalArrangement=Arrangement.spacedBy(gap*2),verticalAlignment=Alignment.CenterVertically) {
                                Box(Modifier.weight(1f)) { Relations(s,id,art) }
                                Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical=gap)) {
                                    Evidence(s,id)
                                }
                            }
                        } else Column(Modifier.widthIn(max=if (page==ENCYCLOPEDIA) pageWidth else if (split && wideArt)
                            (view.w * (if (wp.isTv) .405f else .43f)).dp else 700.dp).fillMaxWidth()
                            .verticalScroll(rememberScrollState()).padding(vertical=gap*.5f)) {
                            if (wideArt && !split) {
                                Box(Modifier.fillMaxWidth().height(when { view.split -> 424.dp; view.w>=600 -> 268.dp; else -> 222.dp }).clip(shape)) {
                                    Art(picture,Modifier.fillMaxSize())
                                    Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(.58f to Color.Transparent,1f to tint.copy(.58f))))
                                }
                                Spacer(Modifier.height(gap))
                            }
                            when(page) {
                                ENCYCLOPEDIA -> Index(s,art)
                                BIO -> {
                                    Biography(s,id)
                                    Link(WpIcons.sparkles,"Brainstorm together") {
                                        c.brainstorm(Place.IDEAS)
                                        if (id!=0) c.lab.go(Place.KINSHIP,family=id==2)
                                    }
                                }
                                BOND -> { Relations(s,id,art); Evidence(s,id) }
                                ENTRY -> {
                                    val entry=lore[id]
                                    Heading("Story guide   ·   Through Chapter 7",entry.label,entry.detail)
                                    Cite(s,entry.source,true)
                                    Spacer(Modifier.height(gap))
                                    PersonLink(s,entry.person,art)
                                }
                                INQUIRY -> {
                                    val item=questionsForCast[id]
                                    Heading("AI interpretation   ·   Through Chapter 7",item.title,item.answer)
                                    Spacer(Modifier.height(gap*.7f))
                                    Cite(s,item.source,true)
                                    Spacer(Modifier.height(gap))
                                    val other=(id+3)%6
                                    Section("Follow up")
                                    Item(questionsForCast[other].title,icon=WpIcons.sparkles) { s.investigate(other) }
                                    Spacer(Modifier.height(gap*.52f))
                                    Item("Back to "+people[id%3].name,icon=WpIcons.userRound) { s.back() }
                                }
                                else -> error("Not an explorer page")
                            }
                            Spacer(Modifier.height(gap))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Index(s: StudySession, art: Boolean) {
    val tv = wp.isTv
    val query = s.lookup.text.toString().trim()
    WpText(BOOK+"    ·    Through Chapter 7",meta,gold)
    WpText("Book explorer",titleSize,ink,Modifier.padding(vertical=gap*.48f),book=true)
    if (!tv) Field(s.lookup,"Find a person, place or object")
    if (query.isEmpty()) Row(Modifier.padding(vertical=gap*.8f),horizontalArrangement=Arrangement.spacedBy(gap*.55f)) {
        listOf("People","Places","Objects").forEachIndexed { i, name ->
            val selected = s.category == i
            WpText(name,bodySize,if (selected) canvas else ink,Modifier.action(name) { s.category=i }
                .background(if (selected) ink else tile,pill).padding(horizontal=gap*.84f,vertical=gap*.59f))
        }
    } else Spacer(Modifier.height(gap))
    val cast = people.indices.filter { if (query.isEmpty()) s.category==0 else
        (people[it].name+" "+people[it].role).contains(query,true) }
    val items = lore.indices.filter { if (query.isEmpty()) s.category==(if (it==0) 1 else 2)
        else lore[it].label.contains(query,true) }
    if (cast.isEmpty() && items.isEmpty()) Prose("No matches through Chapter 7.")
    if (view.split && art && cast.isNotEmpty()) {
        Row(Modifier.fillMaxWidth(),horizontalArrangement=Arrangement.spacedBy(gap*.82f)) {
            cast.forEachIndexed { i,id ->
                val person=people[id]
                Box(Modifier.weight(1f).height(when { tv -> 478.dp; view.wide -> 339.dp; else -> 286.dp })
                    .action(person.name,shape,i==0) { s.show(BIO,id) }.clip(shape),Alignment.BottomStart) {
                    Art(id,Modifier.fillMaxSize())
                    Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(.33f to Color.Transparent,1f to Color.Black.copy(.91f))))
                    Column(Modifier.padding(gap)) {
                        WpText(person.name,titleSize*.78f,Color.White,book=true)
                        WpText(person.role,meta,Color.White.copy(.88f))
                    }
                }
            }
        }
    } else cast.forEachIndexed { i,id -> PersonLink(s,id,art,i==0) }
    items.forEachIndexed { i,id ->
        val entry=lore[id]
        Row(Modifier.fillMaxWidth().action(entry.label,shape,i==0 && cast.isEmpty()) { s.show(ENTRY,id) }.padding(vertical=gap*.52f),
            verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(gap)) {
            if (art) Art(entry.art,Modifier.size(if (tv) 167.dp else 86.dp).clip(shape))
            WpText(entry.label,bodySize*1.15f,ink,Modifier.weight(1f),book=true)
            WpIconView(WpIcons.chevronRight,meta,dim)
        }
    }
}

@Composable
private fun PersonLink(s: StudySession,id: Int,art: Boolean,first: Boolean=false) {
    val p = people[id]
    Row(Modifier.fillMaxWidth().action(p.name,shape,first) { s.show(BIO,id) }.padding(vertical=gap*.52f),
        verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(gap)) {
        if (art) Art(id,Modifier.size(if (wp.isTv) 114.dp else 82.dp).clip(pill))
        Column(Modifier.weight(1f)) {
            WpText(p.name,bodySize*1.32f,ink,book=true)
            WpText(p.role,meta,dim)
        }
        WpIconView(WpIcons.chevronRight,meta,dim)
    }
}

@Composable
private fun Biography(s: StudySession,id: Int) {
    val person=people[id]
    WpText(person.role,meta,gold,weight=FontWeight.Medium)
    WpText(person.name,titleSize*1.49f,ink,Modifier.padding(vertical=gap*.23f),book=true,lineHeight=1.08f)
    WpText("AI biography   ·   Through Chapter 7",meta,dim)
    Spacer(Modifier.height(gap*.75f))
    WpText(lives[id],bodySize*1.08f,ink,lineHeight=1.48f)
    Spacer(Modifier.height(gap))
    Row(horizontalArrangement=Arrangement.spacedBy(gap*.5f)) {
        Action(WpIcons.users,"Relationships",true) { s.show(BOND,if (id==2) 1 else 0) }
        Action(WpIcons.sparkles,"Ask") { s.investigate(id) }
    }
    Spacer(Modifier.height(gap*.65f))
    Section("Timeline")
    events[id].forEach { i ->
        Row(Modifier.fillMaxWidth().action(moments[i].title,shape) { s.show(StudyPage.PASSAGE,i) }.padding(vertical=gap*.47f),
            verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(gap*.62f)) {
            WpText("Ch. "+moments[i].chapter,meta,gold)
            WpText(moments[i].title,bodySize,ink,Modifier.weight(1f))
            WpIconView(WpIcons.bookOpen,meta+2,dim)
        }
    }
    Section("Explore further")
    listOf(id,id+3).forEach { q ->
        Item(questionsForCast[q].title,if (q in s.insights) "Saved answer" else null,WpIcons.sparkles) { s.investigate(q) }
        Spacer(Modifier.height(gap*.34f))
    }
    val entry=if (id==1) 0 else 1
    Item(lore[entry].label,icon=WpIcons.bookOpen) { s.show(ENTRY,entry) }
    Item("Gate key",icon=WpIcons.bookOpen) { s.show(ENTRY,2) }
}

@Composable
private fun Relations(s: StudySession, bond: Int, art: Boolean) {
    val tv=wp.isTv
    val edge=when { tv -> 184.dp; view.short -> 56.dp; view.wide -> 146.dp; view.split -> 112.dp; else -> 76.dp }
    val line=gold
    val muted=dim
    Column(horizontalAlignment=Alignment.CenterHorizontally) {
        WpText("Relationships",if (view.short) 26f else titleSize*.86f,ink,book=true)
        Spacer(Modifier.height(gap))
        Box(Modifier.fillMaxWidth().height(edge*2.72f)) {
            Canvas(Modifier.fillMaxSize()) {
                val r=edge.toPx()*.5f
                val root=Offset(size.width*.5f,r)
                for (i in 0..1) drawLine(if (i==bond) line else muted.copy(.55f),root,
                    Offset(size.width*(if (i==1) .19f else .81f),size.height-r),
                    (if (i==bond) 2.5.dp else 1.4.dp).toPx())
            }
            listOf(0,2,1).forEach { id ->
                val align=when(id) { 0 -> Alignment.TopCenter;2 -> Alignment.BottomStart;else -> Alignment.BottomEnd }
                val name=people[id].name
                val onPath = id==0 || (id==2)==(bond==1)
                Box(Modifier.fillMaxWidth(.38f).align(align),Alignment.Center) {
                    Box(Modifier.size(edge).action("Open "+name,pill) { s.show(BIO,id) }
                        .clip(pill).background(tile).border(2.dp,if(onPath) line else muted,pill),Alignment.Center) {
                        if (art) Art(id,Modifier.fillMaxSize())
                        if (!art) WpText(name.take(1),bodySize,ink,book=true)
                        Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().background(Color.Black.copy(.65f)).padding(bottom=4.dp),
                            Alignment.Center) { WpText(name,if (view.short) 12f else meta,Color.White) }
                    }
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(vertical=gap*.6f),horizontalArrangement=Arrangement.SpaceAround) {
            listOf(1,0).forEach { i ->
                WpText(if (i==1) "Mother" else "Confidant",meta,if (bond==i) canvas else ink,
                    Modifier.action(if (i==1) "Family" else "Trust",initial=i==bond) { s.show(BOND,i) }
                        .background(if (bond==i) ink else tile,pill).padding(horizontal=gap,vertical=gap*.56f))
            }
        }
    }
}

@Composable
private fun Evidence(s: StudySession,bond: Int) {
    val family=bond==1
    Heading(if (family) "Family   ·   Mother and daughter" else "Trust   ·   Through Chapter 7",
        if (family) "Mara & Elin" else "Mara & Jory",if (family)
            "Elin shows Mara how the lines on a harbour map mark the passing hours." else
            "Jory stays at his post after his watch ends. Later, Mara gives him the gate key.")
    Section("One interpretation")
    Prose(if (family) "At the gate, counting the hours is a way for Mara to borrow her mother’s calm."
        else "The handoff could be a sign of trust. We know what Jory did, but we don’t yet know why he waited.")
    Cite(s,if (family) 0 else 1)
    Cite(s,2)
}
