package wordperch.ui.catalog.preview

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

/** A single mounted jacket and chapter strip. Seeking a beat never advances the reader. */
@Composable
internal fun AskRecap(c: Conversation, turn: AskTurn, modifier: Modifier) {
    val tv = wp.isTv
    val short = view.short
    val spread = tv || short || view.wide
    val beats = listOf(AskTurn.RETURN, AskTurn.WATCH, AskTurn.HAND)
    val index = beats.indexOf(turn)
    val speed = if (wp.reduceMotion) 0 else 320
    val gap = when { tv -> 32.dp; short -> 6.dp; else -> 16.dp }
    val outer = when { tv -> 330; short -> 106; view.wide && view.h < 700 -> 125; view.wide -> 178
        view.portraitTablet -> 214; view.h <= 810 -> 90; else -> 127 }
    @Composable fun chapter() {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 8.dp)) {
            for ((i, beat) in beats.withIndex()) {
                val fill by animateFloatAsState(if (i <= index) 1f else 0f, tween(speed))
                Column(Modifier.weight(1f).action("Go to " + beat.title, shape) {
                    if (i != index) c.advanceAsk(beat)
                }.padding(vertical = 7.dp), verticalArrangement = Arrangement.spacedBy(7.dp)) {
                    Box(Modifier.fillMaxWidth().height(if (tv) 5.dp else 3.dp).background(ink.copy(.2f), pill)) {
                        Spacer(Modifier.fillMaxWidth(fill).fillMaxHeight().background(gold, pill))
                    }
                    WpText("Chapter " + moments[i].chapter, if (tv) 25f else 14f, if (index == i) gold else dim)
                }
            }
        }
        Crossfade(turn, animationSpec = tween(speed)) { beat ->
            Column(Modifier.fillMaxWidth().heightIn(min = if (tv) 288.dp else if (short) 88.dp else 162.dp),
                verticalArrangement = Arrangement.spacedBy(gap)) {
                WpText(if (beat == AskTurn.HAND) "Where you paused" else beat.title,
                    when { tv -> 74f; short -> 26f; view.split -> 42f; else -> 32f }, ink, book = true)
                WpText(if (beat == AskTurn.HAND) "“$PASSAGE”" else beat.answer,
                    when { tv -> 43f; short -> 18f; view.split -> 26f; else -> 21f }, ink,
                    book = true, italic = beat == AskTurn.HAND, lineHeight = 1.36f)
            }
        }
    }
    Box(modifier, Alignment.Center) {
        if (spread) {
            Row(Modifier.widthIn(max = if (tv) 1510.dp else 885.dp).fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(if (tv) 112.dp else if (short) 22.dp else 40.dp)) {
                Jacket(0, outer)
                Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(gap)) {
                    chapter()
                    if (!tv) AskActions(c)
                }
            }
        } else {
            Column(Modifier.widthIn(max = 560.dp).fillMaxSize().verticalScroll(rememberScrollState()),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(gap, Alignment.CenterVertically)) {
                Jacket(0, outer)
                chapter()
                AskActions(c)
            }
        }
    }
}
