package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.*
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

/** Past text stays in the transcript. Only the answer being discussed has interactive artwork. */
@Composable
internal fun VisualTranscript(c: Conversation, modifier: Modifier, art: Boolean) {
    val b = c.lab
    val f = b.frame
    val compact = b.reader && !b.expanded
    val split = (wp.isTv || view.short) && !compact
    val scroll = rememberScrollState()
    val motion = !wp.reduceMotion
    var prior by remember { mutableIntStateOf(0) }
    val version = b.revision
    val reveal = remember(version) { Animatable(if (motion) 0f else 1f) }
    LaunchedEffect(version, prior, compact) {
        scroll.scrollTo(prior.coerceAtMost(scroll.maxValue))
    }
    LaunchedEffect(version) { if (motion) reveal.animateTo(1f, tween(265)) }
    val entry = Modifier.graphicsLayer {
        alpha = reveal.value
        translationY = (1f - reveal.value) * 8.dp.toPx()
    }
    if (split) {
        Row(modifier.then(entry), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(if (view.short) 24.dp else 86.dp)) {
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical=2.dp)) {
                ReplyText(b, f)
                FollowUps(b, f)
            }
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical=2.dp)) {
                ReplyFigure(b, f, art)
            }
        }
        return
    }
    val surface = if (compact) sheet else canvas
    Column(modifier.drawWithContent {
        drawContent()
        if (scroll.value > 0) drawRect(Brush.verticalGradient(
            listOf(surface, Color.Transparent), endY = 22.dp.toPx()))
    }.verticalScroll(scroll).padding(bottom = if (view.short) 2.dp else 16.dp)) {
        Column(Modifier.fillMaxWidth().onSizeChanged { prior = it.height }) {
            if (!wp.isTv && f.page != PROOF) EarlierTurns(c)
        }
        Column(entry.fillMaxWidth().padding(vertical = if (view.short) 4.dp else if (compact) 10.dp else 22.dp)) {
            ReplyText(b, f)
            if (!b.firstExplanation || !view.short) {
                Spacer(Modifier.height(if (view.short) 8.dp else 16.dp))
                ReplyFigure(b, f, art)
            }
            if (b.tray != Tray.VOICE) FollowUps(b, f)
        }
    }
}

@Composable
private fun EarlierTurns(c: Conversation) {
    val b = c.lab
    val size = if (view.split) 18f else 17f
    @Composable fun previous(question: String, answer: String) {
        Spacer(Modifier.height(16.dp))
        Question(question)
        WpText(answer, size, wp.colors.text2, Modifier.padding(vertical = 18.dp), lineHeight = 1.45f)
    }
    if (b.reader && b.expanded) {
        Row(Modifier.padding(vertical = 14.dp).height(IntrinsicSize.Min)) {
            Spacer(Modifier.width(2.dp).fillMaxHeight().background(gold))
            WpText(b.quote, size + 2f, wp.colors.reading, Modifier.padding(start = 15.dp), book = true, lineHeight = 1.32f)
        }
    }
    b.previousAnswer?.let { previous(b.previousQuestion, it.answer) }
    b.previousTurns.forEach { previous(it, bellAnswer) }
    for (turn in b.history.dropLast(1)) {
        if (turn.page == ANCHOR_IDEA && !b.showAnchor) continue
        if (turn.page in listOf(PROOF, DISCOVERIES, NUDGE)) continue
        previous(turn.question.ifBlank { if (turn.page == ANCHOR_IDEA) "Explain this passage" else ideaTitle(turn) }, b.response(turn))
    }
}

