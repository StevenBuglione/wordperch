package wordperch.ui.screens.study

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.study_ch_short
import wordperch.ui.screens.resources.study_change_speed
import wordperch.ui.screens.resources.study_listen_explanation
import wordperch.ui.screens.resources.study_listen_recap
import wordperch.ui.screens.resources.study_narration_stopped
import wordperch.ui.screens.resources.study_next_moment
import wordperch.ui.screens.resources.study_part_n_of_m
import wordperch.ui.screens.resources.study_pause_explanation
import wordperch.ui.screens.resources.study_pause_recap
import wordperch.ui.screens.resources.study_previous_moment
import wordperch.ui.screens.resources.study_read_passage_in_chapter
import wordperch.ui.screens.resources.study_replay_explanation
import wordperch.ui.screens.resources.study_replay_recap
import wordperch.ui.screens.resources.study_resume_explanation
import wordperch.ui.screens.resources.study_resume_recap
import wordperch.ui.screens.resources.study_retry_explanation
import wordperch.ui.screens.resources.study_retry_recap
import wordperch.ui.screens.i18n.stringResource

/** Playback, pace and the exact supporting passage remain within reach of each other. */
@Composable
internal fun StudyTransport(audio: StudyNarration, count: Int, explain: Boolean, chapter: Int, read: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val target = if (tv) 78.dp else 48.dp
    val action = stringResource(when (audio.state) {
        Narration.READY -> if (explain) Res.string.study_listen_explanation else Res.string.study_listen_recap
        Narration.PLAYING -> if (explain) Res.string.study_pause_explanation else Res.string.study_pause_recap
        Narration.PAUSED -> if (explain) Res.string.study_resume_explanation else Res.string.study_resume_recap
        Narration.ENDED -> if (explain) Res.string.study_replay_explanation else Res.string.study_replay_recap
        Narration.INTERRUPTED -> if (explain) Res.string.study_retry_explanation else Res.string.study_retry_recap
    })

    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        if (count > 1 || audio.available) {
            Row(Modifier.background(c.control, CircleShape),
                horizontalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 2.dp),
                verticalAlignment = Alignment.CenterVertically) {
                val part = if (count > 1) stringResource(Res.string.study_part_n_of_m, audio.cursor + 1, count) else null
                StudySteps(audio.cursor, count, stringResource(Res.string.study_previous_moment), stringResource(Res.string.study_next_moment), audio::move) {
                    if (audio.available) StudyControl(action, when (audio.state) {
                        Narration.PLAYING -> WpIcons.pause
                        Narration.ENDED -> WpIcons.rotateCcw
                        else -> WpIcons.play
                    }, main = true, progress = part, click = audio::toggle)
                }
            }
        }
        if (audio.available) {
            val speed = if (audio.rate == 1f) "1×" else "${audio.rate}×"
            val interaction = rememberInteraction()
            val changeSpeed = stringResource(Res.string.study_change_speed)
            Box(Modifier.sizeIn(minWidth = target, minHeight = target)
                .semantics { contentDescription = changeSpeed; stateDescription = speed }
                .wpTap(interaction, audio::cycleRate)
                .background(if (interaction.focused) c.primary else c.control, CircleShape)
                .padding(horizontal = 8.dp), contentAlignment = Alignment.Center) {
                WpText(speed, if (tv) 25f else 15f, if (interaction.focused) c.textOnPrimary else c.text1,
                    weight = FontWeight.SemiBold)
            }
        }
        val described = stringResource(Res.string.study_read_passage_in_chapter, chapter)
        WpButton(stringResource(Res.string.study_ch_short, chapter), read, Modifier.heightIn(min = target)
            .semantics { contentDescription = described },
            icon = WpIcons.bookOpen, kind = ButtonKind.SECONDARY, compact = true)
    }
    if (audio.state == Narration.INTERRUPTED) {
        WpText(stringResource(Res.string.study_narration_stopped),
            if (tv) 24f else 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.35f)
    }
}

@Composable
internal fun StudySteps(index: Int, count: Int, previous: String, next: String, move: (Int) -> Unit,
                        center: @Composable () -> Unit = {}) {
    if (count <= 1) return center()
    val left = remember { FocusRequester() }
    val right = remember { FocusRequester() }
    var focused by remember { mutableStateOf<FocusRequester?>(null) }
    var transfer by remember { mutableStateOf<FocusRequester?>(null) }
    fun control(target: FocusRequester) = Modifier.focusRequester(target).onFocusChanged {
        if (it.isFocused) focused = target else if (focused == target) focused = null
    }
    // Disabling the focused arrow at either end would leave the remote stranded.
    // Wait for the opposite arrow to become enabled. Touch and autoplay never request focus.
    transfer?.let { target ->
        LaunchedEffect(target) {
            target.requestFocus()
            transfer = null
        }
    }
    StudyControl(previous, WpIcons.chevronLeft, index > 0, control(left)) {
        if (focused == left && index == 1) transfer = right
        move(index - 1)
    }
    center()
    StudyControl(next, WpIcons.chevronRight, index < count - 1, control(right)) {
        if (focused == right && index == count - 2) transfer = left
        move(index + 1)
    }
}

@Composable
private fun StudyControl(label: String, icon: WpIcon, enabled: Boolean = true, modifier: Modifier = Modifier, main: Boolean = false,
                          progress: String? = null, click: () -> Unit) {
    val tv = wp.isTv
    val target = if (tv) 78.dp else 48.dp
    val c = wp.colors
    val interaction = rememberInteraction()
    val selected = if (tv) interaction.focused else main
    val fill = when {
        selected -> c.primary
        interaction.hovered || interaction.focused -> c.control
        else -> androidx.compose.ui.graphics.Color.Transparent
    }
    Box(modifier.size(target).semantics {
        contentDescription = label
        if (progress != null) stateDescription = progress
    }.wpTap(interaction, click, enabled = enabled)
        .background(fill, CircleShape)
        .then(if (interaction.focused) Modifier.border(if (tv) 4.dp else 2.dp, c.focusRing, CircleShape) else Modifier),
        contentAlignment = Alignment.Center) {
        WpIconView(icon, if (tv) 34f else 21f, if (selected) c.textOnPrimary else c.text1)
    }
}
