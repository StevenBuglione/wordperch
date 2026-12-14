package wordperch.ui.screens.setup

import wordperch.ui.tokens.Motion
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.ExperimentalResourceApi
import org.jetbrains.compose.resources.decodeToImageBitmap
import wordperch.client.ApiException
import wordperch.client.PairingCode
import wordperch.client.SignInMethods
import wordperch.client.oidcStartUrl
import wordperch.client.signInMethods
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpQrCode
import wordperch.ui.kit.WpText
import wordperch.ui.kit.bundledWall
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppVersion
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.failure
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.setup_signin_result_linked
import wordperch.ui.screens.resources.setup_signin_result_not_linked
import wordperch.ui.screens.resources.setup_signin_result_in_use
import wordperch.ui.screens.resources.setup_signin_result_role_denied
import wordperch.ui.screens.resources.setup_signin_result_cancelled
import wordperch.ui.screens.resources.setup_signin_result_expired
import wordperch.ui.screens.resources.setup_signin_result_inactive
import wordperch.ui.screens.resources.setup_signin_result_unavailable
import wordperch.ui.screens.resources.setup_signin_result_sign_in_first
import wordperch.ui.screens.resources.setup_signin_result_unfinished
import wordperch.ui.screens.resources.setup_pair_camera
import wordperch.ui.screens.resources.setup_pair_enter_at
import wordperch.ui.screens.resources.setup_pair_new_code
import wordperch.ui.screens.resources.setup_pair_other_server
import wordperch.ui.screens.resources.setup_pair_qr
import wordperch.ui.screens.resources.setup_pair_step_approve
import wordperch.ui.screens.resources.setup_pair_step_point
import wordperch.ui.screens.resources.setup_pair_step_sign_in
import wordperch.ui.screens.resources.setup_pair_title
import wordperch.ui.screens.resources.setup_pair_waiting
import wordperch.ui.screens.resources.setup_signin_access_denied
import wordperch.ui.screens.resources.setup_signin_admission_closed
import wordperch.ui.screens.resources.setup_signin_api_key
import wordperch.ui.screens.resources.setup_signin_api_key_hint
import wordperch.ui.screens.resources.setup_signin_change
import wordperch.ui.screens.resources.setup_signin_continue_with
import wordperch.ui.screens.resources.setup_signin_credentials_rejected
import wordperch.ui.screens.resources.setup_signin_enter_credentials
import wordperch.ui.screens.resources.setup_signin_have_invitation
import wordperch.ui.screens.resources.setup_signin_identity_provider
import wordperch.ui.screens.resources.setup_signin_invitation
import wordperch.ui.screens.resources.setup_signin_invitation_expired
import wordperch.ui.screens.resources.setup_signin_invitation_hint
import wordperch.ui.screens.resources.setup_signin_invitation_incomplete
import wordperch.ui.screens.resources.setup_signin_key_intro
import wordperch.ui.screens.resources.setup_signin_key_rejected
import wordperch.ui.screens.resources.setup_signin_or
import wordperch.ui.screens.resources.setup_signin_password
import wordperch.ui.screens.resources.setup_signin_password_hint
import wordperch.ui.screens.resources.setup_signin_password_intro
import wordperch.ui.screens.resources.setup_signin_password_off
import wordperch.ui.screens.resources.setup_signin_provider_intro
import wordperch.ui.screens.resources.setup_signin_reader_limit
import wordperch.ui.screens.resources.setup_signin_sign_in
import wordperch.ui.screens.resources.setup_signin_signing_in
import wordperch.ui.screens.resources.setup_signin_title
import wordperch.ui.screens.resources.setup_signin_use_key
import wordperch.ui.screens.resources.setup_signin_use_password
import wordperch.ui.screens.resources.setup_signin_username
import wordperch.ui.screens.resources.setup_signin_username_hint
import wordperch.ui.screens.resources.setup_signin_invitation_expired_hour
import wordperch.ui.screens.resources.setup_signin_invitation_other_account
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.number

/*
 * Sign-in and TV pairing, as the prototype draws them: a wall of covers behind a short form.
 * Before sign-in this device can't see the library, so the server lends the covers its readers have
 * already opened (`/api/v2/showcase`), by position and with no titles. Until they load, or when the
 * owner turns the wall off, the wall is plain bound-book colours.
 */

