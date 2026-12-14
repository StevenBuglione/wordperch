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
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_cancel
import wordperch.ui.screens.resources.common_close
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.common_saving
import wordperch.ui.screens.resources.common_try_again
import wordperch.ui.screens.resources.options_ai_cancelled
import wordperch.ui.screens.resources.options_ai_category_not_for_you
import wordperch.ui.screens.resources.options_ai_category_other
import wordperch.ui.screens.resources.options_ai_category_plan
import wordperch.ui.screens.resources.options_ai_category_sign_in
import wordperch.ui.screens.resources.options_ai_category_signed_out
import wordperch.ui.screens.resources.options_ai_category_unavailable
import wordperch.ui.screens.resources.options_ai_check_save
import wordperch.ui.screens.resources.options_ai_code_failed
import wordperch.ui.screens.resources.options_ai_code_spoken
import wordperch.ui.screens.resources.options_ai_connect
import wordperch.ui.screens.resources.options_ai_connect_button
import wordperch.ui.screens.resources.options_ai_connected
import wordperch.ui.screens.resources.options_ai_connecting
import wordperch.ui.screens.resources.options_ai_continue
import wordperch.ui.screens.resources.options_ai_copied
import wordperch.ui.screens.resources.options_ai_copy_code
import wordperch.ui.screens.resources.options_ai_done
import wordperch.ui.screens.resources.options_ai_enter_code
import wordperch.ui.screens.resources.options_ai_expired
import wordperch.ui.screens.resources.options_ai_get_key
import wordperch.ui.screens.resources.options_ai_handoff_check
import wordperch.ui.screens.resources.options_ai_handoff_check_reader
import wordperch.ui.screens.resources.options_ai_key_check_failed
import wordperch.ui.screens.resources.options_ai_key_done
import wordperch.ui.screens.resources.options_ai_key_failed
import wordperch.ui.screens.resources.options_ai_key_field
import wordperch.ui.screens.resources.options_ai_key_help_openrouter
import wordperch.ui.screens.resources.options_ai_key_help_openrouter_free
import wordperch.ui.screens.resources.options_ai_key_intro
import wordperch.ui.screens.resources.options_ai_new_code
import wordperch.ui.screens.resources.options_ai_open_page
import wordperch.ui.screens.resources.options_ai_paste_field
import wordperch.ui.screens.resources.options_ai_paste_intro
import wordperch.ui.screens.resources.options_ai_problem_busy
import wordperch.ui.screens.resources.options_ai_problem_code_failed
import wordperch.ui.screens.resources.options_ai_problem_codex_setting
import wordperch.ui.screens.resources.options_ai_problem_format
import wordperch.ui.screens.resources.options_ai_problem_handoff
import wordperch.ui.screens.resources.options_ai_problem_invalid
import wordperch.ui.screens.resources.options_ai_problem_openrouter_account
import wordperch.ui.screens.resources.options_ai_problem_openrouter_credit
import wordperch.ui.screens.resources.options_ai_problem_openrouter_format
import wordperch.ui.screens.resources.options_ai_problem_openrouter_rejected
import wordperch.ui.screens.resources.options_ai_problem_openrouter_unreachable
import wordperch.ui.screens.resources.options_ai_problem_operator_only
import wordperch.ui.screens.resources.options_ai_problem_other_reader
import wordperch.ui.screens.resources.options_ai_problem_provider_off
import wordperch.ui.screens.resources.options_ai_problem_setting
import wordperch.ui.screens.resources.options_ai_qr_description
import wordperch.ui.screens.resources.options_ai_qr_other
import wordperch.ui.screens.resources.options_ai_qr_tv
import wordperch.ui.screens.resources.options_ai_refused
import wordperch.ui.screens.resources.options_ai_row_connected_unused
import wordperch.ui.screens.resources.options_ai_row_connected_used
import wordperch.ui.screens.resources.options_ai_row_key
import wordperch.ui.screens.resources.options_ai_row_new_key
import wordperch.ui.screens.resources.options_ai_row_not_for_you
import wordperch.ui.screens.resources.options_ai_row_other_account
import wordperch.ui.screens.resources.options_ai_row_sign_in
import wordperch.ui.screens.resources.options_ai_row_sign_in_again
import wordperch.ui.screens.resources.options_ai_row_tv
import wordperch.ui.screens.resources.options_ai_row_unavailable
import wordperch.ui.screens.resources.options_ai_save_key
import wordperch.ui.screens.resources.options_ai_scan_other
import wordperch.ui.screens.resources.options_ai_scan_title
import wordperch.ui.screens.resources.options_ai_sign_in_to
import wordperch.ui.screens.resources.options_ai_start_again
import wordperch.ui.screens.resources.options_ai_starting
import wordperch.ui.screens.resources.options_ai_unreachable
import wordperch.ui.screens.resources.options_ai_used_days
import wordperch.ui.screens.resources.options_ai_used_months
import wordperch.ui.screens.resources.options_ai_used_today
import wordperch.ui.screens.resources.options_ai_used_weeks
import wordperch.ui.screens.resources.options_ai_used_yesterday
import wordperch.ui.screens.resources.options_ai_waiting
import wordperch.ui.screens.resources.options_ai_waiting_other
import wordperch.ui.screens.resources.options_ai_waiting_phone
import wordperch.ui.screens.resources.options_checking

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
    "connected" -> if (connection.method == "paste_code") tr(Res.string.options_ai_category_plan, connection.label)
        else tr(Res.string.options_ai_connected)
    "other_account" -> tr(Res.string.options_ai_category_other, connection.label)
    "needs_sign_in" -> tr(Res.string.options_ai_category_sign_in)
    "unavailable" -> tr(Res.string.options_ai_category_unavailable)
    "not_for_you" -> tr(Res.string.options_ai_category_not_for_you)
    else -> tr(Res.string.options_ai_category_signed_out)
}