@Composable
private fun ReplyText(b: Brainstorm, f: IdeaFrame) {
    val tv = wp.isTv
    val short = view.short
    val size = when { tv -> 31f; short -> 16f; view.split -> 19f; else -> 17f }
    val question = f.question.ifBlank { if (f.page == ANCHOR_IDEA) "" else ideaTitle(f) }
    val heading = f.page in listOf(PROOF, DISCOVERIES, NUDGE, RESEARCH, MANUSCRIPT, UNAVAILABLE)
    val gap = if (short) 6.dp else if (tv) 22.dp else 17.dp
    if (f.page == PROOF) {
        val chapter = moments.getOrNull(f.proof)
        WpText(chapter?.let { "Chapter " + it.chapter } ?: "Source", meta, gold, Modifier.padding(bottom=gap))
        WpText(chapter?.title ?: sources.getOrNull(f.proof)?.label ?: b.origin,
            if (tv) 58f else if (short) 26f else 33f, ink, book=true)
        if (tv || short) WpText("Your reading position is unchanged.", size, wp.colors.text2,
            Modifier.padding(top=gap))
    } else if (heading || tv || short) {
        val label = if (f.page == ANCHOR_IDEA) "The tide lines" else ideaTitle(f)
        WpText(label, if (tv) 57f else if (view.split) 34f else 27f, ink, Modifier.padding(bottom=gap),
            book=true, lineHeight=1.09f, letterSpacing=-.45f)
    } else if (question.isNotBlank()) {
        Question(question)
        Spacer(Modifier.height(gap))
    }
    if (f.page == FORK || f.page == FINDINGS) WpText(
        if (f.page == FORK) "Alternate reading" else "Fictional outside source", meta, gold, Modifier.padding(bottom=6.dp))
    if (f.page != PROOF) WpText(b.response(f), size, ink, lineHeight=if (short) 1.32f else 1.45f)
    if ((!b.firstExplanation || short) && f.page in listOf(IDEAS,HANDSET,LIVEVOICE,FORK,FINDINGS,SIMULATE,CRITIQUE,UNAVAILABLE,ANCHOR_IDEA)) {
        val index = if (b.firstExplanation) 0 else referenceFor(f)
        val label = sources.getOrNull(index)?.label ?: b.origin
        Row(Modifier.padding(top = if (short) 0.dp else 5.dp).action("Check source") { b.go(PROOF,proof=index) }
            .heightIn(min = if (tv) 60.dp else 44.dp).padding(horizontal = 2.dp),
            verticalAlignment=Alignment.CenterVertically, horizontalArrangement=Arrangement.spacedBy(7.dp)) {
            WpIconView(WpIcons.bookOpen,meta+2,gold)
            WpText(if (index in moments.indices) "Chapter " + moments[index].chapter + "  ·  " + moments[index].title else label,
                meta, gold, Modifier.weight(1f,fill=false))
            WpIconView(WpIcons.chevronRight,meta,gold)
        }
    }
}

@Composable
private fun ReplyFigure(b: Brainstorm, f: IdeaFrame, art: Boolean) {
    if (b.firstExplanation) MapCitation(b, art) else IdeaVisual(b,f,art)
}

@Composable
private fun FollowUps(b: Brainstorm, f: IdeaFrame) {
    val steps = b.nextSteps(f)
    if (steps.isEmpty()) return
    val tv = wp.isTv
    Row(Modifier.padding(top = if (view.short) 2.dp else if (tv) 24.dp else 14.dp,
        bottom = 2.dp), horizontalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 9.dp)) {
        steps.forEachIndexed { i, step ->
            val click = { b.go(step.page, step.question, family = step.label != "His choice") }
            if (tv) ChoicePill(step.label, i == 0, i == 0, click = click)
            else Row(Modifier.action(step.label, click = click).border(1.dp,hairline,pill)
                .heightIn(min = 44.dp).padding(horizontal = if (small) 13.dp else 17.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),verticalAlignment = Alignment.CenterVertically) {
                WpText(step.label, if (small) 15f else 16f, ink, weight = FontWeight.Medium)
                if (i == 0 && !small) WpIconView(WpIcons.chevronRight,15f,dim)
            }
        }
    }
}

@Composable
private fun MapCitation(b: Brainstorm, art: Boolean) {
    val tv = wp.isTv
    val compact = small || view == Viewport.PAD
    val h = if (tv) 156.dp else if (compact) 76.dp else 101.dp
    Row(Modifier.fillMaxWidth().action("Check source",shape) { b.go(PROOF,proof=0) }
        .background(ink.copy(.055f)).padding(if (tv) 16.dp else 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (tv) 24.dp else 14.dp)) {
        if (art) Art(3, Modifier.size(h*1.06f,h).clip(RoundedCornerShape(12.dp)))
        Column(Modifier.weight(1f)) {
            WpText("“One hour for each line”",if (tv) 39f else if (compact) 19f else 23f,ink,book=true,lineHeight=1.2f)
            WpText("Chapter 2",meta,gold,Modifier.padding(top=6.dp))
        }
        WpIconView(WpIcons.chevronRight, meta + 2, dim)
    }
}
