package wordperch.ui.screens.settings

import wordperch.ui.tokens.Motion
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import wordperch.client.AiConnection
import wordperch.client.AiSignInStarted
import wordperch.client.ApiException
import wordperch.client.WordPerchClient
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpQrCode
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp

/**
 * The Connect sheet for one AI provider (#101). [qrOnly] shows only the QR code, which the reader's phone scans to sign
 * in there: always on a TV, and from Scan to sign in elsewhere. [reference] is a scanned QR code's handoff. The phone
 * first shows who is signing in, to what and where ([reader]), and redeems it only when the reader continues (#155).
 * The provider's token stays on the server: this sheet only ever holds a code the reader types at the provider.
 */
internal class AiSheetRequest(
    val connection: AiConnection, val qrOnly: Boolean = false, val reference: String? = null, val reader: String? = null,
)

/** Where the sheet is. Every step has its own words, and none of them is a dead end. */
internal enum class AiStep { STARTING, CONFIRM, CODE, PASTE, KEY, QR, DONE, EXPIRED, REFUSED, CANCELLED, FAILED }

/** What a sign-in account is, by category only, never an email or a name (#155). */
internal fun aiAccountCategory(connection: AiConnection): String = when (connection.state) {
    "connected" -> if (connection.method == "paste_code") "${connection.label} plan" else "Connected"
    "other_account" -> "Another kind of ${connection.label} account"
    "needs_sign_in" -> "Needs sign-in again"
    "unavailable" -> "Can’t check right now"
    "not_for_you" -> "Not available for your account yet"
    else -> "Not signed in"
}

/** What the phone says before it continues a QR sign-in: the reader, the provider and where they sign in (#155). */
internal fun aiHandoffCheck(connection: AiConnection, reader: String?): String =
    (if (reader != null) "You’re signing in to ${connection.label} as $reader" else "You’re signing in to ${connection.label}") +
        ", at ${connection.domain}. Continue only if you scanned this code yourself, on your own screen."


/** The sign-in surface the server is told about: where the reader is. A TV never signs in. */
internal fun aiSurface(phone: Boolean, tablet: Boolean): String = when {
    phone -> "phone"
    tablet -> "tablet"
    else -> "web"
}

/** "Connected · last used today", or what the row says in each other state. */
internal fun aiRowNote(connection: AiConnection, now: Long, tv: Boolean): String = when (connection.state) {
    "connected" -> "Connected · " + (connection.lastUsedAt?.let { "last used " + ago(it, now) } ?: "not used yet")
    "needs_sign_in" -> if (connection.method == "api_key") "Needs a new key. ${connection.domain} stopped accepting the one you added."
        else "Needs sign-in again. ${connection.domain} stopped accepting your sign-in."
    "other_account" -> "Signed in with a different account at ${connection.domain}."
    "unavailable" -> "Can’t check right now. Try again in a moment."
    "not_for_you" -> connection.reason ?: "Not available for your account yet."
    else -> if (tv) "Connect from your phone or the web." else when (connection.method) {
        "api_key" -> "Not connected. Uses your own API key."
        else -> "Not connected. You sign in at ${connection.domain}."
    }
}

internal fun ago(at: Long, now: Long): String {
    val days = ((now - at).coerceAtLeast(0) / 86_400).toInt()
    return when (days) {
        0 -> "today"
        1 -> "yesterday"
        in 2..13 -> "$days days ago"
        in 14..59 -> "${days / 7} weeks ago"
        else -> "${days / 30} months ago"
    }
}

/** The words for a step that ended without connecting, and the button that starts over. */
internal fun aiEnding(step: AiStep, domain: String): Pair<String, String> = when (step) {
    AiStep.EXPIRED -> "The code expired before the sign-in finished. Nothing was saved." to "Get a new code"
    AiStep.REFUSED -> "$domain didn’t allow the sign-in. Nothing was saved." to "Try again"
    AiStep.CANCELLED -> "The sign-in was cancelled. Nothing was saved." to "Start again"
    else -> "Couldn’t reach your server. Check your connection." to "Try again"
}

private fun nowSeconds(): Long = kotlin.time.Clock.System.now().epochSeconds

internal const val OPENROUTER_KEYS = "https://openrouter.ai/settings/keys"

