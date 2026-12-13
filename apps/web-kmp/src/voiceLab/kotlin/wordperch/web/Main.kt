@file:OptIn(kotlin.js.ExperimentalWasmJsInterop::class)

package wordperch.web

import wordperch.study.providers.Capability
import wordperch.study.providers.Distribution
import wordperch.study.providers.InferencePath
import wordperch.study.providers.Modalities
import wordperch.study.providers.Modality
import wordperch.study.providers.Permission
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.ComposeViewport
import kotlinx.coroutines.launch
import kotlinx.coroutines.CoroutineStart
import wordperch.study.HighlightTarget
import wordperch.client.ReaderBookmarkInput
import wordperch.client.WordPerchClient
import wordperch.client.VoiceBookmarkTurn
import wordperch.ui.kit.*
import wordperch.ui.screens.settings.LocalVoicePreview
import wordperch.ui.screens.startWordPerchWeb

@OptIn(ExperimentalComposeUiApi::class)
fun main() {
    require(eligible())
    startWordPerchWeb { content ->
        ComposeViewport("app") {
            CompositionLocalProvider(LocalVoicePreview provides { client, reader, exit -> VoiceSample(client, reader, exit) }) { content() }
        }
    }
}

private fun eligible(): Boolean = js("""window === top && location.origin === window.wpVoice?.origin && location.hostname === '127.0.0.1'""")
private fun sampleId(): String = js("window.wpVoice.book")
private fun source(): String = js("window.wpVoice.source")
private fun start(verify: (String) -> Boolean, onEvent: (String, String) -> Unit): Boolean =
    js("window.wpVoice.start(verify, onEvent)")
private fun observe(listener: (String) -> Unit): Unit = js("window.wpVoice.observe(listener)")
private fun connect(): Unit = js("window.wpVoice.connect()")
private fun detach(): Unit = js("window.wpVoice.detach()")
private fun permitted(): Unit = js("window.wpVoice.permitted()")
private fun finish(): Unit = js("window.wpVoice.saved()")
private fun stop(): Unit = js("window.wpVoice.close()")

private enum class Phase { READY, STARTING, LISTENING, SAVING, REPLY, SPEAKING, COMPLETE, STOPPED, FAILED }

/** Only the disposable book in the launcher's fresh database can be changed. The audio
 * transport never receives book content, reader identity, locations, cookies or app authority. */
