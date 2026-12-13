@file:OptIn(kotlin.js.ExperimentalWasmJsInterop::class)

package wordperch.web

import wordperch.study.providers.Capability
import wordperch.study.providers.Distribution
import wordperch.study.providers.InferencePath
import wordperch.study.providers.Modalities
import wordperch.study.providers.Modality
import wordperch.study.providers.Permission
import wordperch.study.VoiceUsage
import androidx.compose.animation.core.*
import androidx.compose.foundation.Canvas
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import kotlin.math.abs
import kotlin.math.sin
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
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull
import wordperch.study.HighlightTarget
import wordperch.client.ReaderBookmarkInput
import wordperch.client.WordPerchClient
import wordperch.client.VoiceBookmarkTurn
import wordperch.client.VoiceBookmarkTurn.Receipt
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
private fun estimate(): String = js("window.wpVoice.estimate")
private fun stopped(): Boolean = js("window.wpVoice.stopped")
private fun start(spoken: Boolean, verify: (String) -> Boolean, onEvent: (String, String) -> Unit): Boolean =
    js("window.wpVoice.start(verify, onEvent, spoken)")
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
    var spoken by remember { mutableStateOf(true) }
    var saved by remember { mutableStateOf(false) }
    var receipt by remember(turn) { mutableStateOf(Receipt.NONE) }
    var reviewing by remember(turn) { mutableStateOf(false) }
    var recovered by remember(turn) { mutableStateOf(false) }
    var retry by remember(turn) { mutableStateOf(false) }
    var expired by remember(turn) { mutableStateOf(false) }
    var interrupted by remember { mutableStateOf(false) }
    var withdrawn by remember { mutableStateOf(false) }
    val active = phase in setOf(Phase.STARTING, Phase.LISTENING, Phase.SAVING, Phase.REPLY, Phase.SPEAKING)
    fun closeTurn() {
        turn.stop()
        receipt = turn.receipt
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
        val accepted = start(spoken, { spoken && phase == Phase.REPLY && turn.acceptsReply(it) }) { event, command ->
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
                event == "withdraw" && phase == Phase.LISTENING -> {
                    withdrawn = turn.withdraw(command)
                    end(if (withdrawn) Phase.STOPPED else Phase.FAILED)
                }
                event == "bookmark" && phase == Phase.LISTENING -> {
                    phase = Phase.SAVING
                    // The server retains a completed receipt for two minutes. Start
                    // this shorter local window before sending the commit.
                    scope.launch { delay(120_000); expired = true }
                    scope.launch {
                        try {
                            check(bookmarkAvailable() && turn.save(command))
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
                event == "silent" && !spoken && saved && phase == Phase.REPLY -> end(Phase.COMPLETE)
                event == "speaking" && spoken && phase == Phase.REPLY -> phase = Phase.SPEAKING
                event == "complete" && phase == Phase.SPEAKING -> end(Phase.COMPLETE)
                event == "failed" && phase !in setOf(Phase.STOPPED, Phase.COMPLETE) -> end(Phase.FAILED)
            }
        }
        if (!accepted) end(Phase.FAILED)
    }
    val c = wp.colors
    val viewport = androidx.compose.ui.platform.LocalWindowInfo.current.containerSize
    // A rotated touch phone keeps single-column Settings. Split views also need room for the sidebar.
    val headerWidth = if (wp.isPhone) 520.dp else 800.dp
    val compact = with(androidx.compose.ui.platform.LocalDensity.current) {
        viewport.height.toDp() < 520.dp && viewport.width.toDp() >= headerWidth
    }
    val tone = c.position
    val glow by animateFloatAsState(if (active) .20f else .09f, if (wp.reduceMotion) snap() else spring())
    val signingIn = account == "connecting"
    val connected = account == "connected"
    val idle = phase == Phase.READY
    val settled = account == "ended" || account == "unknown"
    val pendingReceipt = receipt == Receipt.UNCONFIRMED
    val canReview = settled && !active && !expired && (pendingReceipt || receipt == Receipt.VERIFIED)
    // Stop and Check can occupy the same spot as Undo. Finish a double tap
    // or key repeat on the old action before accepting a removal.
    var undoReady by remember(turn, receipt, canReview) { mutableStateOf(false) }
    if (canReview && receipt == Receipt.VERIFIED) LaunchedEffect(turn) {
        delay(600)
        undoReady = true
    }
    fun review(expected: Receipt) {
        if (!canReview || reviewing || receipt != expected || expired) return
        if (expected == Receipt.VERIFIED && !undoReady) return
        reviewing = true
        scope.launch {
            try {
                withTimeoutOrNull(8_000) {
                    if (expected == Receipt.VERIFIED) turn.undo() else turn.checkSaved()
                }
            } catch (e: CancellationException) { throw e }
            catch (_: Throwable) {
                // The turn records ambiguous responses. Never retry a removal.
            } finally {
                receipt = turn.receipt
                saved = receipt == Receipt.VERIFIED
                recovered = saved && expected == Receipt.UNCONFIRMED
                retry = receipt == Receipt.UNCONFIRMED
                reviewing = false
            }
        }
    }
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
        Brush.linearGradient(listOf(tone.copy(alpha = glow), c.control))).padding(if (compact) 12.dp else 18.dp),
        verticalArrangement = Arrangement.spacedBy(if (compact) 8.dp else 14.dp)) {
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
            if (compact && idle && connected) SpokenReply(spoken, compact = true) {
                if (phase == Phase.READY) spoken = !spoken
            }
            WpIconButton(WpIcons.x, "Exit voice preview", ::leave)
        }
        if (!compact && !settled && account != "ending" && !saved) VoiceWave(active)
        val headline = when (phase) {
            Phase.READY -> when {
                signingIn && !practice -> "Continue in your browser"
                account == "ending" || account == "ended" -> "Voice stayed off"
                account == "unknown" -> if (practice) "Practice ended early" else "Check your ChatGPT account"
                connected -> "“Please add a bookmark here.”"
                else -> "Try a bookmark in The Lantern"
            }
            Phase.STARTING -> "Connecting to your voice session…"
            Phase.LISTENING -> if (mode == "mic") "Say “Please add a bookmark here” or “Cancel”" else "Listening to the sample…"
            Phase.SAVING -> "Saving your place…"
            Phase.REPLY -> if (spoken) "Bookmark saved • Checking reply…" else "Bookmark saved in The Lantern"
            Phase.SPEAKING -> "Bookmark saved • Playing reply"
            Phase.COMPLETE -> "Bookmark saved in The Lantern"
            Phase.STOPPED -> when {
                withdrawn -> "Cancelled • No bookmark added"
                interrupted -> "Reply stopped • Bookmark saved"
                pendingReceipt -> "Voice stopped • Save unconfirmed"
                else -> "Voice stopped"
            }
            Phase.FAILED -> if (saved) "Bookmark saved in The Lantern" else "Session ended without a verified bookmark."
        }
        WpText(when {
            reviewing -> if (pendingReceipt) "Checking your bookmark…" else "Removing your bookmark…"
            receipt == Receipt.REMOVED -> "Bookmark removed"
            receipt == Receipt.REMOVAL_UNKNOWN -> "Removal unconfirmed"
            recovered -> "Bookmark verified in The Lantern"
            pendingReceipt && !active -> "Voice stopped • Save unconfirmed"
            else -> headline
        }, if (idle && connected) 25f else 20f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            weight = if (idle && connected) FontWeight.Normal else FontWeight.SemiBold, book = idle && connected, lineHeight = 1.25f)
        WpText(when {
            account == "unknown" && practice -> "No account was used. You can close this preview."
            idle && account == "unknown" -> "We couldn’t confirm sign-out. Check your active sessions in ChatGPT."
            idle && signingIn -> if (practice) "Preparing a temporary book. No account is needed."
                else "Return here after signing in. Your microphone is off and nothing will play until you choose to start."
            idle && account in setOf("ended", "ending") -> "No audio request was made. You can close this preview."
            idle && !connected && practice -> "Practice connecting, saving your place and signing out. No account or microphone needed."
            idle && !connected -> "Sign in for one voice session. Starting voice may use your plan or credits. Your library stays private."
            receipt == Receipt.REMOVED -> "Your reading position is unchanged. Voice is off."
            receipt == Receipt.REMOVAL_UNKNOWN -> "Check your bookmarks in The Lantern. WordPerch won’t repeat the removal."
            expired && pendingReceipt -> "The receipt has expired. Check your bookmarks in The Lantern."
            pendingReceipt && retry -> "Couldn’t reach the server. Check again when you’re online."
            pendingReceipt && !active -> "Check the original save without repeating the command or restarting voice."
            receipt == Receipt.UNAVAILABLE -> "WordPerch couldn’t verify this action. Check your bookmarks in The Lantern."
            recovered -> "The original save was confirmed. No more audio will play."
            interrupted -> "Your bookmark is in The Lantern. No more audio will play."
            phase == Phase.FAILED && saved && !spoken -> "Your bookmark was verified. The connection ended."
            phase == Phase.FAILED && saved -> "WordPerch checked your bookmark. We couldn’t verify the spoken reply. No need to repeat the command."
            phase == Phase.FAILED -> "The sample has ended. No automatic retry was made."
            withdrawn -> "Voice stopped. Your reading place is unchanged."
            phase == Phase.STOPPED -> "The voice session ended. The sample book closes with this preview."
            phase == Phase.COMPLETE -> "Session ended. This sample book and its bookmark disappear when you close the preview."
            phase == Phase.REPLY -> if (spoken) "Your place is saved. You can stop without waiting for a spoken reply."
                else "On-screen confirmation only."
            phase == Phase.SPEAKING -> "Your bookmark is in The Lantern. You can stop playback at any time."
            mode == "mic" -> "One request in a sample book. OpenAI receives up to 15 seconds of microphone audio. Uses your plan or credits."
            mode == "offline" -> "One bookmark in a temporary book. No account, microphone or credits."
            else -> "OpenAI receives this sample audio using your ChatGPT plan or credits. Your microphone stays off."
        }, 14f, c.text2, lineHeight = 1.38f)
        if (settled && !practice) {
            val amount = estimate()
            if (!stopped()) WpText("Voice stop unconfirmed. Check your Codex usage before starting again.", 15f, c.error)
            if (!idle && account == "unknown") WpText("Sign-out unconfirmed. Check your active sessions in ChatGPT.", 15f, c.error)
            if (amount.isNotEmpty()) UsageEstimate(VoiceUsage.creditEstimate(amount))
        }
        if (!compact && idle && connected) SpokenReply(spoken) { if (phase == Phase.READY) spoken = !spoken }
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
            val replying = spoken && (phase == Phase.REPLY || phase == Phase.SPEAKING)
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
        if (settled) BoxWithConstraints(Modifier.fillMaxWidth()) {
            val reviewAction: @Composable (Modifier) -> Unit = { modifier ->
                val expected = receipt
                key(expected) {
                    WpButton(if (pendingReceipt) "Check bookmark" else "Undo bookmark", { review(expected) },
                        modifier, kind = if (pendingReceipt) ButtonKind.PRIMARY else ButtonKind.SECONDARY,
                        enabled = !reviewing && (pendingReceipt || undoReady))
                }
            }
            val home: @Composable (Modifier) -> Unit = { modifier ->
                WpButton("Back to Home", ::leave, modifier, icon = WpIcons.bookOpen,
                    kind = if (pendingReceipt && canReview) ButtonKind.SECONDARY else ButtonKind.PRIMARY)
            }
            if (!canReview) home(Modifier.fillMaxWidth())
            else if (maxWidth >= 440.dp) Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                reviewAction(Modifier.weight(1f))
                home(Modifier.weight(1f))
            } else Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                reviewAction(Modifier.fillMaxWidth())
                home(Modifier.fillMaxWidth())
            }
        }
    }
}

