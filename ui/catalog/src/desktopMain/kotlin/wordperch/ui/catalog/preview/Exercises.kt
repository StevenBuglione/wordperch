package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

private data class Drill(val title: String, val choices: List<String>, val solution: List<Int>, val reason: String)
private val exercises = linkedMapOf(
    PAIRS to Drill("Match each person to a clue", listOf("Mara","The watch","Jory","The lesson","Elin","The key"),
        listOf(0,5,2,1,4,3), "Mara brings the key. Jory stays on watch. Elin teaches Mara."),
    ORDER to Drill("What happened first?", listOf("Mara hands over the key", "Elin explains the map", "Jory stays late"),
        listOf(1,2,0), "The lesson comes first, then the watch and the key."),
    BANK to Drill("Mara traced the ___ on the ___.", listOf("bell","map","tide lines","gate"),
        listOf(2,1), "The tide lines show how much time remains."),
    BOOLEAN to Drill("Jory left as soon as the bell rang.", listOf("True","False"), listOf(1), "He stayed beyond his watch."),
    LOCATE to Drill("Find the line that shows a choice", listOf("The bell had rung an hour ago.",
        "Jory was still at the gate.", "He had stayed long past his watch, though no one had asked him to."),
        listOf(2), "No one asked him to stay. He chose to."),
    VISUAL to Drill("Which scene comes before the watch?", listOf("The key","The lesson","The gate"),
        listOf(1), "Elin shows Mara the map in Chapter 2."),
    FACT to Drill("What causes the change described here?", listOf("The pull of the Moon", "The sound of a bell", "Wind alone"),
        listOf(0), "The passage identifies the Moon’s pull."),
    SPOKEN to Drill("Who taught Mara to read tides?", listOf("Elin", "Jory"), listOf(0), "Her mother, Elin, taught her."),
)

@Composable
internal fun Training(c: Conversation, p: Place, illustrated: Boolean) {
    val j = c.journey
    when (p) {
        TRAIN -> Shell(c, "Practice", "A few minutes with the book", "Pick a challenge or start with three questions.", lead = {
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                Jacket(0, if (small) 78 else 128)
                Jacket(3, if (small) 78 else 128)
            }
        }) {
            Action(WpIcons.lightbulb, c.study.quizLabel, true) { c.open(Topic.QUIZ) }
            Section("Explore a skill")
            exercises.keys.forEach { dest -> c.to(dest) }
            c.to(GOAL, "Optional", WpIcons.star)
        }
        GOAL -> Shell(c, "Practice", "Small wins", "All optional. Keep study quiet when you want to.", WpIcons.star) {
            j.switch("Daily goal", "Three questions", first = true)
            j.switch("Show streak")
            j.switch("Celebrate progress")
            j.switch("Sound")
            j.switch("Haptics")
            c.to(TRAIN, icon = WpIcons.lightbulb)
        }
        else -> Challenge(c, p, illustrated)
    }
}

internal fun Journey.answerDrill(place: Place, i: Int) {
    if (checked) return
    val d = exercises.getValue(place)
    hint = false
    if (place == PAIRS) {
        if (i in matched) return
        val left = selected.firstOrNull()
        if (left == null || left % 2 == i % 2) {
            selected.clear()
            selected.add(i)
        } else {
            if (d.solution.indexOf(left) / 2 == d.solution.indexOf(i) / 2) matched.addAll(listOf(left,i)) else hint = true
            selected.clear()
            checked = matched.size == d.solution.size
        }
    } else if (i in selected) selected.remove(i)
    else {
        if (selected.size == d.solution.size) selected.clear()
        selected.add(i)
        if (selected.size == d.solution.size) {
            checked = selected.toList() == d.solution
            hint = !checked
        }
    }
}