/**
 * The wall's covers: the ones built into the app when there are any, else the server's. They arrive
 * together, so the wall appears once rather than cover by cover.
 */
@OptIn(ExperimentalResourceApi::class)
@Composable
private fun rememberWall(model: AppModel): List<ImageBitmap>? {
    val client = model.client
    val server = model.server
    // The wall belongs to one server: after a change of server, that server's covers, never the last one's.
    val cached = wallCache?.takeIf { wallServer == server }
    val images by produceState(cached, client, server) {
        if (cached != null) return@produceState
        val bundled = bundledWall().mapNotNull { runCatching { it.decodeToImageBitmap() }.getOrNull() }
        val loaded = bundled.ifEmpty {
            if (client == null) return@produceState
            val paths = runCatching { client.showcase().covers }.getOrNull().orEmpty()
            coroutineScope {
                paths.map { path -> async { model.covers.get("$server|$path") { client.showcaseCover(path) } } }.awaitAll().filterNotNull()
            }
        }
        wallCache = loaded
        wallServer = server
        value = loaded
    }
    return images
}

/** Decoded once per run and server, so going back to sign-in shows the wall at once. Null until loaded. */
private var wallCache: List<ImageBitmap>? = null
private var wallServer: String? = null

private val bindings = listOf(
    0xFF3E6650, 0xFF8E3C36, 0xFF2F4670, 0xFFB08A3E, 0xFF65406B, 0xFF3D6A72, 0xFF7A5F44, 0xFF50505E,
    0xFFA0613A, 0xFF345955, 0xFF733F4D, 0xFF495F8F,
).map(::Color)

@Composable
private fun Binding(n: Int, width: Dp, height: Dp, radius: Dp, lift: Dp, wall: List<ImageBitmap>) {
    if (wall.isNotEmpty()) {
        Image(wall[(n * 7 + 3) % wall.size], contentDescription = null, contentScale = ContentScale.Crop,
            modifier = Modifier.size(width, height).shadow(lift, RoundedCornerShape(radius)).clip(RoundedCornerShape(radius)))
        return
    }
    val tone = bindings[(n * 7 + 3) % bindings.size]
    Box(
        Modifier.size(width, height).shadow(lift, RoundedCornerShape(radius)).clip(RoundedCornerShape(radius))
            .background(Brush.verticalGradient(listOf(tone, tone.copy(red = tone.red * 0.7f, green = tone.green * 0.7f, blue = tone.blue * 0.7f)))),
    ) {
        // The spine's crease, so a block of colour reads as a book.
        Box(Modifier.padding(start = width * 0.08f).width(1.dp).height(height).background(Color.White.copy(alpha = 0.10f)))
    }
}

/** Book shapes in staggered rows from ([x], [y]), the odd ones raised by [stagger]. */
@Composable
private fun BoxScope.Wall(loaded: List<ImageBitmap>?, rows: Int, perRow: Int, x: Dp, y: Dp, width: Dp, height: Dp, gap: Dp, stagger: Dp, radius: Dp, lift: Dp, alpha: Float) {
    // Nothing shows while the covers load; then the whole wall fades in at once. Plain bindings only
    // when there are no covers at all.
    var started by remember { mutableStateOf(loaded != null) }
    val shown by animateFloatAsState(if (loaded != null) 1f else 0f, if (started) snap() else tween(Motion.EMPHASIS))
    val wall = loaded.orEmpty()
    Column(
        Modifier.wrapContentSize(Alignment.TopStart, unbounded = true).offset(x, y).alpha(alpha * shown),
        verticalArrangement = Arrangement.spacedBy(gap),
    ) {
        repeat(rows) { r ->
            Row(Modifier.offset(x = if (stagger == 0.dp && r % 2 == 1) -width / 3 else 0.dp), horizontalArrangement = Arrangement.spacedBy(gap)) {
                repeat(perRow) { c ->
                    Box(Modifier.offset(y = if (c % 2 == 1) -stagger else 0.dp)) { Binding(r * perRow + c, width, height, radius, lift, wall) }
                }
            }
        }
    }
}

@Composable
private fun Label(text: String, color: Color) = WpText(text, 13f, color, weight = FontWeight.SemiBold)

@Composable
private fun Labelled(label: String, color: Color, content: @Composable () -> Unit) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label(label, color)
        content()
    }
}

