package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.sp
import androidx.compose.ui.input.key.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.tokens.Mode

@Composable
internal fun Quiz(s: StudySession, illustrated: Boolean, paused: Boolean = false) {
    val index = s.step
    val q = questions[index]
    val good = if (wp.mode == Mode.PAPER) Color(0xff226440) else Color(0xff86dfad)
    val feedback = when {
        s.correct -> "Exactly. " + q.why
        s.choice >= 0 -> "Try again. " + q.hint
        else -> "Choose one answer."
    }
    key(index) {
        Steps(questions.size, index)
        WpText(listOf("Quick quiz", "Who said it?", "Find the clue")[index] + "   ·   " + (index + 1) +
            " of " + questions.size, meta, gold)
        WpText(q.prompt, when { wp.isTv -> 62f; roomy -> 42f; else -> 28f }, ink,
            Modifier.padding(top = gap * .6f, bottom = gap), book = true, lineHeight = 1.18f)
        val portraits = index == 1 && illustrated
        val options = @Composable { i: Int, m: Modifier ->
            val label = q.options[i]
            val selected = s.choice == i
            val accent = if (s.correct) good else gold
            val shape = RoundedCornerShape(if (wp.isTv) 24.dp else 17.dp)
            val deco = m.then(if (!s.correct && !paused) Modifier.action(label, shape, initial = i == 0) { s.answer(i) } else Modifier)
                .background(if (selected) accent.copy(.13f) else tile, shape)
                .border(if (selected) 2.dp else 1.dp, if (selected) accent else hairline, shape)
            val mark = @Composable {
                if (selected) WpIconView(if (s.correct) WpIcons.circleCheck else WpIcons.rotateCcw, meta + 5, accent)
                else WpText(('A' + i).toString(), meta, dim, weight = FontWeight.SemiBold)
            }
            if (portraits && view.short) {
                Row(deco.padding(6.dp), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Art(i, Modifier.size(46.dp).clip(pill))
                    WpText(label, 17f, if (selected) accent else ink)
                    if (selected) mark()
                }
            } else if (portraits) {
                Column(deco.padding(if (wp.isTv) 18.dp else 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Art(i, Modifier.fillMaxWidth().aspectRatio(if (wp.isTv) 1.78f else 1f).clip(RoundedCornerShape(12.dp)))
                    Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                        if (selected) mark()
                        WpText(label, if (small) 16f else copy, if (selected) accent else ink)
                    }
                }
            } else {
                Row(deco.heightIn(min = if (wp.isTv) 102.dp else if (roomy) 78.dp else 56.dp).padding(horizontal = gap),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap * .65f)) {
                    mark()
                    WpText(label, if (wp.isTv) 30f else copy, if (selected) accent else ink, Modifier.weight(1f))
                }
            }
        }
        CompositionLocalProvider(LocalTarget provides wp.isTv) {
            if (wp.isTv || portraits || view.short) Row(horizontalArrangement = Arrangement.spacedBy(gap * .58f)) {
                q.options.indices.forEach { options(it, Modifier.weight(1f)) }
            } else Column(verticalArrangement = Arrangement.spacedBy(gap * .6f)) {
                q.options.indices.forEach { options(it, Modifier.fillMaxWidth()) }
            }
        }
        // Reserve feedback space below the answers. The choices never move between attempts.
        Column(Modifier.fillMaxWidth().heightIn(min = when { view.short -> 92.dp; wp.isTv -> 165.dp; roomy -> 124.dp; else -> 110.dp })
            .padding(top = if (view.short) 7.dp else gap), verticalArrangement = Arrangement.spacedBy(7.dp)) {
            Crossfade(feedback, animationSpec = tween(if (wp.reduceMotion) 0 else 150)) {
                WpText(it, if (wp.isTv) 32f else meta + 2,
                    when { s.correct -> good; s.choice >= 0 -> gold; else -> dim },
                    Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            }
            if (s.choice >= 0 && !wp.isTv && !paused) Cite(s, q.source)
        }
        if (!paused) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap * .60f)) {
            if (s.correct) {
                Action(WpIcons.arrowRight, if (index == questions.lastIndex) "Finish" else "Next", true) { s.next() }
            }
            Action(WpIcons.messageCircle, "Explain") { s.voice = false; s.deeper = false; s.show(StudyPage.HELP) }
            if (!s.correct || !small) Action(WpIcons.audioLines, "Voice") {
                s.voice = true
                s.deeper = false
                s.show(StudyPage.HELP)
            }
            if (wp.isTv && s.choice >= 0) Cite(s, q.source)
        }
    }
}

