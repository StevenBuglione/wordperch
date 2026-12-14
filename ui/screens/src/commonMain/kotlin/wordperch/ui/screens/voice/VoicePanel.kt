package wordperch.ui.screens.voice

import wordperch.ui.tokens.Motion
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import wordperch.ui.kit.wpTap
import wordperch.ui.kit.rememberInteraction
import androidx.compose.foundation.layout.height
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.study_continue
import wordperch.ui.screens.resources.study_stop
import wordperch.ui.screens.resources.study_voice_account
import wordperch.ui.screens.resources.study_voice_audio
import wordperch.ui.screens.resources.study_voice_audio_off
import wordperch.ui.screens.resources.study_voice_book_only
import wordperch.ui.screens.resources.study_voice_detail
import wordperch.ui.screens.resources.study_voice_end
import wordperch.ui.screens.resources.study_voice_end_short
import wordperch.ui.screens.resources.study_voice_interrupt
import wordperch.ui.screens.resources.study_voice_line_answer
import wordperch.ui.screens.resources.study_voice_line_answer_stopped
import wordperch.ui.screens.resources.study_voice_line_you
import wordperch.ui.screens.resources.study_voice_line_you_stopped
import wordperch.ui.screens.resources.study_voice_mic_on
import wordperch.ui.screens.resources.study_voice_mute
import wordperch.ui.screens.resources.study_voice_now_stopped
import wordperch.ui.screens.resources.study_voice_privacy
import wordperch.ui.screens.resources.study_voice_privacy_tv
import wordperch.ui.screens.resources.study_voice_reconnect
import wordperch.ui.screens.resources.study_voice_scope
import wordperch.ui.screens.resources.study_voice_send
import wordperch.ui.screens.resources.study_voice_speak
import wordperch.ui.screens.resources.study_voice_spoken
import wordperch.ui.screens.resources.study_voice_stop_listening
import wordperch.ui.screens.resources.study_voice_text_only
import wordperch.ui.screens.resources.study_voice_this_book
import wordperch.ui.screens.resources.study_voice_type_follow_up
import wordperch.ui.screens.resources.study_voice_type_question
import wordperch.ui.screens.i18n.stringResource

/**
 * One conversation for the reader, scoped to a book. Leaving the book or switching readers ends it and
 * forgets its words. The app going to the background pauses it; nothing resumes on return.
 */
@Composable
internal fun rememberVoiceConversation(model: AppModel, readerId: String?, bookId: String): VoiceConversation? {
    val transport = model.voice ?: return null
    if (readerId == null) return null
    LaunchedEffect(transport, readerId, bookId) { transport.refresh() }
    if (!transport.ready) return null
    val scope = rememberCoroutineScope()
    val conversation = remember(transport, readerId, bookId) { VoiceConversation(transport, scope) }
    DisposableEffect(conversation) {
        val stop = model.platform.watchVisibility { visible -> if (!visible) conversation.background() }
        onDispose { stop(); conversation.end() }
    }
    return conversation
}