@Composable
private fun Challenge(c: Conversation, p: Place, illustrated: Boolean) {
    val j = c.journey
    val drill = exercises.getValue(p)
    val pairs = p == PAIRS
    val count = if (pairs) j.matched.size else j.selected.size
    val question = if (p == BANK) j.selected.fold(drill.title) { line, token ->
        line.replaceFirst("___", drill.choices[token])
    } else drill.title
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter), horizontalAlignment = Alignment.CenterHorizontally) {
        Top(c, p.label) {
            Button(WpIcons.rotateCcw, "Start over", size = if (wp.isTv) 64 else 44) { j.resetChallenge() }
        }
        Column(Modifier.widthIn(max = if (wp.isTv) 1200.dp else 760.dp).fillMaxWidth().weight(1f)
            .verticalScroll(rememberScrollState()).padding(vertical = gap),
            verticalArrangement = Arrangement.spacedBy(gap * .65f)) {
            Steps(drill.solution.size, if (j.hint) -1 else count-1)
            if (p == FACT) Quote("A World of Tides", "As the Moon pulls on the ocean, the level of the water changes.")
            WpText(question, titleSize * .86f, ink, book = true, lineHeight = 1.12f)
            if (p == SPOKEN) {
                Prose("Sample voice answer · Microphone off")
                Action(WpIcons.audioLines, "Try “Elin”") { j.answerDrill(p,0) }
            }
            Spacer(Modifier.height(4.dp))
            @Composable fun option(id: Int, mod: Modifier) {
                val chosen = id in j.selected || id in j.matched
                val label = drill.choices[id]
                val color = if (chosen) gold else ink
                val fill = if (chosen) gold.copy(.12f) else tile
                Column(mod.action(label, shape, initial = id == 0) { j.answerDrill(p, id) }
                    .background(fill, shape).border(if (chosen) 2.dp else 1.dp, if (chosen) gold else hairline, shape)
                    .padding(gap * .85f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (p == VISUAL && illustrated) Art(listOf(5,3,4)[id], Modifier.fillMaxWidth()
                        .aspectRatio(if (wp.isTv || view.short) 1.8f else 1f).clip(shape))
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (chosen && (p == ORDER || p == BANK))
                            WpText((j.selected.indexOf(id)+1).toString(), meta, gold, weight = FontWeight.Bold)
                        else if (id in j.matched) WpIconView(WpIcons.check, meta + 2f, gold)
                        WpText(label, if (small && p == VISUAL) 14f else bodySize, color, Modifier.weight(1f),
                            book = p == LOCATE, lineHeight = 1.34f)
                    }
                }
            }
            val columns = when { p == VISUAL -> 3; pairs || p == BANK || p == BOOLEAN -> 2; else -> 1 }
            drill.choices.indices.chunked(columns).forEach { ids ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap * .6f)) {
                    ids.forEach { i -> option(i, Modifier.weight(1f)) }
                }
            }
            val message = when {
                j.checked -> "That’s it. " + drill.reason
                j.hint -> "Try again. " + if (pairs) "Think about each person’s role." else "Look for the clue in the passage."
                pairs -> "Choose a person and then a clue."
                p == ORDER -> "Tap each event in order."
                p == BANK -> "Choose the missing words in order."
                else -> "Choose one answer."
            }
            WpText(message, bodySize, if (j.checked || j.hint) gold else dim)
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                if (j.checked) {
                    val next = exercises.keys.toList().getOrNull(exercises.keys.indexOf(p)+1)
                    Action(WpIcons.arrowRight, if (next == null) "Done" else "Next", true) { c.visit(next ?: TRAIN) }
                }
                if (p != FACT) Action(WpIcons.bookOpen, "Clue") {
                    c.study.show(StudyPage.PASSAGE, if (p in listOf(LOCATE,BOOLEAN,PAIRS)) 1 else 0)
                }
                if (j.hint && !pairs) Action(WpIcons.rotateCcw, "Retry") { j.resetChallenge() }
            }
        }
    }
}