@Composable
internal fun Coach(c: Conversation) {
    val s = c.study
    val q = questions[s.step]
    val follow = listOf("Why not the bell?", "Why does the lesson matter?", "How does Mara respond?")[s.step]
    val reply = listOf(
        "The bell tells Mara when the watch ended. The map tells her when the gate will close. Those are two different clocks.",
        "As the river rises, Mara can use Elin’s lesson to work out how much time Jory has left.",
        "Mara puts the key in Jory’s hand. She trusts him to stay until the gate closes.",
    )[s.step]
    WpText((if (s.voice) "Voice" else "Side chat") + "   ·   Question " + (s.step + 1), meta, gold)
    if (s.voice) Ribbon(c, Modifier.fillMaxWidth().height(if (wp.isTv) 194.dp else 108.dp))
    val beside = view.wide && !wp.isTv
    WpText(if (s.deeper && !wp.isTv) s.followUp.ifBlank { follow } else if (beside) "How it works" else q.prompt, if (wp.isTv) 52f else if (roomy) 37f else 27f,
        ink, Modifier.padding(vertical = gap), book = true)
    WpText(if (s.deeper) reply else q.why + " " + moments[q.source].detail, copy, wp.colors.text2, lineHeight = 1.42f)
    Spacer(Modifier.height(gap * .6f))
    Cite(s, q.source)
    Spacer(Modifier.height(gap * .4f))
    if (!s.deeper) {
        Action(WpIcons.messageCircle, follow) { s.followUp = ""; s.deeper = true }
        Spacer(Modifier.height(gap))
    }
    if (!wp.isTv && !s.voice) {
        val draft = s.coachDraft
        fun send() {
            if (draft.text.isBlank()) return
            s.followUp = draft.text.toString().trim()
            draft.setTextAndPlaceCursorAtEnd("")
            s.deeper = true
        }
        Row(Modifier.fillMaxWidth().glass().padding(5.dp), verticalAlignment = Alignment.CenterVertically) {
            BasicTextField(draft, Modifier.weight(1f).padding(horizontal = 14.dp).onPreviewKeyEvent {
                if (it.key == Key.Enter && it.type == KeyEventType.KeyDown) { send(); true } else false
            }, lineLimits = TextFieldLineLimits.SingleLine,
                textStyle = TextStyle(ink, 16.sp, fontFamily = wp.ui), cursorBrush = SolidColor(gold),
                decorator = { field -> Box {
                    if (draft.text.isEmpty()) WpText("Ask about this answer", 16f, dim)
                    field()
                } })
            if (draft.text.isNotBlank()) Button(WpIcons.arrowUp, "Send follow-up", solid = true, click = ::send)
            else Button(WpIcons.audioLines, "Start voice", solid = true) { s.voice = true }
        }
        Spacer(Modifier.height(gap))
    }
    Row(horizontalArrangement = Arrangement.spacedBy(gap * .55f)) {
        Action(WpIcons.chevronLeft, "Back to quiz", true) { s.back() }
        if (wp.isTv || s.voice) Action(if (s.voice) WpIcons.messageCircle else WpIcons.audioLines,
            if (s.voice) "Chat" else "Voice") { s.voice = !s.voice }
    }
}