/** What a reader needs to know before pasting a key. */
/** What to do with a key. As a key is [adding], OpenRouter's also says once what free models cost instead of money. */
internal fun keyHelp(connection: AiConnection, adding: Boolean = true): String = if (connection.provider == "openrouter")
    "Make a key at openrouter.ai with a credit limit, then paste it here. OpenRouter checks it before your server keeps it, " +
        "sealed and never shown again. Only your requests use it." + (if (!adding) "" else " Free models only is on: " +
        wordperch.ui.screens.setup.FREE_TRADE_OFF.replaceFirstChar { it.lowercase() })
else "Your key is sealed on your server and never shown again. Only your requests use it."

/**
 * The sheet itself, in the standard [WpSheet]. [scope] outlives the sheet, so closing it still cancels a sign-in under
 * way. [connected] runs once the provider has the reader signed in, before the sheet closes itself.
 */
@Composable
internal fun AiConnectSheet(
    request: AiSheetRequest, client: WordPerchClient, server: String, surface: String, scope: CoroutineScope,
    open: (String) -> Unit, copy: (String) -> Unit, modifier: Modifier, close: () -> Unit, connected: () -> Unit,
    /** For renders: the step to show at once. */
    initial: AiStep? = null,
) {
    val c = wp.colors
    val tv = wp.isTv
    val connection = request.connection
    var attempt by remember { mutableIntStateOf(0) }
    var step by remember { mutableStateOf(initial ?: AiStep.STARTING) }
    var started by remember { mutableStateOf<AiSignInStarted?>(null) }
    var qr by remember { mutableStateOf<String?>(null) }
    var qrExpires by remember { mutableStateOf(0L) }
    var problem by remember { mutableStateOf<String?>(null) }
    var copied by remember { mutableStateOf(false) }
    // A scanned QR code waits until the reader has seen whose sign-in it starts.
    var confirmed by remember { mutableStateOf(request.reference == null) }
    val finish by rememberUpdatedState(connected)
    val done by rememberUpdatedState(close)

    suspend fun showQr() {
        val handoff = client.aiHandoff(connection.provider, if (tv) "tv" else surface)
        qr = "${server.trimEnd('/')}/reader/?connect=${connection.provider}&handoff=${handoff.reference}"
        qrExpires = handoff.expiresAt
        step = AiStep.QR
    }

    // Start (and start again): the QR code on a TV, the key field, or the provider's own sign-in.
    LaunchedEffect(attempt, confirmed) {
        if (initial != null && attempt == 0 && initial != AiStep.STARTING) return@LaunchedEffect
        problem = null
        if (!confirmed) { step = AiStep.CONFIRM; return@LaunchedEffect }
        try {
            when {
                request.qrOnly -> showQr()
                connection.method == "api_key" -> step = AiStep.KEY
                else -> {
                    val begun = request.reference?.takeIf { attempt == 0 }
                        ?.let { client.redeemAiHandoff(connection.provider, it, surface) }
                        ?: client.beginAiSignIn(connection.provider, surface)
                    started = begun
                    step = if (begun.userCode != null) AiStep.CODE else AiStep.PASTE
                }
            }
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Throwable) {
            problem = (e as? ApiException)?.code?.let(::aiProblem)
            step = AiStep.FAILED
        }
    }
    // A device code: the server collects the token; the sheet only asks how the sign-in stands.
    LaunchedEffect(step, started) {
        val flow = started ?: return@LaunchedEffect
        if (step != AiStep.CODE) return@LaunchedEffect
        while (true) {
            delay(3000)
            if (nowSeconds() >= flow.expiresAt) { step = AiStep.EXPIRED; return@LaunchedEffect }
            val now = runCatching { client.aiSignInProgress(connection.provider, flow.flow).state }.getOrNull() ?: continue
            step = when (now) {
                "connected" -> AiStep.DONE
                "refused" -> AiStep.REFUSED
                "expired" -> AiStep.EXPIRED
                "cancelled" -> AiStep.CANCELLED
                else -> continue
            }
            return@LaunchedEffect
        }
    }
    // A QR code: the reader finishes on their phone, so watch for the connection to appear.
    LaunchedEffect(step, qr) {
        if (step != AiStep.QR || qr == null) return@LaunchedEffect
        while (true) {
            delay(3000)
            if (nowSeconds() >= qrExpires) { step = AiStep.EXPIRED; return@LaunchedEffect }
            val now = runCatching { client.aiConnections().connections.firstOrNull { it.provider == connection.provider } }.getOrNull()
            if (now?.state == "connected") { step = AiStep.DONE; return@LaunchedEffect }
        }
    }
    // Done: a check, then the sheet closes itself.
    LaunchedEffect(step) {
        if (step != AiStep.DONE || initial == AiStep.DONE) return@LaunchedEffect
        finish()
        delay(1600)
        done()
    }
    // Closing mid-sign-in cancels it on the server, so it stops asking the provider.
    DisposableEffect(Unit) {
        onDispose {
            val flow = started
            if (flow != null && step in setOf(AiStep.CODE, AiStep.PASTE)) scope.launch {
                runCatching { client.cancelAiSignIn(connection.provider, flow.flow) }
            }
        }
    }

    val title = when (step) {
        AiStep.DONE -> "Connected"
        AiStep.QR -> if (tv) "Connect ${connection.label}" else "Scan to sign in"
        else -> if (connection.method == "paste_code") "Sign in to ${connection.label}" else "Connect ${connection.label}"
    }
    // Leaves this sign-in for a QR code another device scans.
    fun scanInstead() {
        val gone = started
        started = null
        scope.launch {
            gone?.let { runCatching { client.cancelAiSignIn(connection.provider, it.flow) } }
            runCatching { showQr() }.onFailure { step = AiStep.FAILED }
        }
    }
    val body = if (tv) 24f else 15f
    WpSheet(title, modifier) {
        // Short screens, such as a phone on its side, scroll the sheet rather than cut it off.
        Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(wp.metrics.sheetGap.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        when (step) {
            AiStep.STARTING -> Waiting("Starting sign-in…")
            AiStep.CONFIRM -> {
                WpText(aiHandoffCheck(connection, request.reader), body, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Cancel", close, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                    WpButton("Continue", { confirmed = true }, Modifier.weight(1f))
                }
            }
            AiStep.CODE -> {
                val flow = started
                WpText("Enter this code at ${flow?.domain ?: connection.domain} to connect your account.", body, c.text2,
                    Modifier.fillMaxWidth(), lineHeight = 1.45f)
                Code(flow?.userCode.orEmpty())
                if (!tv) WpButton(if (copied) "Copied" else "Copy code", {
                    flow?.userCode?.let(copy); copied = true
                }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = if (copied) WpIcons.check else WpIcons.copy)
                WpButton("Open sign-in page", { flow?.authorizeUrl?.let(open) }, Modifier.fillMaxWidth(), icon = WpIcons.externalLink)
                Waiting("Waiting for you to finish signing in…")
                Disclosure(connection)
                WpButton("Scan to sign in on another device", ::scanInstead, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY,
                    icon = WpIcons.smartphone)
            }
            AiStep.PASTE -> {
                val flow = started
                val code = rememberTextFieldState()
                var sending by remember { mutableStateOf(false) }
                WpText("Sign in at ${flow?.domain ?: connection.domain}, then paste the code it shows you here.", body, c.text2,
                    Modifier.fillMaxWidth(), lineHeight = 1.45f)
                WpButton("Open sign-in page", { flow?.authorizeUrl?.let(open) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY,
                    icon = WpIcons.externalLink)
                WpField(code, "Paste the code from ${flow?.domain ?: connection.domain}", Modifier.fillMaxWidth(), icon = null, secret = true)
                problem?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth()) }
                WpButton(if (sending) "Connecting…" else "Connect", {
                    val f = flow ?: return@WpButton
                    sending = true
                    scope.launch {
                        try {
                            client.completeAiSignIn(connection.provider, f.flow, code.text.toString().trim(), surface)
                            step = AiStep.DONE
                        } catch (e: Throwable) {
                            problem = (e as? ApiException)?.code?.let(::aiProblem) ?: "Couldn’t connect. Check the code and try again."
                        } finally { sending = false }
                    }
                }, Modifier.fillMaxWidth(), enabled = !sending && code.text.isNotBlank())
                Disclosure(connection)
                WpButton("Scan to sign in on another device", ::scanInstead, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY,
                    icon = WpIcons.smartphone)
            }
            AiStep.KEY -> {
                val key = rememberTextFieldState()
                var sending by remember { mutableStateOf(false) }
                WpText(keyHelp(connection), body, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
                if (connection.provider == "openrouter") WpButton("Get a key at openrouter.ai", { open(OPENROUTER_KEYS) },
                    Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = WpIcons.externalLink)
                WpField(key, "Paste your API key", Modifier.fillMaxWidth(), icon = null, secret = true)
                Disclosure(connection)
                problem?.let {
                    WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
                        lineHeight = 1.4f)
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Cancel", close, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                    WpButton(if (sending) "Checking…" else "Check and save", {
                        sending = true
                        problem = null
                        scope.launch {
                            try {
                                // The provider checks the key before the server keeps it: OpenRouter's own record of it,
                                // who pays, and that it has a credit limit left (#207).
                                val begun = client.beginAiSignIn(connection.provider, surface)
                                started = begun
                                client.completeAiSignIn(connection.provider, begun.flow, key.text.toString().trim(), surface)
                                started = null
                                step = AiStep.DONE
                            } catch (e: kotlinx.coroutines.CancellationException) {
                                throw e
                            } catch (e: Throwable) {
                                started?.let { gone -> started = null; runCatching { client.cancelAiSignIn(connection.provider, gone.flow) } }
                                problem = (e as? ApiException)?.code?.let(::aiProblem) ?: "Couldn’t check the key. Check your connection and try again."
                            } finally { sending = false }
                        }
                    }, Modifier.weight(1f), enabled = !sending && key.text.isNotBlank())
                }
            }
            AiStep.QR -> {
                WpText(if (tv) "Scan with your phone’s camera and sign in to ${connection.domain} there. This TV shows it once you’re done."
                    else "Scan with another phone or tablet and sign in to ${connection.domain} there. It connects on all your devices.", body, c.text2,
                    Modifier.fillMaxWidth(), lineHeight = 1.45f, align = TextAlign.Center)
                Box(Modifier.size(if (tv) 360.dp else 220.dp).clip(RoundedCornerShape(if (tv) 24.dp else 18.dp))
                    .background(Color(0xFFF5F5F7)).padding(if (tv) 28.dp else 18.dp), contentAlignment = Alignment.Center) {
                    qr?.let { WpQrCode(it, "Code to scan with your phone's camera", Modifier.fillMaxSize()) }
                }
                Waiting(if (tv) "Waiting for you to finish on your phone…" else "Waiting for you to finish on the other device…")
                WpButton(if (tv) "Done" else "Cancel", close, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
            }
            AiStep.DONE -> {
                Box(Modifier.size(if (tv) 88.dp else 64.dp).clip(CircleShape).background(c.selected), contentAlignment = Alignment.Center) {
                    WpIconView(WpIcons.check, if (tv) 44f else 32f, c.text1)
                }
                WpText(if (connection.method == "api_key") "${connection.label} checked your key: it works and has a credit limit. " +
                    "It’s sealed on your server." else "${connection.label} is connected. Your sign-in stays on your server.", body, c.text2,
                    Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }, align = TextAlign.Center, lineHeight = 1.45f)
            }
            AiStep.EXPIRED, AiStep.REFUSED, AiStep.CANCELLED, AiStep.FAILED -> {
                val (words, again) = aiEnding(step, started?.domain ?: connection.domain)
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.Top) {
                    WpIconView(WpIcons.circleAlert, if (tv) 28f else 20f, c.text2)
                    WpText(problem ?: words, body, c.text2, Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.45f)
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Close", close, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                    WpButton(again, { started = null; qr = null; step = AiStep.STARTING; attempt++ }, Modifier.weight(1f))
                }
            }
        }
        }
    }
}