/** What the phone says before it continues a QR sign-in: the reader, the provider and where they sign in (#155). */
internal fun aiHandoffCheck(connection: AiConnection, reader: String?): String =
    if (reader != null) tr(Res.string.options_ai_handoff_check_reader, connection.label, reader, connection.domain)
    else tr(Res.string.options_ai_handoff_check, connection.label, connection.domain)


/** The sign-in surface the server is told about: where the reader is. A TV never signs in. */
internal fun aiSurface(phone: Boolean, tablet: Boolean): String = when {
    phone -> "phone"
    tablet -> "tablet"
    else -> "web"
}

/** "Connected · last used today", or what the row says in each other state. */
internal fun aiRowNote(connection: AiConnection, now: Long, tv: Boolean): String = when (connection.state) {
    "connected" -> connection.lastUsedAt?.let { tr(Res.string.options_ai_row_connected_used, ago(it, now)) }
        ?: tr(Res.string.options_ai_row_connected_unused)
    "needs_sign_in" -> if (connection.method == "api_key") tr(Res.string.options_ai_row_new_key, connection.domain)
        else tr(Res.string.options_ai_row_sign_in_again, connection.domain)
    "other_account" -> tr(Res.string.options_ai_row_other_account, connection.domain)
    "unavailable" -> tr(Res.string.options_ai_row_unavailable)
    // The server's own reason, in the words it sends.
    "not_for_you" -> connection.reason ?: tr(Res.string.options_ai_row_not_for_you)
    else -> if (tv) tr(Res.string.options_ai_row_tv) else when (connection.method) {
        "api_key" -> tr(Res.string.options_ai_row_key)
        else -> tr(Res.string.options_ai_row_sign_in, connection.domain)
    }
}

internal fun ago(at: Long, now: Long): String {
    val days = ((now - at).coerceAtLeast(0) / 86_400).toInt()
    return when (days) {
        0 -> tr(Res.string.options_ai_used_today)
        1 -> tr(Res.string.options_ai_used_yesterday)
        // Each count here is 2 or more, as the English and Spanish words say.
        in 2..13 -> tr(Res.string.options_ai_used_days, days)
        in 14..59 -> tr(Res.string.options_ai_used_weeks, days / 7)
        else -> tr(Res.string.options_ai_used_months, days / 30)
    }
}

/** The words for a step that ended without connecting, and the button that starts over. */
internal fun aiEnding(step: AiStep, domain: String): Pair<String, String> = when (step) {
    AiStep.EXPIRED -> tr(Res.string.options_ai_expired) to tr(Res.string.options_ai_new_code)
    AiStep.REFUSED -> tr(Res.string.options_ai_refused, domain) to tr(Res.string.common_try_again)
    AiStep.CANCELLED -> tr(Res.string.options_ai_cancelled) to tr(Res.string.options_ai_start_again)
    else -> tr(Res.string.options_ai_unreachable) to tr(Res.string.common_try_again)
}

private fun nowSeconds(): Long = kotlin.time.Clock.System.now().epochSeconds

internal const val OPENROUTER_KEYS = "https://openrouter.ai/settings/keys"