@Composable
internal fun Result(s: StudySession) {
    Steps(questions.size, questions.lastIndex)
    val missed = questions.size - s.score
    Heading("Quick quiz   ·   Complete", if (missed == 0) "Three for three" else "You got there",
        if (missed == 0) "You found every clue on the first try."
        else s.score.toString() + " of 3 on the first try. You worked out the rest.")
    Spacer(Modifier.height(gap))
    if (missed > 0 && !s.reviewed) {
        Action(WpIcons.rotateCcw, "Review a tricky one", true) { s.show(StudyPage.REVIEW) }
        Spacer(Modifier.height(gap))
    }
    Row(horizontalArrangement = Arrangement.spacedBy(gap * .65f)) {
        Action(WpIcons.check, "Done", missed == 0 || s.reviewed) { s.close() }
        Action(WpIcons.refreshCw, "Play again") { s.restart() }
    }
}

@Composable
internal fun Recall(s: StudySession) {
    val q = questions[s.reviewing]
    Heading("One more look", q.prompt, if (s.revealed) q.options[q.correct] + ". " + q.why else null)
    Spacer(Modifier.height(gap))
    if (s.revealed) {
        Cite(s, q.source)
        Spacer(Modifier.height(gap))
        Action(WpIcons.check, if (s.moreMisses) "Next card" else "Got it", true) { s.rememberAnswer() }
    } else Action(WpIcons.rotateCw, "Show answer", true) { s.revealed = true }
}

/** A local citation never navigates the shared screen. Shared actions are explicitly labelled. */
@Composable
internal fun ColumnScope.StudyController(s: StudySession) {
    val page = s.current?.page
    val passage = s.privatePassage
    Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.Center) {
        if (passage != null) {
            WpText("Only on this phone", 15f, dim, Modifier.padding(bottom = 26.dp))
            Passage(passage) { s.privatePassage = null }
            return@Column
        }
        WpText(BOOK, 32f, ink, book = true)
        WpText("Through Chapter 7", 16f, dim)
        Spacer(Modifier.height(24.dp))
        if (page == StudyPage.QUIZ) {
            val q = questions[s.step]
            WpText(q.prompt, 20f, ink, Modifier.padding(bottom = 12.dp))
            if (!s.correct) q.options.forEachIndexed { i, label ->
                WpButton(label, { s.answer(i) }, Modifier.fillMaxWidth().padding(vertical = 4.dp), ButtonKind.SECONDARY)
            }
            if (s.choice >= 0) WpText(if (s.correct) q.why else q.hint, 17f, gold, Modifier.padding(vertical = 12.dp))
        }
        s.source?.let { id ->
            WpText(moments[id].title, 18f, ink, weight = FontWeight.Medium)
            Link(WpIcons.bookOpen, "Read on my phone") { s.privatePassage = id }
        }
        Spacer(Modifier.height(24.dp))
        WpText("On TV", 15f, dim, Modifier.padding(bottom = 10.dp))
        when (page) {
            StudyPage.QUIZ -> if (s.correct) WpButton(if (s.step == questions.lastIndex) "Finish" else "Next question",
                { s.next() }, Modifier.fillMaxWidth(), icon = WpIcons.arrowRight)
            StudyPage.MOMENTS -> {
                val id = s.current!!.index
                if (id < moments.lastIndex) WpButton("Next moment", { s.show(StudyPage.MOMENTS, id + 1) },
                    Modifier.fillMaxWidth(), icon = WpIcons.arrowRight)
            }
            else -> Unit
        }
        if (page == StudyPage.RECAP || page == StudyPage.MOMENTS) {
            Link(WpIcons.users, "Who’s who", false) { s.show(StudyPage.PEOPLE) }
            Link(WpIcons.lightbulb, "Quiz me", false) { s.show(StudyPage.QUIZ) }
        }
        Link(WpIcons.chevronLeft, "Back on TV", false) { s.back() }
    }
}

@Composable
internal fun ColumnScope.SideBySide(c: Conversation, illustrated: Boolean) {
    Row(Modifier.fillMaxWidth().weight(1f).padding(vertical = 28.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(46.dp)) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            Quiz(c.study, illustrated, paused = true)
        }
        val shape = RoundedCornerShape(32.dp)
        Column(Modifier.weight(.94f).clip(shape).background(sheet).border(1.dp, hairline, shape)
            .verticalScroll(rememberScrollState()).padding(30.dp)) {
            Coach(c)
        }
    }
}