/** What the server's refusal means for the reader, or null to use the step's own words. */
internal fun aiProblem(code: String): String? = when {
    code == "openrouter_sign_in_failed" -> "OpenRouter didn’t accept this key. Check you copied all of it, or make a new one at openrouter.ai."
    code == "openrouter_sign_in_code_format" -> "That doesn’t look like an OpenRouter key. Keys start with sk-or-."
    code == "openrouter_credit" -> "This key has no credit limit, or its limit is used up. Set a limit on the key at openrouter.ai, then try again."
    code == "openrouter_account" -> "That’s a management or organization key. Make a key of your own at openrouter.ai and paste that."
    code == "openrouter_unavailable" -> "Couldn’t reach OpenRouter to check the key. Try again in a moment."
    code.endsWith("_sign_in_busy") -> "Too many sign-ins at once. Wait a minute, then try again."
    code.endsWith("_sign_in_code_format") -> "That doesn’t look like the code. Copy it again and paste it here."
    code.endsWith("_sign_in_invalid") -> "That sign-in ended. Start again to get a new one."
    code.endsWith("_handoff_invalid") -> "That QR code was already used or has expired. Show a new one and scan again."
    code.endsWith("_handoff_other_reader") -> "That QR code is for someone else. Sign in to WordPerch as them on this phone, or show a new code from your own screen."
    code.endsWith("_sign_in_failed") -> "That code didn’t work. Nothing was saved. Start again to get a new one."
    code == "ai_provider_not_found" -> "Your server’s owner turned this provider off."
    // #170: ChatGPT through Codex needs device code sign-in, which each ChatGPT account or workspace turns on itself.
    code == "codex_sign_in_setting" -> "Device code sign-in is off for your ChatGPT account. In ChatGPT, open Settings, " +
        "then Security, and turn on device code login. For a work or school account, ask your workspace admin to allow " +
        "it in the workspace’s permissions. Then get a new code."
    code.endsWith("_sign_in_setting") -> "Your account needs sign-in from other devices turned on in its security " +
        "settings first. Turn it on there, then get a new code."
    code.endsWith("_operator_only") -> "Only the person who runs this server can connect this account for now."
    code.startsWith("credential_") -> "Couldn’t save the key. Check it and try again."
    else -> null
}