@Composable
private fun VoiceSample(client: WordPerchClient, reader: String, exit: () -> Unit) {
    val book = remember { sampleId().also { require(Regex("[0-9a-f-]{36}").matches(it)) } }
    val mode = remember { source() }
    val practice = mode == "offline"
    var account by remember { mutableStateOf("available") }
    val scope = rememberCoroutineScope()
    val turn = remember(client, reader, book) {
        VoiceBookmarkTurn(client, reader, book, ReaderBookmarkInput("a.xhtml", 0, HighlightTarget.sampleQuote))
    }
    var phase by remember { mutableStateOf(Phase.READY) }
    var saved by remember { mutableStateOf(false) }
    var pendingReceipt by remember { mutableStateOf(false) }
    var interrupted by remember { mutableStateOf(false) }
    val active = phase in setOf(Phase.STARTING, Phase.LISTENING, Phase.SAVING, Phase.REPLY, Phase.SPEAKING)
    fun closeTurn() {
        turn.stop()
        scope.launch(start = CoroutineStart.UNDISPATCHED) { turn.cancelPending() }
    }
    fun end(next: Phase) {
        phase = next
        stop()
        closeTurn()
    }
    fun leave() {
        // Exit never waits for the network or the spoken acknowledgment.
        end(Phase.STOPPED)
        exit()
    }
    DisposableEffect(client) {
        observe { account = it }
        onDispose {
            detach()
            closeTurn()
        }
    }
    // The media adapter handles its own Codex account. A text-only connection
    // cannot authorize voice, and a sample can never switch to a paid session.
    fun bookmarkAvailable(): Boolean {
        if (account != "connected" || !eligible()) return false
        val path = when (mode) {
            "offline" -> InferencePath.VOICE_SAMPLE
            "sample", "mic" -> InferencePath.CODEX
            else -> return false
        }
        return path.permits(Capability.bookmark,
            if (practice) Permission.OFFLINE_SAMPLE else Permission.CODEX_SESSION,
            Distribution.VOICE_PREVIEW, Modalities(setOf(Modality.VOICE), setOf(Modality.VOICE), true),
            setOf(Capability.bookmark))
    }
    fun begin() {
        if (phase != Phase.READY || !bookmarkAvailable()) return
        phase = Phase.STARTING
        val accepted = start({ phase == Phase.REPLY && turn.acceptsReply(it) }) { event, command ->
            when {
                event == "preparing" && phase == Phase.STARTING -> scope.launch {
                    try {
                        check(bookmarkAvailable() && turn.prepare() && bookmarkAvailable())
                        if (phase == Phase.STARTING) permitted()
                    } catch (_: Throwable) {
                        if (phase == Phase.STARTING) end(Phase.FAILED)
                    }
                }
                event == "listening" && phase == Phase.STARTING -> phase = Phase.LISTENING
                event == "bookmark" && phase == Phase.LISTENING -> {
                    phase = Phase.SAVING
                    pendingReceipt = true
                    scope.launch {
                        try {
                            check(bookmarkAvailable() && turn.save(command))
                            pendingReceipt = false
                            saved = true
                            if (phase == Phase.SAVING) {
                                phase = Phase.REPLY
                                finish()
                            }
                        } catch (_: Throwable) {
                            if (phase == Phase.SAVING) end(Phase.FAILED)
                        }
                    }
                }
                event == "speaking" && phase == Phase.REPLY -> phase = Phase.SPEAKING
                event == "complete" && phase == Phase.SPEAKING -> end(Phase.COMPLETE)
                event == "failed" && phase !in setOf(Phase.STOPPED, Phase.COMPLETE) -> end(Phase.FAILED)
            }
        }
        if (!accepted) end(Phase.FAILED)
    }
    val c = wp.colors
    val tone = c.position
    val glow by animateFloatAsState(if (active) .24f else .09f, if (wp.reduceMotion) snap() else spring())
    val signingIn = account == "connecting"
    val connected = account == "connected"
    val idle = phase == Phase.READY
    val title = when {
        practice -> "Voice practice"
        else -> "ChatGPT voice"
    }
    val status = when (account) {
        "connecting" -> if (practice) "Preparing practice…" else "Waiting for ChatGPT…"
        "connected" -> when {
            practice && active -> "Offline • Microphone off"
            practice -> "Practice ready"
            active && mode == "sample" -> "Codex • Microphone off"
            else -> "Signed in with Codex"
        }
        "ending" -> if (practice) "Ending practice…" else "Signing out of Codex…"
        "ended" -> if (practice) "Practice ended" else "Signed out of Codex"
        "unknown" -> if (practice) "Practice interrupted" else "Sign-out unconfirmed"
        else -> if (practice) "Offline • Sample book" else "Codex App Server • Preview"
    }
    Column(Modifier.padding(end = if (wp.isPhone) 0.dp else 20.dp)
        .widthIn(max = 660.dp).fillMaxWidth().clip(RoundedCornerShape(22.dp)).background(
        Brush.linearGradient(listOf(tone.copy(alpha = glow), c.control))).padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.size(44.dp).background(tone.copy(alpha = .16f), CircleShape), Alignment.Center) {
                WpIconView(when {
                    phase == Phase.SPEAKING -> WpIcons.volume2
                    phase == Phase.LISTENING -> WpIcons.audioLines
                    saved -> WpIcons.bookmark
                    !practice -> ProviderIcons.openai
                    else -> WpIcons.mic
                }, 23f, tone)
            }
            Column(Modifier.weight(1f)) {
                WpText(title, 19f, c.text1, weight = FontWeight.SemiBold)
                WpText(status, 14f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            }
            WpIconButton(WpIcons.x, "Exit voice preview", ::leave)
        }
        WpText(when (phase) {
            Phase.READY -> when {
                signingIn && !practice -> "Continue in your browser"
                account == "ending" || account == "ended" -> "Voice stayed off"
                account == "unknown" -> if (practice) "Practice ended early" else "Check your ChatGPT account"
                connected -> "“Please add a bookmark here.”"
                else -> "Try a bookmark in The Lantern"
            }
            Phase.STARTING -> "Connecting to your voice session…"
            Phase.LISTENING -> if (mode == "mic") "Listening… Say “Please add a bookmark here.”" else "Listening to the sample…"
            Phase.SAVING -> "Saving your place…"
            Phase.REPLY -> "Bookmark saved • Checking reply…"
            Phase.SPEAKING -> "Bookmark saved • Playing reply"
            Phase.COMPLETE -> "Bookmark saved in The Lantern"
            Phase.STOPPED -> when {
                interrupted -> "Reply stopped • Bookmark saved"
                pendingReceipt -> "Voice stopped • Save unconfirmed"
                else -> "Voice stopped"
            }
            Phase.FAILED -> if (saved) "Bookmark saved in The Lantern" else "Session ended without a verified bookmark."
        }, 18f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.32f)
        WpText(when {
            account == "unknown" && practice -> "No account was used. You can close this preview."
            account == "unknown" -> "We couldn’t confirm sign-out. Check your active sessions in ChatGPT."
            idle && signingIn -> if (practice) "Preparing a temporary book. No account is needed."
                else "Return here after signing in. Your microphone is off and nothing will play until you choose to start."
            idle && account in setOf("ended", "ending") -> "No audio request was made. You can close this preview."
            idle && !connected && practice -> "Practice connecting, saving your place and signing out. No account or microphone needed."
            idle && !connected -> "Sign in for one voice session. Starting voice may use your plan or credits. Your library stays private."
            pendingReceipt && !active -> "The save may have finished. Check your bookmarks before trying again. Nothing will be retried."
            interrupted -> "Your bookmark is in The Lantern. No more audio will play."
            phase == Phase.FAILED && saved -> "WordPerch checked your bookmark. We couldn’t verify the spoken reply. No need to repeat the command."
            phase == Phase.FAILED -> "The sample has ended. No automatic retry was made."
            phase == Phase.STOPPED -> "The voice session ended. The sample book closes with this preview."
            phase == Phase.COMPLETE -> "Session ended. This sample book and its bookmark disappear when you close the preview."
            phase == Phase.REPLY -> "Your place is saved in this sample book. You can stop without waiting for a spoken reply."
            phase == Phase.SPEAKING -> "Your bookmark is in The Lantern. You can stop playback at any time."
            mode == "mic" -> "One request in a sample book. OpenAI receives up to 15 seconds of microphone audio. Uses your plan or credits."
            mode == "offline" -> "A practice command saves one bookmark in a temporary book. Your microphone stays off."
            else -> "OpenAI receives a sample voice request. Uses your plan or credits. Your microphone stays off."
        }, 14f, c.text2, lineHeight = 1.38f)
        if (idle && account == "available") WpButton(if (practice) "Start practice" else "Sign in with ChatGPT",
            ::connect, Modifier.fillMaxWidth(), icon = if (practice) WpIcons.audioLines else ProviderIcons.openai)
        if (idle && signingIn) WpButton("Cancel", ::stop, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = WpIcons.x)
        if (idle && connected) BoxWithConstraints(Modifier.fillMaxWidth()) {
            val startAction: @Composable (Modifier) -> Unit = { modifier ->
                WpButton(if (mode == "mic") "Start microphone" else "Try sample",
                    ::begin, modifier, icon = if (mode == "mic") WpIcons.mic else WpIcons.bookmarkPlus)
            }
            val exitAction: @Composable (Modifier) -> Unit = { modifier ->
                WpButton(if (practice) "End practice" else "Sign out", ::stop, modifier, kind = ButtonKind.SECONDARY)
            }
            if (maxWidth >= 440.dp) {
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    startAction(Modifier.weight(1.3f))
                    exitAction(Modifier.weight(1f))
                }
            } else {
                Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                    startAction(Modifier.fillMaxWidth())
                    exitAction(Modifier.fillMaxWidth())
                }
            }
        }
        if (active) {
            val replying = phase == Phase.REPLY || phase == Phase.SPEAKING
            val label = when {
                replying -> "Stop reply"
                practice -> "Stop"
                else -> "Stop and sign out"
            }
            WpButton(label, {
                // Permission ends with this one turn. Interrupting a reply never
                // rolls back the verified bookmark or opens a new listening window.
                interrupted = saved
                end(Phase.STOPPED)
            }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = if (replying) WpIcons.pause else WpIcons.x)
        }
        if (account in setOf("ended", "unknown")) WpButton("Back to Home", ::leave,
            Modifier.fillMaxWidth(), icon = WpIcons.bookOpen)
    }
}
