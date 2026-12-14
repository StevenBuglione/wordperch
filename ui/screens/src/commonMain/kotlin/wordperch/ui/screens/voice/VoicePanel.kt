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
 * The conversation's controls: what it is about, the account, where audio plays, how answers arrive,
 * its status, and stop and end. Focus starts on the action the phase calls for.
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

    Column(modifier, verticalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 12.dp)) {
        // What the conversation is about.
        WpText(listOfNotNull(at.bookTitle.ifBlank { null }, at.chapter).joinToString(" · ").ifBlank { "This book" },
            small, c.text3, maxLines = 1)
        WpText(at.excerpt, if (tv) 26f else 15f, c.text2, book = true, maxLines = if (tv) 2 else 3, lineHeight = 1.4f)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(if (tv) 28.dp else 16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Detail("Scope", "This book only", small)
            Detail("Account", conversation.account, small)
            Detail("Audio", if (conversation.replies == VoiceReplies.SPOKEN) conversation.audioDestination else "Off, text only", small)
        }
        WpSegmented(listOf("Spoken answers", "Text only"), if (conversation.replies == VoiceReplies.SPOKEN) 0 else 1,
            { conversation.choose(if (it == 0) VoiceReplies.SPOKEN else VoiceReplies.TEXT) }, Modifier.fillMaxWidth())

        // The status, announced politely; a lost connection or a refusal interrupts.
        val urgent = phase == VoicePhase.DROPPED || phase == VoicePhase.DENIED
        val status = conversation.status()
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Activity(phase in setOf(VoicePhase.LISTENING, VoicePhase.THINKING, VoicePhase.ANSWERING, VoicePhase.CONNECTING), tv)
            WpText(status, body, c.text1, Modifier.weight(1f).semantics {
                liveRegion = if (urgent) LiveRegionMode.Assertive else LiveRegionMode.Polite
            }, weight = FontWeight.Medium, lineHeight = 1.35f)
        }
        // While the microphone is live the panel says so in words, beside the system's own indicator.
        if (phase == VoicePhase.LISTENING) Row(
            Modifier.clip(CircleShape).background(c.error.copy(alpha = 0.16f)).padding(horizontal = if (tv) 18.dp else 12.dp, vertical = if (tv) 8.dp else 5.dp)
                .semantics(mergeDescendants = true) { contentDescription = "Microphone on" },
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp),
        ) {
            WpIconView(WpIcons.mic, if (tv) 22f else 14f, c.error)
            WpText("Microphone on", small, c.text1, weight = FontWeight.Medium, maxLines = 1)
        }

        if (conversation.lines.isNotEmpty() || conversation.hearing.isNotBlank()) {
            val scroll = rememberScrollState()
            LaunchedEffect(conversation.lines.size, conversation.lines.lastOrNull()?.text?.length) { scroll.scrollTo(scroll.maxValue) }
            Column(Modifier.fillMaxWidth().heightIn(max = if (tv) 260.dp else 220.dp).verticalScroll(scroll),
                verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for (line in conversation.lines) {
                    val who = if (line.fromReader) "You" else "Answer"
                    WpText("$who: ${line.text.trim()}" + if (line.interrupted) " (stopped)" else "", body,
                        if (line.fromReader) c.text2 else c.text1, lineHeight = 1.4f)
                }
                if (conversation.hearing.isNotBlank()) WpText("You: ${conversation.hearing}", body, c.text3, lineHeight = 1.4f)
            }
        }

        val typing = !tv && (phase in setOf(VoicePhase.READY, VoicePhase.TIMED_OUT) ||
            phase == VoicePhase.DENIED && conversation.microphoneDenied)
        // The phase's main action first, where focus starts; End is always last.
        FlowRow(horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 10.dp), verticalArrangement = Arrangement.spacedBy(10.dp),
            itemVerticalAlignment = Alignment.CenterVertically) {
            val lead = Modifier.focusRequester(first)
            when (phase) {
                VoicePhase.CONNECTING -> WpButton("Stop", ::end, lead, icon = WpIcons.x)
                VoicePhase.READY, VoicePhase.TIMED_OUT ->
                    if (conversation.canHear) WpButton("Speak", conversation::speak, lead, icon = WpIcons.mic)
                VoicePhase.LISTENING -> WpButton("Stop listening", conversation::interrupt, lead, icon = WpIcons.x)
                VoicePhase.THINKING, VoicePhase.ANSWERING -> WpButton("Stop", conversation::interrupt, lead, icon = WpIcons.pause)
                VoicePhase.DROPPED -> WpButton("Reconnect", conversation::resume, lead, icon = WpIcons.refreshCw)
                VoicePhase.PAUSED -> WpButton("Continue", conversation::resume, lead, icon = WpIcons.play)
                VoicePhase.DENIED, VoicePhase.ENDED -> Unit
            }
            val leadless = phase == VoicePhase.DENIED || (phase in setOf(VoicePhase.READY, VoicePhase.TIMED_OUT) && !conversation.canHear)
            WpButton("End conversation", ::end, if (leadless && !typing) lead else Modifier, kind = ButtonKind.SECONDARY, icon = WpIcons.x)
        }
        if (typing) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val field = if (!conversation.canHear) Modifier.weight(1f).focusRequester(first) else Modifier.weight(1f)
            WpField(typed, if (conversation.lines.isEmpty()) "Or type a question" else "Or type a follow-up", field, icon = WpIcons.messageCircle)
            WpButton("Send", { conversation.type(typed.text.toString()); typed.clearText() }, kind = ButtonKind.SECONDARY,
                enabled = typed.text.isNotBlank(), compact = true)
        }
        WpText(if (tv) "Nothing listens until you choose Speak. Back ends and forgets the conversation."
            else "Nothing listens until you choose Speak. Ending forgets this conversation.", small, c.text4, lineHeight = 1.35f)
    }
}

@Composable
private fun Detail(label: String, value: String, size: Float) {
    val c = wp.colors
    Row(Modifier.semantics(mergeDescendants = true) { contentDescription = "$label: $value" },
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