/**
 * The conversation (#211): what it is about, the WordPerch waveform that moves while the reader speaks or an answer
 * plays, whether the microphone is on, the words heard or said now and the ones before, where the conversation goes
 * and how answers arrive, and round controls for the phase's action and End. Focus starts on the action the phase
 * calls for.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun VoicePanel(conversation: VoiceConversation, modifier: Modifier = Modifier, onEnd: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val phase = conversation.phase
    val at = conversation.passage ?: return
    val body = if (tv) 26f else 15f
    val small = if (tv) 22f else 13f
    val first = remember { FocusRequester() }
    LaunchedEffect(phase, conversation.canHear) { runCatching { delay(60); first.requestFocus() } }
    val typed = rememberTextFieldState()
    fun end() { conversation.end(); onEnd() }

    Column(modifier, verticalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 14.dp)) {
        // What the conversation is about.
        WpText(listOfNotNull(at.bookTitle.ifBlank { null }, at.chapter).joinToString(" · ").ifBlank { stringResource(Res.string.study_voice_this_book) },
            small, c.text3, maxLines = 1)
        val moving = phase == VoicePhase.LISTENING || phase == VoicePhase.ANSWERING || conversation.playing
        // A phone on its side has no room to spare: the controls come first there.
        if (!wordperch.ui.screens.LocalShortPhone.current) TalkWave(moving, if (tv) 150.dp else 132.dp)

        // While the microphone is live the panel says so in words, beside the system's own indicator.
        val urgent = phase == VoicePhase.DROPPED || phase == VoicePhase.DENIED
        Row(Modifier.align(Alignment.CenterHorizontally).clip(CircleShape)
            .background(if (phase == VoicePhase.LISTENING) c.error.copy(alpha = 0.16f) else c.fill1)
            .padding(horizontal = if (tv) 20.dp else 14.dp, vertical = if (tv) 10.dp else 7.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 8.dp)) {
            if (phase == VoicePhase.LISTENING) {
                Box(Modifier.size(if (tv) 12.dp else 8.dp).clip(CircleShape).background(c.error))
                val micOn = stringResource(Res.string.study_voice_mic_on)
                WpText(micOn, small, c.text1, Modifier.semantics { contentDescription = micOn }, weight = FontWeight.Medium, maxLines = 1)
            } else Activity(phase in setOf(VoicePhase.THINKING, VoicePhase.ANSWERING, VoicePhase.CONNECTING), tv)
        }
        // The status, announced politely; a lost connection or a refusal interrupts.
        WpText(conversation.status(), body, c.text2, Modifier.fillMaxWidth().semantics {
            liveRegion = if (urgent) LiveRegionMode.Assertive else LiveRegionMode.Polite
        }, align = androidx.compose.ui.text.style.TextAlign.Center, lineHeight = 1.35f)

        // The words heard now, or the latest answer, large; the conversation before them, smaller.
        val now = conversation.hearing.takeIf { it.isNotBlank() }?.let { "“$it”" } ?: conversation.lines.lastOrNull()?.let { line ->
            if (line.fromReader) "“${line.text.trim()}”"
            else if (line.interrupted) stringResource(Res.string.study_voice_now_stopped, line.text.trim()) else line.text.trim()
        }
        val earlier = if (conversation.hearing.isNotBlank()) conversation.lines else conversation.lines.dropLast(1)
        if (earlier.isNotEmpty()) {
            val scroll = rememberScrollState()
            LaunchedEffect(earlier.size) { scroll.scrollTo(scroll.maxValue) }
            Column(Modifier.fillMaxWidth().heightIn(max = if (tv) 150.dp else 110.dp).verticalScroll(scroll),
                verticalArrangement = Arrangement.spacedBy(6.dp)) {
                for (line in earlier) {
                    val said = line.text.trim()
                    WpText(stringResource(when {
                        line.fromReader && line.interrupted -> Res.string.study_voice_line_you_stopped
                        line.fromReader -> Res.string.study_voice_line_you
                        line.interrupted -> Res.string.study_voice_line_answer_stopped
                        else -> Res.string.study_voice_line_answer
                    }, said), small,
                        if (line.fromReader) c.text3 else c.text2, lineHeight = 1.4f)
                }
            }
        }
        now?.let { WpText(it, if (tv) 32f else 21f, c.text1, Modifier.fillMaxWidth(), weight = FontWeight.Medium, lineHeight = 1.3f, maxLines = 6) }

        // Where the conversation goes, and how answers arrive.
        FlowRow(horizontalArrangement = Arrangement.spacedBy(if (tv) 28.dp else 16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Detail(stringResource(Res.string.study_voice_scope), stringResource(Res.string.study_voice_book_only), small)
            Detail(stringResource(Res.string.study_voice_account), conversation.account, small)
            Detail(stringResource(Res.string.study_voice_audio), if (conversation.replies == VoiceReplies.SPOKEN) conversation.audioDestination
                else stringResource(Res.string.study_voice_audio_off), small)
        }
        WpSegmented(listOf(stringResource(Res.string.study_voice_spoken), stringResource(Res.string.study_voice_text_only)), if (conversation.replies == VoiceReplies.SPOKEN) 0 else 1,
            { conversation.choose(if (it == 0) VoiceReplies.SPOKEN else VoiceReplies.TEXT) }, Modifier.fillMaxWidth())

        val typing = !tv && (phase in setOf(VoicePhase.READY, VoicePhase.TIMED_OUT) ||
            phase == VoicePhase.DENIED && conversation.microphoneDenied)
        // The phase's action first, where focus starts; End is always last.
        Row(Modifier.fillMaxWidth().padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(if (tv) 40.dp else 28.dp, Alignment.CenterHorizontally)) {
            val lead = Modifier.focusRequester(first)
            when (phase) {
                VoicePhase.CONNECTING -> RoundAction(stringResource(Res.string.study_stop), WpIcons.x, ::end, lead)
                VoicePhase.READY, VoicePhase.TIMED_OUT ->
                    if (conversation.canHear) RoundAction(stringResource(Res.string.study_voice_speak), WpIcons.mic, conversation::speak, lead)
                VoicePhase.LISTENING -> RoundAction(stringResource(Res.string.study_voice_stop_listening), WpIcons.micOff, conversation::interrupt, lead,
                    caption = stringResource(Res.string.study_voice_mute))
                VoicePhase.THINKING, VoicePhase.ANSWERING -> RoundAction(stringResource(Res.string.study_stop), WpIcons.square, conversation::interrupt, lead,
                    caption = stringResource(Res.string.study_voice_interrupt))
                VoicePhase.DROPPED -> RoundAction(stringResource(Res.string.study_voice_reconnect), WpIcons.refreshCw, conversation::resume, lead)
                VoicePhase.PAUSED -> RoundAction(stringResource(Res.string.study_continue), WpIcons.play, conversation::resume, lead)
                VoicePhase.DENIED, VoicePhase.ENDED -> Unit
            }
            val leadless = phase == VoicePhase.DENIED || (phase in setOf(VoicePhase.READY, VoicePhase.TIMED_OUT) && !conversation.canHear)
            RoundAction(stringResource(Res.string.study_voice_end), WpIcons.x, ::end, if (leadless && !typing) lead else Modifier,
                caption = stringResource(Res.string.study_voice_end_short), danger = true)
        }
        if (typing) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val field = if (!conversation.canHear) Modifier.weight(1f).focusRequester(first) else Modifier.weight(1f)
            WpField(typed, if (conversation.lines.isEmpty()) stringResource(Res.string.study_voice_type_question) else stringResource(Res.string.study_voice_type_follow_up), field, icon = WpIcons.messageCircle)
            WpButton(stringResource(Res.string.study_voice_send), { conversation.type(typed.text.toString()); typed.clearText() }, kind = ButtonKind.SECONDARY,
                enabled = typed.text.isNotBlank(), compact = true)
        }
        WpText(if (tv) stringResource(Res.string.study_voice_privacy_tv)
            else stringResource(Res.string.study_voice_privacy), small, c.text4, lineHeight = 1.35f)
    }
}

/**
 * A round control with its word beneath, as a call's controls are. [label] is what it does for a screen reader and the
 * remote; [caption] is the short word shown, such as End for End conversation.
 */
