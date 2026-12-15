package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*

/** Keep the selected lines on screen while the reader asks a question. */
@Composable
internal fun Reader(c: Conversation) {
    val explaining = c.surface == Surface.EXPLAIN
    val beside = view.split || view.short
    Row(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f)) {
            Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = 19.dp),
                horizontalAlignment = Alignment.CenterHorizontally) {
                Row(Modifier.fillMaxWidth().height(60.dp), verticalAlignment = Alignment.CenterVertically) {
                    Button(WpIcons.chevronLeft, "Return", flat = true) { c.back() }
                    Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                        WpText(BOOK, 17f, ink, weight = FontWeight.Medium)
                        WpText(if (c.readingSource) sourceChapter(c) else "Chapter 7", 14f, dim)
                    }
                    Button(WpIcons.notebookPen, "Notebook", flat = true) { c.panel = Panel.NOTE }
                }
                Column(Modifier.widthIn(max = 620.dp).fillMaxWidth().weight(1f).verticalScroll(rememberScrollState())
                    .padding(top = if (view.split) 54.dp else 10.dp)) {
                    if (c.readingSource) SourceText(c)
                    else {
                        if (view.split) WpText("The crossing", 40f, ink, Modifier.padding(bottom = 28.dp), book = true)
                        Passage("Jory held the key up to the light.")
                        Passage(PASSAGE, true)
                        Passage("The ferry bell sounded twice.")
                        Passage("She folded the paper along its old crease and pressed it into his hand.")
                        Passage("“Go,” she said. “Before the river changes its mind.”")
                        Passage("By the time she reached the steps, the last of the lamps had gone out.")
                    }
                }
                if (!explaining) {
                    if (c.readingSource) Link(WpIcons.messageCircle, "Return to chat", initial = true) { c.back() }
                    else Link(WpIcons.messageCircle, "Explain", initial = true) {
                        c.topic = Topic.MAP
                        c.fromReader = true
                        c.surface = Surface.EXPLAIN
                    }
                }
            }
            if (!beside && explaining) {
                val shape = RoundedCornerShape(topStart = 32.dp, topEnd = 32.dp)
                Box(Modifier.fillMaxSize().background(Brush.verticalGradient(
                    0f to Color.Transparent, .29f to Color.Transparent, .386f to canvas, 1f to canvas)))
                Explanation(c, Modifier.align(Alignment.BottomCenter).fillMaxWidth().fillMaxHeight(.61f)
                    .pullToDismiss(c::back).background(sheet, shape).border(1.dp, Brush.verticalGradient(
                        listOf(gold.copy(.32f), Color.Transparent)), shape).padding(bottom = view.bottom.dp))
            }
        }
        if (beside && explaining) {
            Explanation(c, Modifier.fillMaxWidth(if (view.short) .53f else .46f).fillMaxHeight()
                .background(sheet).then(view.safe))
        }
    }
}

@Composable
private fun Explanation(c: Conversation, modifier: Modifier) {
    Column(modifier.padding(horizontal = 16.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        if (!view.short && !view.split) {
            Box(Modifier.fillMaxWidth().height(22.dp).pointerInput(c) {
                var dy = 0f
                detectVerticalDragGestures(
                    onDragStart = { dy = 0f },
                    onDragEnd = {
                        if (dy < -36.dp.toPx()) c.surface = Surface.CHAT
                        if (dy > 48.dp.toPx()) c.back()
                    },
                ) { _, drag -> dy += drag }
            }, Alignment.Center) { Handle() }
        }
        Row(Modifier.fillMaxWidth().height(if (view.short) 48.dp else 68.dp), verticalAlignment = Alignment.CenterVertically) {
            WpText("Explanation", 21f, ink, Modifier.weight(1f).padding(start = 6.dp), FontWeight.SemiBold)
            Button(expand, "Expand chat", flat = true, initial = true) { c.surface = Surface.CHAT }
            Button(WpIcons.x, "Close explanation", flat = true) { c.back() }
        }
        Column(Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState()).padding(6.dp)) {
            WpText(c.topic.answer, if (view.short) 16f else 19f, ink, lineHeight = 1.42f)
            Spacer(Modifier.height(12.dp))
            SourceLink(c)
            Save(c)
        }
        Composer(c)
        if (!view.short && !view.split) {
            Spacer(Modifier.height(6.dp))
            ModelPill(c)
            Spacer(Modifier.height(6.dp))
        }
    }
}

@Composable
private fun Passage(text: String, mark: Boolean = false) {
    WpText(text, if (view.split) 24f else 21f, wp.colors.reading, Modifier.padding(bottom = 12.dp),
        book = true, lineHeight = 1.45f,
        marks = if (mark) listOf(text.indices) else emptyList(), mark = gold.copy(alpha = .21f))
}

private fun sourceChapter(c: Conversation) = if (c.topic == Topic.MAP) "Chapter 2" else "Chapter 6"

@Composable
internal fun SourceText(c: Conversation) {
    val map = c.topic == Topic.MAP
    WpText(sourceChapter(c).uppercase(), 13f, dim, letterSpacing = 2.6f)
    WpText(if (map) "Her mother’s lesson" else "The river gate", 34f, ink,
        Modifier.padding(top = 12.dp, bottom = 28.dp), book = true)
    if (map) {
        Passage("Her mother laid out the map on the kitchen table.")
        Passage("“One hour for each line,” she said. “Count them and you’ll know when the gate will close.”", true)
        Passage("Mara ran a finger over the ink.")
    } else {
        Passage("The harbour was empty by the time Mara reached the stone steps. The bell had rung an hour ago.")
        Passage("Jory was still at the gate. He had stayed long past his watch, though no one had asked him to.", true)
        Passage("She drew the key from her pocket and held it out to him.")
    }
}