/** A decorative waveform moves only during the active turn. It consumes no audio data. */
@Composable
private fun VoiceWave(active: Boolean) {
    val color = wp.colors.position
    val moving = active && !wp.reduceMotion
    val sweep = if (moving) rememberInfiniteTransition().animateFloat(0f, 6.2831855f,
        infiniteRepeatable(tween(2300, easing = LinearEasing))) else null
    Canvas(Modifier.fillMaxWidth().height(54.dp)) {
        val phase = sweep?.value ?: 0f
        val n = (size.width / 6.dp.toPx()).toInt().coerceIn(30, 100)
        val step = size.width / n
        for (i in 0 until n) {
            val x = (i + .5f) * step
            val u = (i + .5f) / n
            val envelope = sin(u * 3.1415927f)
            val height = abs(sin(u * 14f + phase) * .56f + sin(u * 32f - phase) * .32f + sin(u * 52f) * .12f)
            val half = size.height * .46f * envelope * (.11f + .89f * height)
            drawLine(color.copy(alpha = .22f + .74f * envelope), Offset(x, center.y - half),
                Offset(x, center.y + half), step * .50f, StrokeCap.Round)
        }
    }
}

@Composable
private fun SpokenReply(enabled: Boolean, compact: Boolean = false, toggle: () -> Unit) {
    val interaction = rememberInteraction()
    val c = wp.colors
    Row((if (compact) Modifier else Modifier.fillMaxWidth()).clip(RoundedCornerShape(16.dp))
        .background(if (interaction.focused) c.fill2 else c.fill1)
        .semantics(mergeDescendants = true) { toggleableState = ToggleableState(enabled) }
        .wpTap(interaction, toggle, role = Role.Switch).padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(if (compact) Modifier else Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            WpText("Spoken reply", 16f, c.text1, weight = FontWeight.SemiBold)
            if (!compact) WpText(if (enabled) "After the save is verified" else "Confirm on screen only", 14f, c.text2, lineHeight = 1.3f)
        }
        WpSwitch(enabled)
    }
}

@Composable
private fun UsageEstimate(credits: String?) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill1)
        .semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }.padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(5.dp)) {
        WpText("This voice session", 14f, c.text2)
        WpText(when (credits) {
            null -> "Usage unconfirmed"
            "1" -> "Estimated 1 credit"
            else -> "Estimated $credits credits"
        }, 18f, c.text1, weight = FontWeight.SemiBold)
        WpText(if (credits == null) "Your plan may have been charged. Check Codex usage before trying again."
            else "Codex provided this estimate. Your final usage may differ.", 14f, c.text2, lineHeight = 1.36f)
    }
}