@Composable
private fun RoundAction(label: String, icon: wordperch.ui.kit.WpIcon, onClick: () -> Unit, modifier: Modifier = Modifier,
    caption: String = label, danger: Boolean = false) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val fill = when {
        i.focused && tv -> c.primary
        danger -> c.error
        i.hovered || i.pressed -> c.fill2
        else -> c.fill1
    }
    val ink = when {
        i.focused && tv -> c.textOnPrimary
        danger -> Color.White
        else -> c.text1
    }
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 7.dp)) {
        Box(modifier.size(if (tv) 88.dp else 60.dp).clip(CircleShape).background(fill)
            .wpTap(i, onClick, role = androidx.compose.ui.semantics.Role.Button).semantics { contentDescription = label },
            contentAlignment = Alignment.Center) {
            WpIconView(icon, if (tv) 34f else 24f, ink)
        }
        WpText(caption, if (tv) 22f else 13f, c.text2, Modifier.clearAndSetSemantics { }, maxLines = 1)
    }
}

/**
 * The WordPerch waveform: bars in the app's tide accent, tallest in the middle and quieter towards the ends, that
 * rise and fall while the reader speaks or an answer plays and rest low otherwise. Under Reduce Motion they hold still.
 * It shows activity, not the sound itself.
 */
@Composable
internal fun TalkWave(moving: Boolean, height: androidx.compose.ui.unit.Dp, modifier: Modifier = Modifier) {
    val c = wp.colors
    val tide = c.accent("tide") ?: c.primary
    val bars = 23
    val live = moving && !wp.reduceMotion
    val wave = rememberInfiniteTransition()
    val t by wave.animateFloat(0f, (2 * kotlin.math.PI).toFloat(), infiniteRepeatable(tween(Motion.SPIN, easing = androidx.compose.animation.core.LinearEasing)))
    val calm by androidx.compose.animation.core.animateFloatAsState(if (moving) 1f else 0f, tween(Motion.FADE))
    Box(modifier.fillMaxWidth().height(height).clip(androidx.compose.foundation.shape.RoundedCornerShape(if (wp.isTv) 32.dp else 26.dp))
        .background(androidx.compose.ui.graphics.Brush.radialGradient(listOf(tide.copy(alpha = 0.18f), c.fill1)))
        .clearAndSetSemantics { }
        .drawBehind {
            val gap = size.width * 0.012f
            val span = size.width * 0.66f
            val w = (span - gap * (bars - 1)) / bars
            val left = (size.width - span) / 2
            for (i in 0 until bars) {
                val shape = kotlin.math.sin(kotlin.math.PI * (i + 0.5) / bars).toFloat()
                val pulse = if (live) 0.55f + 0.45f * kotlin.math.sin(t + i * 0.7f) else 0.8f
                val level = 0.16f + 0.84f * shape * (0.3f + 0.7f * calm * pulse)
                val h = size.height * 0.62f * level
                val x = left + i * (w + gap)
                drawRoundRect(if (i > bars * 0.7f) tide.copy(alpha = 0.45f) else tide,
                    androidx.compose.ui.geometry.Offset(x, (size.height - h) / 2), androidx.compose.ui.geometry.Size(w, h),
                    androidx.compose.ui.geometry.CornerRadius(w / 2, w / 2))
            }
        })
}

