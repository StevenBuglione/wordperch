package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

/** Both chat and the book guide draw from the same reading boundary and evidence. */
internal data class Bond(val title: String, val fact: String, val reading: String, val earlier: Int,
                         val later: String, val clue: Int) {
    fun source(late: Boolean) = if (late) 2 else earlier
}

internal fun bondFor(family: Boolean) = if (family) Bond("Mara & Elin",
    "Elin taught her daughter to count the hours before the gate closes.",
    "Mara can still hear her mother’s voice in the way she counts.",
    0, "At the crossing, Mara uses the lesson from the kitchen table.",1)
else Bond("Mara & Jory",
    "Jory stays at the gate after his watch ends. Nobody asked him to.",
    "Mara may trust him because he stayed. His reason for waiting is still unknown.",
    1,"With the river rising, Mara leaves Jory in charge of the key.",2)

@Composable
internal fun Relations(s: StudySession, bond: Int, art: Boolean) {
    val tv = wp.isTv
    val family = bond == 1
    val height = when {
        tv -> 420.dp
        view.short -> 134.dp
        view.portraitTablet -> 310.dp
        view.wide -> if(view.h < 700) 222.dp else 300.dp
        small -> 166.dp
        else -> 232.dp
    }
    val matte = Color(0xff081b1f)
    val selected = if (family) 2 else 1
    Column(Modifier.fillMaxWidth(),verticalArrangement=Arrangement.spacedBy(gap*.7f)) {
        Row(Modifier.fillMaxWidth().height(height).clip(shape).background(matte)) {
            listOf(0,selected).forEachIndexed { n,id ->
                val name = people[id].name
                Box(Modifier.weight(1f).fillMaxHeight().action("Open "+name, RoundedCornerShape(8.dp)) { s.show(StudyPage.BIO,id) }) {
                    if (art) {
                        Art(id,Modifier.fillMaxSize())
                        Spacer(Modifier.matchParentSize().background(Brush.horizontalGradient(
                            if(n==0) listOf(Color.Transparent,Color.Transparent,matte)
                            else listOf(matte,Color.Transparent,Color.Transparent))))
                        Spacer(Modifier.matchParentSize().background(Brush.verticalGradient(
                            .46f to Color.Transparent,1f to matte.copy(.94f))))
                    } else WpText(name.take(1),titleSize*1.45f,gold,Modifier.align(Alignment.Center),book=true)
                    WpText(name,if(tv) 49f else if(small) 24f else 35f, Color.White,
                        Modifier.align(Alignment.BottomStart).padding(gap*.72f),book=true)
                }
            }
        }
        Row(Modifier.fillMaxWidth().glass().padding(5.dp),horizontalArrangement=Arrangement.spacedBy(6.dp)) {
            listOf("Family","Trust").forEachIndexed { n,label ->
                val active = family == (n==0)
                Box(Modifier.weight(1f).action(label,initial=active) { s.chooseBond(n==0) }
                    .background(if(active) ink else Color.Transparent,pill)
                    .heightIn(min=if(tv) 72.dp else 46.dp), Alignment.Center) {
                    WpText(label,bodySize,if(active) canvas else ink,weight=FontWeight.Medium)
                }
            }
        }
        if (!small) WpText(if(family) "Mother and daughter   ·   The harbour map" else "A shared responsibility   ·   The gate key",
            meta,wp.colors.text2)
    }
}

@Composable
internal fun Evidence(c: Conversation, bond: Int) {
    val family = bond==1
    val b = bondFor(family)
    val s = c.study
    if (!view.wide && !view.short) Spacer(Modifier.height(gap))
    WpText(b.title,titleSize,ink,book=true,lineHeight=1.14f)
    WpText("Through Chapter 7",meta,wp.colors.text2,Modifier.padding(top=6.dp,bottom=gap*.68f))
    EvidenceLineage(family,s.laterEvidence) { s.laterEvidence=it }
    Prose(if (s.laterEvidence) b.later else b.fact,book=true)
    Cite(s,b.source(s.laterEvidence))
    Spacer(Modifier.fillMaxWidth().padding(vertical=gap*.5f).height(1.dp).background(hairline))
    Section("One interpretation")
    Prose(b.reading)
    Spacer(Modifier.height(gap*.5f))
    Item(if (family) "How does Elin guide Mara?" else "Why give Jory the key?",icon=WpIcons.messageCircle) {
        c.brainstorm(Place.KINSHIP)
        c.lab.change(c.lab.frame.copy(family=family))
    }
    Spacer(Modifier.height(gap*.42f))
    Item(if(family) "Harbour map" else "Gate key", "See the object in context",WpIcons.bookOpen) {
        s.show(StudyPage.ENTRY,b.clue)
    }
}

/** An earlier moment and the latest confirmed event. Both are within the fictional chapter limit. */
@Composable
internal fun EvidenceLineage(family: Boolean, late: Boolean, choose: (Boolean) -> Unit) {
    val b = bondFor(family)
    Row(Modifier.fillMaxWidth(),horizontalArrangement=Arrangement.spacedBy(gap*.7f)) {
        for (last in listOf(false,true)) {
            val label = "Chapter "+moments[b.source(last)].chapter
            val on = last==late
            Column(Modifier.weight(1f).action(label,RoundedCornerShape(6.dp)) { choose(last) }
                .heightIn(min=if(wp.isTv) 72.dp else 50.dp),verticalArrangement=Arrangement.Center) {
                WpText(label,meta,if(on) gold else wp.colors.text2,weight=if(on) FontWeight.SemiBold else FontWeight.Normal)
                Spacer(Modifier.fillMaxWidth().padding(top=9.dp).height(if(on) 3.dp else 1.dp).background(if(on) gold else hairline))
            }
        }
    }
}