private fun signInProblem(e: Throwable): String = when (e) {
    is ApiException -> when (e.code) {
        "upstream_credentials_rejected" -> tr(Res.string.setup_signin_credentials_rejected)
        "upstream_key_rejected", "invalid_key_format" -> tr(Res.string.setup_signin_key_rejected)
        "invalid_credentials_format" -> tr(Res.string.setup_signin_enter_credentials)
        "upstream_access_denied" -> tr(Res.string.setup_signin_access_denied)
        "reader_admission_closed" -> tr(Res.string.setup_signin_admission_closed)
        "invalid_invitation_format" -> tr(Res.string.setup_signin_invitation_incomplete)
        "invitation_expired" -> tr(Res.string.setup_signin_invitation_expired_hour)
        "invitation_for_another_account" -> tr(Res.string.setup_signin_invitation_other_account)
        "invitation_invalid_or_expired" -> tr(Res.string.setup_signin_invitation_expired)
        "invitation_limit" -> tr(Res.string.setup_signin_reader_limit)
        "password_sign_in_off" -> tr(Res.string.setup_signin_password_off)
        else -> failure(e).message
    }
    else -> failure(e).message
}

@Composable
fun SignInScreen(model: AppModel) {
    val wall = rememberWall(model)
    val c = wp.colors
    val phone = wp.isPhone
    val store = model.platform.store
    val username = rememberTextFieldState(store.get("signin.username").orEmpty())
    val password = rememberTextFieldState()
    val key = rememberTextFieldState()
    val invitation = rememberTextFieldState(model.pendingInvite.orEmpty())
    var withInvite by remember { mutableStateOf(model.pendingInvite != null) }
    var withKey by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    // The owner's identity provider, when the server offers one and this app can run its sign-in.
    val methods by produceState<SignInMethods?>(null, model.client) {
        value = if (model.platform.canBrowserSignIn) runCatching { model.client?.signInMethods() }.getOrNull() else null
    }
    val provider = methods?.oidc?.name
    // The owner may turn Kavita sign-in off once a provider is set up; an invited reader still joins with Kavita once.
    val passwords = methods?.kavita != false || provider == null || withInvite
    // Back from the provider: say what happened, once.
    var problem by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(model.signInResult, provider) {
        val result = model.signInResult ?: return@LaunchedEffect
        problem = signInResultMessage(result, provider ?: tr(Res.string.setup_signin_identity_provider))
        if (provider != null || !model.platform.canBrowserSignIn) model.signInResult = null
    }
    val ready = if (withKey) key.text.isNotBlank() else username.text.isNotBlank() && password.text.isNotEmpty()
    val go = {
        val client = model.client
        if (!busy && client != null && ready) scope.launch {
            busy = true
            problem = try {
                val code = invitation.text.toString().trim().takeIf { withInvite && it.isNotEmpty() }
                val profile = if (withKey) client.signIn(key.text.toString(), code)
                else client.signInWithPassword(username.text.toString(), password.text.toString(), code).also {
                    store.put("signin.username", username.text.toString().trim())
                }
                password.edit { replace(0, length, "") }
                model.pendingInvite = null
                model.signedIn(profile)
                null
            } catch (e: Throwable) {
                signInProblem(e)
            }
            busy = false
        }
    }
    val host = model.server?.substringAfter("://")?.substringBefore('/').orEmpty()
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // Safari changes the width class on rotation. Lay out the form using
        // the visible height after browser chrome, safe areas and the IME.
        val short = maxHeight < 540.dp
        val split = short && maxWidth >= 660.dp
        val compactServer = split || maxWidth < 380.dp
        val gap = if (short) 9.dp else 18.dp
        val inset = when {
            short -> 12.dp
            phone -> (maxHeight - 570.dp).coerceIn(24.dp, 196.dp)
            else -> (maxHeight - 615.dp).coerceIn(32.dp, 168.dp)
        }
        // The tint and wall start at the screen's top edge, under the status bar.
        val top = if (phone) (-54).dp else (-32).dp
        Box(Modifier.fillMaxWidth().height(if (phone) 700.dp else 1000.dp).offset(y = top - (if (phone) 393 else 375).dp)
            .background(Brush.radialGradient(listOf(Color(if (phone) 0x40C79172 else 0x405F4939), Color.Transparent))))
        if (short) {
            // Leave the complete form clear of artwork and the keyboard.
            Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(c.fill1, c.canvas))))
        } else if (phone) {
            Wall(wall, 3, 5, (-30).dp, top - 20.dp, 88.dp, 132.dp, 6.dp, 30.dp, 6.dp, 6.dp, 1f)
            // Taller than the wall, so no row's lower edge shows below the fade.
            Box(Modifier.fillMaxWidth().height(420.dp).offset(y = top).background(Brush.verticalGradient(
                0f to c.canvas.copy(alpha = .7f), 0.5f to c.canvas.copy(alpha = .95f), 0.7f to c.canvas, 1f to c.canvas,
            )))
        } else {
            Wall(wall, 6, 8, (-40).dp, top - 60.dp, 150.dp, 225.dp, 18.dp, 0.dp, 7.dp, 8.dp, 0.16f)
            Box(Modifier.fillMaxSize().background(Brush.radialGradient(listOf(c.canvas.copy(alpha = .96f), c.canvas.copy(alpha = .6f)))))
        }
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(start = 20.dp, end = 20.dp, top = inset, bottom = if (short) 16.dp else 40.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            val width = if (split) 750.dp else if (phone) 362.dp else 400.dp
            val invitationAction: @Composable () -> Unit = {
                if (!withInvite) Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                    WpButton(stringResource(Res.string.setup_signin_have_invitation), { withInvite = true; problem = null }, kind = ButtonKind.DIMMED, compact = true)
                }
            }
            FlowRow(
                Modifier.widthIn(max = width).fillMaxWidth(),
                maxItemsInEachRow = if (split) 2 else 1,
                horizontalArrangement = Arrangement.spacedBy(32.dp),
                verticalArrangement = Arrangement.spacedBy(gap),
            ) {
                Column(Modifier.weight(if (split) .86f else 1f), verticalArrangement = Arrangement.spacedBy(gap)) {
                    if (!short || split) WpText("WordPerch", 15f, c.text2, weight = FontWeight.SemiBold)
                    WpText(stringResource(Res.string.setup_signin_title), if (short) 24f else if (phone) 28f else 31f, c.text1,
                        Modifier.semantics { heading() }, weight = FontWeight.SemiBold, letterSpacing = -0.5f)
                    ServerCard(host, compact = compactServer) { model.forgetServer() }
                    if (split) invitationAction()
                    if (!phone && !short && passwords) WpText(
                        stringResource(if (withKey) Res.string.setup_signin_key_intro else Res.string.setup_signin_password_intro),
                        16f, c.text3, lineHeight = 23f / 16f)
                }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(gap)) {
                    val labels = if (phone) c.text3 else c.text2
                    val fieldHeight = if (phone) 50.dp else 48.dp
                    val fieldRadius = if (phone) 14.dp else 12.dp
                    val fieldText = if (phone) 17f else 16f
                    if (!passwords) {
                        WpText(stringResource(Res.string.setup_signin_provider_intro, provider.orEmpty()), 16f, c.text3, lineHeight = 23f / 16f)
                        problem?.let {
                            WpText(it, 14f, c.error, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 20f / 14f)
                        }
                        WpButton(stringResource(Res.string.setup_signin_continue_with, provider.orEmpty()), { model.client?.let { model.platform.navigate(it.oidcStartUrl()) } },
                            Modifier.fillMaxWidth(), icon = WpIcons.shieldCheck, lifted = true)
                        if (!split) invitationAction()
                        return@Column
                    }
                    if (withKey) {
                        Labelled(stringResource(Res.string.setup_signin_api_key), labels) {
                            WpField(key, stringResource(Res.string.setup_signin_api_key_hint), Modifier.fillMaxWidth(), icon = null, secret = true, onDone = { go() },
                                height = fieldHeight, radius = fieldRadius, textSize = fieldText)
                        }
                    } else {
                        Labelled(stringResource(Res.string.setup_signin_username), labels) {
                            WpField(username, stringResource(Res.string.setup_signin_username_hint), Modifier.fillMaxWidth(), icon = null,
                                height = fieldHeight, radius = fieldRadius, textSize = fieldText)
                        }
                        Labelled(stringResource(Res.string.setup_signin_password), labels) {
                            WpField(password, stringResource(Res.string.setup_signin_password_hint), Modifier.fillMaxWidth(), icon = null, secret = true, onDone = { go() },
                                height = fieldHeight, radius = fieldRadius, textSize = fieldText)
                        }
                    }
                    // A first-time reader on a server that only takes invited readers enters the owner's code.
                    if (withInvite) Labelled(stringResource(Res.string.setup_signin_invitation), labels) {
                        WpField(invitation, stringResource(Res.string.setup_signin_invitation_hint), Modifier.fillMaxWidth(), icon = null, onDone = { go() },
                            height = fieldHeight, radius = fieldRadius, textSize = fieldText)
                    }
                    problem?.let {
                        WpText(it, 14f, c.error, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 20f / 14f)
                    }
                    WpButton(stringResource(if (busy) Res.string.setup_signin_signing_in else Res.string.setup_signin_sign_in), { go() }, Modifier.fillMaxWidth(), enabled = !busy && ready, lifted = true)
                    if (provider != null) {
                        OrDivider()
                        WpButton(stringResource(Res.string.setup_signin_continue_with, provider), { model.client?.let { model.platform.navigate(it.oidcStartUrl()) } },
                            Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = WpIcons.shieldCheck, enabled = !busy)
                    }
                    val other = stringResource(if (withKey) Res.string.setup_signin_use_password else Res.string.setup_signin_use_key)
                    val switch = { withKey = !withKey; problem = null }
                    if (phone) WpButton(other, switch, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = if (withKey) WpIcons.user else WpIcons.lock)
                    else Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { WpButton(other, switch, kind = ButtonKind.DIMMED, compact = true) }
                    if (!split) invitationAction()
                }
            }
        }
    }
}