/** What a reader needs to know before pasting a key. */
/** What to do with a key. As a key is [adding], OpenRouter's also says once what free models cost instead of money. */
internal fun keyHelp(connection: AiConnection, adding: Boolean = true): String = when {
    connection.provider != "openrouter" -> tr(Res.string.options_ai_key_intro)
    !adding -> tr(Res.string.options_ai_key_help_openrouter)
    else -> tr(Res.string.options_ai_key_help_openrouter_free, wordperch.ui.screens.setup.FREE_TRADE_OFF.replaceFirstChar { it.lowercase() })
}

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
        qr = "${server.trimEnd('/')}/reader/?connect=${connection.provider}&handoff=${handoff.reference}" // i18n-ignore: a web address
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
        AiStep.DONE -> stringResource(Res.string.options_ai_connected)
        AiStep.QR -> if (tv) stringResource(Res.string.options_ai_connect, connection.label) else stringResource(Res.string.options_ai_scan_title)
        else -> if (connection.method == "paste_code") stringResource(Res.string.options_ai_sign_in_to, connection.label)
            else stringResource(Res.string.options_ai_connect, connection.label)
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
            AiStep.STARTING -> Waiting(stringResource(Res.string.options_ai_starting))
            AiStep.CONFIRM -> {
                WpText(aiHandoffCheck(connection, request.reader), body, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(stringResource(Res.string.common_cancel), close, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                    WpButton(stringResource(Res.string.options_ai_continue), { confirmed = true }, Modifier.weight(1f))
                }
            }
            AiStep.CODE -> {
                val flow = started
                WpText(stringResource(Res.string.options_ai_enter_code, flow?.domain ?: connection.domain), body, c.text2,
                    Modifier.fillMaxWidth(), lineHeight = 1.45f)
                Code(flow?.userCode.orEmpty())
                if (!tv) WpButton(stringResource(if (copied) Res.string.options_ai_copied else Res.string.options_ai_copy_code), {
                    flow?.userCode?.let(copy); copied = true
                }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = if (copied) WpIcons.check else WpIcons.copy)
                WpButton(stringResource(Res.string.options_ai_open_page), { flow?.authorizeUrl?.let(open) }, Modifier.fillMaxWidth(), icon = WpIcons.externalLink)
                Waiting(stringResource(Res.string.options_ai_waiting))
                Disclosure(connection)
                WpButton(stringResource(Res.string.options_ai_scan_other), ::scanInstead, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY,
                    icon = WpIcons.smartphone)
            }
            AiStep.PASTE -> {
                val flow = started
                val code = rememberTextFieldState()
                var sending by remember { mutableStateOf(false) }
                WpText(stringResource(Res.string.options_ai_paste_intro, flow?.domain ?: connection.domain), body, c.text2,
                    Modifier.fillMaxWidth(), lineHeight = 1.45f)
                WpButton(stringResource(Res.string.options_ai_open_page), { flow?.authorizeUrl?.let(open) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY,
                    icon = WpIcons.externalLink)
                WpField(code, stringResource(Res.string.options_ai_paste_field, flow?.domain ?: connection.domain), Modifier.fillMaxWidth(), icon = null, secret = true)
                problem?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth()) }
                WpButton(stringResource(if (sending) Res.string.options_ai_connecting else Res.string.options_ai_connect_button), {
                    val f = flow ?: return@WpButton
                    sending = true
                    scope.launch {
                        try {
                            client.completeAiSignIn(connection.provider, f.flow, code.text.toString().trim(), surface)
                            step = AiStep.DONE
                        } catch (e: Throwable) {
                            problem = (e as? ApiException)?.code?.let(::aiProblem) ?: tr(Res.string.options_ai_code_failed)
                        } finally { sending = false }
                    }
                }, Modifier.fillMaxWidth(), enabled = !sending && code.text.isNotBlank())
                Disclosure(connection)
                WpButton(stringResource(Res.string.options_ai_scan_other), ::scanInstead, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY,
                    icon = WpIcons.smartphone)
            }
            AiStep.KEY -> {
                val key = rememberTextFieldState()
                var sending by remember { mutableStateOf(false) }
                WpText(keyHelp(connection), body, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
                if (connection.provider == "openrouter") WpButton(stringResource(Res.string.options_ai_get_key), { open(OPENROUTER_KEYS) },
                    Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = WpIcons.externalLink)
                WpField(key, stringResource(Res.string.options_ai_key_field), Modifier.fillMaxWidth(), icon = null, secret = true)
                Disclosure(connection)
                problem?.let {
                    WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
                        lineHeight = 1.4f)
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(stringResource(Res.string.common_cancel), close, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                    WpButton(stringResource(if (sending) Res.string.options_checking else Res.string.options_ai_check_save), {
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
                                problem = (e as? ApiException)?.code?.let(::aiProblem) ?: tr(Res.string.options_ai_key_check_failed)
                            } finally { sending = false }
                        }
                    }, Modifier.weight(1f), enabled = !sending && key.text.isNotBlank())
                }
            }
            AiStep.QR -> {
                WpText(stringResource(if (tv) Res.string.options_ai_qr_tv else Res.string.options_ai_qr_other, connection.domain), body, c.text2,
                    Modifier.fillMaxWidth(), lineHeight = 1.45f, align = TextAlign.Center)
                Box(Modifier.size(if (tv) 360.dp else 220.dp).clip(RoundedCornerShape(if (tv) 24.dp else 18.dp))
                    .background(Color(0xFFF5F5F7)).padding(if (tv) 28.dp else 18.dp), contentAlignment = Alignment.Center) {
                    qr?.let { WpQrCode(it, stringResource(Res.string.options_ai_qr_description), Modifier.fillMaxSize()) }
                }
                Waiting(stringResource(if (tv) Res.string.options_ai_waiting_phone else Res.string.options_ai_waiting_other))
                WpButton(stringResource(if (tv) Res.string.common_done else Res.string.common_cancel), close, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
            }
            AiStep.DONE -> {
                Box(Modifier.size(if (tv) 88.dp else 64.dp).clip(CircleShape).background(c.selected), contentAlignment = Alignment.Center) {
                    WpIconView(WpIcons.check, if (tv) 44f else 32f, c.text1)
                }
                WpText(stringResource(if (connection.method == "api_key") Res.string.options_ai_key_done else Res.string.options_ai_done, connection.label), body, c.text2,
                    Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }, align = TextAlign.Center, lineHeight = 1.45f)
            }
            AiStep.EXPIRED, AiStep.REFUSED, AiStep.CANCELLED, AiStep.FAILED -> {
                val (words, again) = aiEnding(step, started?.domain ?: connection.domain)
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.Top) {
                    WpIconView(WpIcons.circleAlert, if (tv) 28f else 20f, c.text2)
                    WpText(problem ?: words, body, c.text2, Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.45f)
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(stringResource(Res.string.common_close), close, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                    WpButton(again, { started = null; qr = null; step = AiStep.STARTING; attempt++ }, Modifier.weight(1f))
                }
            }
        }
        }
    }
}