/**
 * What the provider declared for consent (#27): who pays and what it receives and keeps, shown before the reader
 * connects and so before any reading request. Nothing on a TV, which never connects an account itself.
 */
@Composable
private fun Disclosure(connection: AiConnection) {
    if (wp.isTv) return
    val words = listOfNotNull(connection.cost, connection.dataHandling).joinToString(" ")
    if (words.isNotBlank()) WpText(words, 13f, wp.colors.text3, Modifier.fillMaxWidth(), lineHeight = 18f / 13f)
}

/** The device code, one fixed-width cell per character so it reads as monospace in every font. */
@Composable
private fun Code(code: String) {
    val c = wp.colors
    val tv = wp.isTv
    val cell = if (tv) 54.dp else 36.dp
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 20.dp else 14.dp)).background(c.control)
        .padding(vertical = if (tv) 22.dp else 16.dp).semantics(mergeDescendants = true) {
            contentDescription = "Code " + code.toList().joinToString(" ")
        }, horizontalArrangement = Arrangement.Center) {
        for (ch in code) Box(Modifier.width(if (ch == '-') cell / 2 else cell), contentAlignment = Alignment.Center) {
            WpText(ch.toString(), if (tv) 48f else 32f, if (ch == '-') c.text3 else c.text1, weight = FontWeight.SemiBold)
        }
    }
}

/** A calm spinner beside what the sheet is waiting for. */
@Composable
private fun Waiting(words: String) {
    val c = wp.colors
    val tv = wp.isTv
    val turn by rememberInfiniteTransition().animateFloat(0f, 360f, infiniteRepeatable(tween(Motion.SPIN, easing = LinearEasing), RepeatMode.Restart))
    Row(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }, horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically) {
        val color = c.text3
        Canvas(Modifier.size(if (tv) 26.dp else 18.dp)) {
            val stroke = size.minDimension / 9
            drawArc(color.copy(alpha = 0.25f), 0f, 360f, false, Offset(stroke / 2, stroke / 2),
                Size(size.width - stroke, size.height - stroke), style = Stroke(stroke))
            drawArc(color, turn, 90f, false, Offset(stroke / 2, stroke / 2),
                Size(size.width - stroke, size.height - stroke), style = Stroke(stroke, cap = StrokeCap.Round))
        }
        WpText(words, if (tv) 22f else 14f, c.text3)
    }
}
