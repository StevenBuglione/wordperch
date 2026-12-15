package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*

@Composable
internal fun Connections(s: StudySession, selected: Int, illustrated: Boolean) {
    val color = gold
    val portrait = when { wp.isTv -> 136; roomy -> 110; else -> 76 }
    val line = if (wp.isTv) 66.dp else 44.dp
    val positions = listOf(2, 0, 1)
    Heading("Who’s who", "Connections")
    if (view.split) {
        Spacer(Modifier.height(gap * 2))
        RelationshipDiagram(s, selected, illustrated)
        return
    }
    Spacer(Modifier.height(gap))
    // The family line ends at Mara. The key is a story connection, not a blood relation.
    @Composable fun node(index: Int, caption: String) {
        val person = people[index]
        val shape = androidx.compose.foundation.shape.RoundedCornerShape(18.dp)
        CompositionLocalProvider(LocalTarget provides wp.isTv) {
            Row(Modifier.fillMaxWidth().action(person.name, shape, initial = index == selected) {
                s.back()
                s.show(StudyPage.PERSON, index)
            }.padding(5.dp), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(gap)) {
                Box(Modifier.size(portrait.dp).clip(pill).background(tile)
                    .then(if (index == selected) Modifier.border(3.dp, gold, pill) else Modifier), Alignment.Center) {
                    if (illustrated) Art(index, Modifier.fillMaxSize())
                    else WpText(person.name.take(1), copy, gold, book = true)
                }
                Column(Modifier.weight(1f)) {
                    WpText(person.name, copy + 3, ink, weight = FontWeight.Medium)
                    WpText(caption, meta, wp.colors.text2)
                }
                WpIconView(WpIcons.chevronRight, meta + 4, dim)
            }
        }
    }
    positions.forEachIndexed { n, id ->
        if (n > 0) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap)) {
            Canvas(Modifier.width((portrait + 10).dp).height(line)) {
                val x = size.width / 2f
                if (n == 1) drawLine(color, Offset(x, 0f), Offset(x, size.height), 2.dp.toPx())
                else repeat(5) {
                    drawLine(color, Offset(x, size.height * it / 5f), Offset(x, size.height * (it + .56f) / 5f), 2.dp.toPx())
                }
            }
            WpText(if (n == 1) "Mother and daughter" else "Entrusts the key to", meta, gold)
        }
        node(id, people[id].role)
    }
}

@Composable
internal fun Timeline(s: StudySession, id: Int) {
    val events = when (id) {
        0 -> listOf(0 to "Learns to read the tide lines", 1 to "Finds Jory still on watch", 2 to "Leaves him the key")
        1 -> listOf(1 to "Stays after his watch ends", 2 to "Takes the key from Mara")
        else -> listOf(0 to "Teaches Mara to read the map", 2 to "Mara remembers her lesson")
    }
    Heading(people[id].name + "   ·   Timeline", "So far")
    Spacer(Modifier.height(gap))
    events.forEachIndexed { n, (source, title) ->
        val shape = androidx.compose.foundation.shape.RoundedCornerShape(16.dp)
        CompositionLocalProvider(LocalTarget provides wp.isTv) {
            Row(Modifier.fillMaxWidth().action(title, shape, initial = n == 0) { s.show(StudyPage.PASSAGE, source) }
                .padding(vertical = gap * .75f, horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(gap)) {
                WpIconView(WpIcons.bookOpen, meta + 5, gold)
                Column(Modifier.weight(1f)) {
                    WpText("Chapter " + moments[source].chapter, meta, gold)
                    WpText(title, copy, ink)
                }
                WpIconView(WpIcons.chevronRight, meta, dim)
            }
        }
        if (n < events.lastIndex) Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
    }
}

internal val curiosities = listOf("Why does the map matter?", "What does the key mean?", "Why teach Mara the tides?")

@Composable
internal fun Lore(s: StudySession, index: Int) {
    val meaning = listOf(
        "The map gives Mara something the bell can’t. It tells her how much time is left before the river closes the gate.",
        "Jory chose to stay when he could have left. By giving him the key, Mara makes that private promise a shared responsibility.",
        "Elin turns an ordinary map into a clock Mara can carry. At the river, that childhood lesson becomes a way to protect Jory.",
    )
    val id = people[index].source
    Heading(people[index].name + "   ·   Interpretation", curiosities[index], meaning[index])
    Spacer(Modifier.height(gap))
    WpText("From the book", meta, gold)
    WpText(moments[id].passage, copy, ink, Modifier.padding(vertical = gap * .45f), book = true, lineHeight = 1.34f)
    Spacer(Modifier.height(gap * .5f))
    Action(WpIcons.chevronLeft, "Back to " + people[index].name, true) { s.back() }
}

@Composable
private fun RelationshipDiagram(s: StudySession, selected: Int, illustrated: Boolean) {
    val goldLine = gold
    val size = if (wp.isTv) 184.dp else 140.dp
    val names = listOf(2, 0, 1)
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        names.forEachIndexed { i, index ->
            if (i > 0) Column(Modifier.weight(1f).padding(bottom = gap * 2), horizontalAlignment = Alignment.CenterHorizontally) {
                WpText(if (i == 1) "Mother of" else "Trusts", meta, gold)
                Canvas(Modifier.fillMaxWidth().height(gap)) {
                    val end = Offset(this.size.width - 6.dp.toPx(), this.size.height * .56f)
                    val stroke = 2.dp.toPx()
                    if (i == 1) drawLine(goldLine, Offset(0f, end.y), end, stroke)
                    else repeat(12) { n ->
                        drawLine(goldLine, Offset(end.x * n / 12f, end.y), Offset(end.x * (n + .56f) / 12f, end.y), stroke)
                    }
                    for (sign in listOf(-1, 1)) drawLine(goldLine, end, end + Offset(-9.dp.toPx(), sign * 7.dp.toPx()), stroke)
                }
            }
            val name = people[index].name
            CompositionLocalProvider(LocalTarget provides wp.isTv) {
                Column(Modifier.action(name, androidx.compose.foundation.shape.RoundedCornerShape(25.dp), initial = selected == index) {
                    s.back()
                    s.show(StudyPage.PERSON, index)
                }.padding(14.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Box(Modifier.size(size).clip(pill).background(tile), Alignment.Center) {
                        if (illustrated) Art(index, Modifier.fillMaxSize())
                        else WpText(name.take(1), copy * 1.45f, gold, book = true)
                    }
                    WpText(name, copy + 3, ink, Modifier.padding(top = gap * .5f), book = true)
                }
            }
        }
    }
    Spacer(Modifier.height(gap))
    WpText("Elin taught Mara to read the tides. Mara trusts Jory with the gate key.", copy, wp.colors.text2, lineHeight = 1.4f)
}
