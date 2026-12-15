package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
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
private data class Entry(val label: String,val detail: String,val source: Int,val person: Int)
private val lore = listOf(
    Entry("River gate","The last crossing before high tide. Jory keeps watch here long after his shift has ended.",1,1),
    Entry("Harbour map","A map and a clock. Each line marks an hour until the gate closes. Elin taught Mara how to use it.",0,2),
    Entry("Gate key","Mara leaves it in Jory’s hand as the water rises. Who gave it to Mara hasn’t been revealed yet.",2,0)
)

@Composable
internal fun BookExplorer(c: Conversation, stop: Stop) {
    val s = c.study
    val split = view.wide || view.short
    val id = stop.index
    val page = stop.page
    val tint = canvas
    val motion = !wp.reduceMotion
    val inset = if (wp.isTv) 54.dp else gutter
    CompositionLocalProvider(LocalTarget provides wp.isTv) {
        key(stop) {
            val reveal = remember { Animatable(if (motion) 0f else 1f) }
            LaunchedEffect(Unit) { if (motion) reveal.animateTo(1f,tween(285)) }
            Box(Modifier.fillMaxSize().background(tint).graphicsLayer { alpha=reveal.value }) {
                Box(Modifier.fillMaxSize().graphicsLayer { alpha = .65f }) { CoverLight(c.journey.book, false) }
                Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal=inset)) {
                    Top(c,if (page == ENCYCLOPEDIA) "Library" else "Book explorer") {
                        if (page != ENCYCLOPEDIA) Button(WpIcons.users,"Browse all",size=if (wp.isTv) 64 else 44) {
                            s.browse()
                        }
                        Button(WpIcons.x,"Close explorer",size=if (wp.isTv) 64 else 44) { s.close() }
                    }
                    Box(Modifier.fillMaxWidth().weight(1f),Alignment.Center) {
                        if (page == BOND && split) {
                            Row(Modifier.fillMaxWidth(),horizontalArrangement=Arrangement.spacedBy(gap*2),verticalAlignment=Alignment.CenterVertically) {
                                Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical=gap*.6f)) { Relations(s,id) }
                                Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical=gap)) {
                                    Evidence(c,id)
                                }
                            }
                        } else Column(Modifier.widthIn(max=if (page==ENCYCLOPEDIA) pageWidth else if (wp.isTv) 1140.dp else 700.dp).fillMaxWidth()
                            .verticalScroll(rememberScrollState()).padding(vertical=gap*.5f)) {
                            when(page) {
                                ENCYCLOPEDIA -> Index(s)
                                BIO -> {
                                    Biography(s,id)
                                    Link(WpIcons.sparkles,"Brainstorm together") {
                                        c.brainstorm(Place.IDEAS)
                                        if (id!=0) c.lab.go(Place.KINSHIP,family=id==2)
                                    }
                                }
                                BOND -> { Relations(s,id); Evidence(c,id) }
                                ENTRY -> {
                                    val entry=lore[id]
                                    Heading("Story guide   ·   Through Chapter 7",entry.label,entry.detail)
                                    Cite(s,entry.source,true)
                                    Spacer(Modifier.height(gap))
                                    PersonLink(s,entry.person)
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
private fun Index(s: StudySession) {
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
    cast.forEachIndexed { i,id -> PersonLink(s,id,i==0) }
    items.forEachIndexed { i,id ->
        val entry=lore[id]
        Row(Modifier.fillMaxWidth().action(entry.label,shape,i==0 && cast.isEmpty()) { s.show(ENTRY,id) }.padding(vertical=gap*.52f),
            verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(gap)) {
            WpText(entry.label,bodySize*1.15f,ink,Modifier.weight(1f),book=true)
            WpIconView(WpIcons.chevronRight,meta,dim)
        }
    }
}

@Composable
internal fun PersonLink(s: StudySession,id: Int,first: Boolean=false) {
    val p = people[id]
    Row(Modifier.fillMaxWidth().action(p.name,shape,first) { s.show(BIO,id) }.padding(vertical=gap*.52f),
        verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(gap)) {
        PersonBadge(p.mark, if (wp.isTv) 114.dp else 70.dp)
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
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap)) {
        PersonBadge(person.mark, when { wp.isTv -> 142.dp; view.split -> 94.dp; else -> 68.dp })
        Column(Modifier.weight(1f)) {
            WpText(person.role,meta,gold,weight=FontWeight.Medium)
            WpText(person.name,titleSize*1.49f,ink,Modifier.padding(vertical=gap*.23f),book=true,lineHeight=1.08f)
        }
    }
    WpText("AI biography   ·   Through Chapter 7",meta,dim,Modifier.padding(top = 8.dp))
    Spacer(Modifier.height(gap*.75f))
    WpText(lives[id],bodySize*1.08f,ink,lineHeight=1.48f)
    Spacer(Modifier.height(gap))
    Row(horizontalArrangement=Arrangement.spacedBy(gap*.5f)) {
        Action(WpIcons.users,"Relationships",true) { s.chooseBond(id==2) }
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
    Spacer(Modifier.height(gap*.5f))
    Item("Gate key",icon=WpIcons.bookOpen) { s.show(ENTRY,2) }
}
