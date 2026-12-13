package wordperch.ui.screens.study

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*

/** Playback, pace and the exact supporting passage remain within reach of each other. */
@Composable
internal fun StudyTransport(audio: StudyNarration, count: Int, explain: Boolean, chapter: Int, read: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val target = if (tv) 78.dp else 48.dp
    val story = if (explain) "explanation" else "recap"
    val action = when (audio.state) {
        Narration.READY -> "Listen to"
        Narration.PLAYING -> "Pause"
        Narration.PAUSED -> "Resume"
        Narration.ENDED -> "Replay"
        Narration.INTERRUPTED -> "Retry"
    }

    @Composable
    fun control(label: String, icon: WpIcon, enabled: Boolean = true, main: Boolean = false, click: () -> Unit) {
        val interaction = rememberInteraction()
        val selected = if (tv) interaction.focused else main
        val fill = when {
            selected -> c.primary
            interaction.hovered || interaction.focused -> c.control
            else -> androidx.compose.ui.graphics.Color.Transparent
        }
        Box(Modifier.size(target).semantics {
            contentDescription = label
            if (main && count > 1) stateDescription = "Part ${audio.cursor + 1} of $count"
        }.wpTap(interaction, click, enabled = enabled)
            .background(fill, CircleShape)
            .then(if (interaction.focused) Modifier.border(if (tv) 4.dp else 2.dp, c.focusRing, CircleShape) else Modifier),
            contentAlignment = Alignment.Center) {
            WpIconView(icon, if (tv) 34f else 21f, if (selected) c.textOnPrimary else c.text1)
        }
    }
    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        if (count > 1 || audio.available) {
            Row(Modifier.background(c.control, CircleShape),
                horizontalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 2.dp),
                verticalAlignment = Alignment.CenterVertically) {
                if (count > 1) control("Previous moment", WpIcons.chevronLeft, audio.cursor > 0) {
                    audio.move(audio.cursor - 1)
                }
                if (audio.available) control("$action $story", when (audio.state) {
                    Narration.PLAYING -> WpIcons.pause
                    Narration.ENDED -> WpIcons.rotateCcw
                    else -> WpIcons.play
                }, main = true, click = audio::toggle)
                if (count > 1) control("Next moment", WpIcons.chevronRight, audio.cursor < count - 1) {
                    audio.move(audio.cursor + 1)
                }
            }
        }
        if (audio.available) {
            val speed = if (audio.rate == 1f) "1×" else "${audio.rate}×"
            val interaction = rememberInteraction()
            Box(Modifier.sizeIn(minWidth = target, minHeight = target)
                .semantics { contentDescription = "Change narration speed"; stateDescription = speed }
                .wpTap(interaction, audio::cycleRate)
                .background(if (interaction.focused) c.primary else c.control, CircleShape)
                .padding(horizontal = 8.dp), contentAlignment = Alignment.Center) {
                WpText(speed, if (tv) 25f else 15f, if (interaction.focused) c.textOnPrimary else c.text1,
                    weight = FontWeight.SemiBold)
            }
        }
        WpButton("Ch. $chapter", read, Modifier.heightIn(min = target)
            .semantics { contentDescription = "Read passage in chapter $chapter" },
            icon = WpIcons.bookOpen, kind = ButtonKind.SECONDARY, compact = true)
    }
    if (audio.state == Narration.INTERRUPTED) {
        WpText("Narration stopped. Check your installed voice and press Play to retry.",
            if (tv) 24f else 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.35f)
    }
}