/** A quiet rule with "or" in it, between the Kavita form and the identity provider's button. */
@Composable
private fun OrDivider() {
    val c = wp.colors
    Row(Modifier.fillMaxWidth().padding(vertical = 2.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f).height(1.dp).background(c.hairline))
        WpText(stringResource(Res.string.setup_signin_or), 13f, c.text3)
        Box(Modifier.weight(1f).height(1.dp).background(c.hairline))
    }
}

/** Keep the server address readable before entering credentials, including after rotation. */
@Composable
private fun ServerCard(host: String, compact: Boolean, change: () -> Unit) {
    val c = wp.colors
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(Color.White.copy(alpha = 0.05f)).padding(horizontal = 14.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (!compact) Box(Modifier.size(36.dp).clip(RoundedCornerShape(10.dp)).background(c.fill2), contentAlignment = Alignment.Center) {
            WpIconView(WpIcons.server, 18f, c.text2)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(host, if (compact) 15f else 16f, c.text1, weight = FontWeight.SemiBold, lineHeight = 1.25f)
            WpText("WordPerch $AppVersion", 12f, c.text3, maxLines = 1) // i18n-ignore: name and version
        }
        WpButton(stringResource(Res.string.setup_signin_change), change, kind = ButtonKind.SECONDARY, compact = true)
    }
}