@Composable
private fun Detail(label: String, value: String, size: Float) {
    val c = wp.colors
    val described = stringResource(Res.string.study_voice_detail, label, value)
    Row(Modifier.semantics(mergeDescendants = true) { contentDescription = described },
        horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText(label, size, c.text3, maxLines = 1)
        WpText(value, size, c.text1, weight = FontWeight.Medium, maxLines = 1)
    }
}

/** Three dots that breathe while the conversation works; still under Reduce Motion. */
@Composable
private fun Activity(working: Boolean, tv: Boolean) {
    val c = wp.colors
    val dot = if (tv) 10.dp else 6.dp
    val still = wp.reduceMotion || !working
    Row(Modifier.clearAndSetSemantics { }, horizontalArrangement = Arrangement.spacedBy(dot / 2)) {
        if (still) repeat(3) { Box(Modifier.size(dot).clip(CircleShape).background(if (working) c.primary else c.control)) }
        else {
            val pulse = rememberInfiniteTransition()
            repeat(3) { i ->
                val level by pulse.animateFloat(0.35f, 1f, infiniteRepeatable(tween(Motion.EMPHASIS, delayMillis = i * Motion.QUICK), RepeatMode.Reverse))
                Box(Modifier.size(dot).graphicsLayer { alpha = level }.clip(CircleShape).background(c.primary))
            }
        }
    }
}