/** What the server's refusal means for the reader, or null to use the step's own words. */
internal fun aiProblem(code: String): String? = when {
    code == "openrouter_sign_in_failed" -> Res.string.options_ai_problem_openrouter_rejected
    code == "openrouter_sign_in_code_format" -> Res.string.options_ai_problem_openrouter_format
    code == "openrouter_credit" -> Res.string.options_ai_problem_openrouter_credit
    code == "openrouter_account" -> Res.string.options_ai_problem_openrouter_account
    code == "openrouter_unavailable" -> Res.string.options_ai_problem_openrouter_unreachable
    code.endsWith("_sign_in_busy") -> Res.string.options_ai_problem_busy
    code.endsWith("_sign_in_code_format") -> Res.string.options_ai_problem_format
    code.endsWith("_sign_in_invalid") -> Res.string.options_ai_problem_invalid
    code.endsWith("_handoff_invalid") -> Res.string.options_ai_problem_handoff
    code.endsWith("_handoff_other_reader") -> Res.string.options_ai_problem_other_reader
    code.endsWith("_sign_in_failed") -> Res.string.options_ai_problem_code_failed
    code == "ai_provider_not_found" -> Res.string.options_ai_problem_provider_off
    // #170: ChatGPT through Codex needs device code sign-in, which each ChatGPT account or workspace turns on itself.
    code == "codex_sign_in_setting" -> Res.string.options_ai_problem_codex_setting
    code.endsWith("_sign_in_setting") -> Res.string.options_ai_problem_setting
    code.endsWith("_operator_only") -> Res.string.options_ai_problem_operator_only
    code.startsWith("credential_") -> Res.string.options_ai_key_failed
    else -> null
}?.let { tr(it) }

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
    val spoken = stringResource(Res.string.options_ai_code_spoken, code.toList().joinToString(" "))
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 20.dp else 14.dp)).background(c.control)
        .padding(vertical = if (tv) 22.dp else 16.dp).semantics(mergeDescendants = true) {
            contentDescription = spoken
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