/** The TV's first step: a code to scan with a signed-in phone, or to type on the server's site. */
@Composable
fun PairScreen(model: AppModel) {
    val wall = rememberWall(model)
    val c = wp.colors
    var code by remember { mutableStateOf<PairingCode?>(null) }
    var problem by remember { mutableStateOf<String?>(null) }
    var attempt by remember { mutableStateOf(0) }
    LaunchedEffect(attempt) {
        val client = model.client ?: return@LaunchedEffect
        problem = null
        val issued = try {
            client.startPairing(model.platform.deviceName)
        } catch (e: Throwable) {
            problem = failure(e).message
            return@LaunchedEffect
        }
        code = issued
        // A new code, another server or leaving this screen drops the code shown, so it can't pair a TV later (#196).
        var done = false
        try { while (true) {
            delay(3_000)
            val device = try {
                client.finishPairing(issued)
            } catch (e: ApiException) {
                // The code expired or was refused; offer a fresh one.
                attempt++
                return@LaunchedEffect
            } catch (e: Throwable) {
                problem = failure(e).message
                null
            }
            if (device != null) {
                done = true
                model.paired(device)
                return@LaunchedEffect
            }
        } } finally {
            if (!done) model.dropPairing(client, issued)
        }
    }
    val server = model.server?.trimEnd('/').orEmpty()
    val host = server.substringAfter("://").substringBefore('/')
    Box(Modifier.fillMaxSize()) {
        Wall(wall, 3, 8, (-120).dp, (-160).dp, 260.dp, 370.dp, 28.dp, 0.dp, 10.dp, 0.dp, 0.3f)
        Box(Modifier.fillMaxSize().background(Brush.radialGradient(0f to Color(0xCC0B0B0C), 0.85f to c.canvas, 1f to c.canvas)))
        Column(Modifier.padding(start = 90.dp, top = 250.dp).width(820.dp), verticalArrangement = Arrangement.spacedBy(28.dp)) {
            WpText("WordPerch", 30f, c.text1, weight = FontWeight.SemiBold, letterSpacing = -0.5f)
            WpText(stringResource(Res.string.setup_pair_title), 56f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold, letterSpacing = -1f, lineHeight = 59f / 56f)
            WpText(stringResource(Res.string.setup_pair_camera), 30f, c.text2, Modifier.width(720.dp), lineHeight = 41f / 30f)
            Column(Modifier.padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
                listOf(stringResource(Res.string.setup_pair_step_point), stringResource(Res.string.setup_pair_step_sign_in),
                    stringResource(Res.string.setup_pair_step_approve)).forEachIndexed { n, step ->
                    Row(horizontalArrangement = Arrangement.spacedBy(18.dp), verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.size(44.dp).clip(CircleShape).background(Color.White.copy(alpha = 0.12f)), contentAlignment = Alignment.Center) {
                            WpText(number(n + 1), 24f, c.text1, weight = FontWeight.Bold)
                        }
                        WpText(step, 26f, Color(0xFFE5E5EA))
                    }
                }
            }
        }
        Column(Modifier.padding(start = 1270.dp, top = 220.dp).width(560.dp), horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(28.dp)) {
            Box(
                Modifier.size(480.dp).shadow(60.dp, RoundedCornerShape(28.dp)).clip(RoundedCornerShape(28.dp)).background(Color(0xFFF5F5F7)).padding(40.dp),
                contentAlignment = Alignment.Center,
            ) {
                val issued = code
                if (issued != null && server.isNotEmpty()) {
                    WpQrCode("$server/reader/?pair=${issued.code}", stringResource(Res.string.setup_pair_qr), Modifier.fillMaxSize())
                }
            }
            WpText(stringResource(Res.string.setup_pair_enter_at, host), 24f, c.text3, align = TextAlign.Center, maxLines = 1)
            WpText(code?.code?.chunked(4)?.joinToString(" ") ?: "···· ····", 44f, c.text1,
                Modifier.semantics { liveRegion = LiveRegionMode.Polite }, weight = FontWeight.Bold)
        }
        Row(Modifier.padding(start = 90.dp, top = 900.dp), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(14.dp).clip(CircleShape).background(if (problem != null) c.error else c.text1))
            WpText(problem ?: stringResource(Res.string.setup_pair_waiting), 24f, c.text3)
        }
        Row(Modifier.align(Alignment.BottomEnd).padding(end = 90.dp, bottom = 60.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            WpButton(stringResource(Res.string.setup_pair_new_code), { attempt++ }, kind = ButtonKind.SECONDARY, icon = WpIcons.refreshCw)
            WpButton(stringResource(Res.string.setup_pair_other_server), { model.forgetServer() }, kind = ButtonKind.DIMMED)
        }
    }
}

/** What a `?signin=` result code the server sent the browser back with means, for the reader. Null for success. */
internal fun signInResultMessage(code: String, provider: String): String? = when (code) {
    "signed_in", "owner_signed_in" -> null
    "oidc_linked" -> tr(Res.string.setup_signin_result_linked, provider)
    "oidc_not_linked" -> tr(Res.string.setup_signin_result_not_linked, provider)
    "oidc_identity_in_use" -> tr(Res.string.setup_signin_result_in_use, provider)
    "oidc_role_denied" -> tr(Res.string.setup_signin_result_role_denied, provider)
    "oidc_cancelled" -> tr(Res.string.setup_signin_result_cancelled, provider)
    "oidc_state_invalid" -> tr(Res.string.setup_signin_result_expired)
    "oidc_reader_inactive" -> tr(Res.string.setup_signin_result_inactive)
    "oidc_unavailable", "oidc_issuer_mismatch", "oidc_pkce_unsupported", "oidc_misconfigured" -> tr(Res.string.setup_signin_result_unavailable, provider)
    "sign_in_required" -> tr(Res.string.setup_signin_result_sign_in_first, provider)
    else -> tr(Res.string.setup_signin_result_unfinished, provider)
}
