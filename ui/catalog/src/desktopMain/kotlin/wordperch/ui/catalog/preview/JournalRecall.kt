package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*


/** Review a prompt from the open page, preserving the source and selection behind it. */
@Composable
internal fun JournalRecall(c: Conversation, prompt: RecallPrompt) {
    val n = c.journey.journal
    val d = n.desk
    val tv = wp.isTv
    if (tv && !d.sharedSample) {
        Handoff(c, Place.DUE)
        return
    }
    val page = prompt.page
    val short = view.short
    val side = view.w >= 980 && (d.excerpt || d.explaining)
    val done = d.finished
    fun close() {
        d.card = null
        n.revealed = false
        c.back()
    }
    @Composable fun evidence(modifier: Modifier) {
        Column(modifier.frost(shape).padding(if (tv) 38.dp else 20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (d.explaining) {
                WpText("Ask", meta, gold)
                WpText(if (page.book == 0 && page.chapter == 6)
                    "His watch had already ended. Staying was a choice. What makes that different from doing his duty?"
                    else if (page.guide != null) "The map marks time. What happens to the path as the water rises?"
                    else "Which phrase in the passage best supports your answer?",
                    if (tv) 34f else 21f, ink, book = true, lineHeight = 1.42f)
            } else if (page.source.isNotBlank()) Quote("Chapter " + page.chapter, page.source)
            else WpText(page.text.text.toString(), bodySize, ink)
            ChoicePill("Back to card", first = true, icon = WpIcons.chevronLeft) { d.excerpt = false; d.explaining = false }
        }
    }
    Box(Modifier.fillMaxSize().background(canvas)) {
        Box(Modifier.matchParentSize().graphicsLayer { alpha = .52f }) { CoverLight(page.book, false) }
        Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter), horizontalAlignment = Alignment.CenterHorizontally) {
            Row(Modifier.fillMaxWidth().height(if (tv) 94.dp else if (short) 47.dp else 66.dp), verticalAlignment = Alignment.CenterVertically) {
                ThreadTitle("Notebook   /   Review", if (tv) 29 else 17, modifier = Modifier.weight(1f))
                ThreadTitle(if (done) "Reviewed" else "1 of 1", if (tv) 25 else 15, color = gold)
                Button(WpIcons.x, "Close review", flat = true, size = if (tv) 68 else 44) { close() }
            }
            Row(Modifier.weight(1f).widthIn(max = if (tv) 1620.dp else 1180.dp).fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(32.dp)) {
                Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(if (tv) 28.dp else 15.dp)) {
                    if (!short && (side || !d.excerpt && !d.explaining)) Jacket(page.book, if (tv) 176 else if (view.h < 680) 63 else 103)
                    ThreadTitle(titles[page.book] + "  ·  Chapter " + page.chapter, if (tv) 25 else 16, color = gold)
                    WpText(if (done) "All caught up" else prompt.question.text.toString(),
                        if (tv) 53f else if (view.wide) 38f else 28f, ink,
                        Modifier.widthIn(max = if (tv) 980.dp else 690.dp), book = true, lineHeight = 1.24f,
                        align = androidx.compose.ui.text.style.TextAlign.Center)
                    if (n.revealed && !done) WpText(prompt.answer.text.toString(), if (tv) 33f else 21f, wp.colors.text2,
                        Modifier.widthIn(max = 650.dp), lineHeight = 1.42f, align = androidx.compose.ui.text.style.TextAlign.Center)
                    if ((d.excerpt || d.explaining) && !side) evidence(Modifier.fillMaxWidth())
                    else if (n.revealed && !done && !side) {
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            ChoicePill("Source", icon = WpIcons.bookOpen) { d.excerpt = true }
                            ChoicePill("Explain", icon = WpIcons.messageCircle) { d.explaining = true }
                        }
                    }
                }
                if (side) evidence(Modifier.weight(.8f).verticalScroll(rememberScrollState()))
            }
            key(n.revealed, d.excerpt, d.explaining, done) {
                Row(Modifier.padding(vertical = if (short) 4.dp else 16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    if (done) ChoicePill(if (tv) "Done" else "Return to note", first = true, solid = true) { close() }
                    else if (!d.excerpt && !d.explaining) {
                        if (n.revealed) {
                            ChoicePill("Again") { n.revealed = false }
                            ChoicePill("Got it", first = true, solid = true) { d.finished = true }
                        } else ChoicePill("Show answer", first = true, solid = true) { n.revealed = true }
                    }
                }
            }
        }
    }
}
