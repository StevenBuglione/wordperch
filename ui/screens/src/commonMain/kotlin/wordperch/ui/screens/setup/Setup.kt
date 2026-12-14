package wordperch.ui.screens.setup

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import wordperch.client.AdminOverview
import wordperch.client.ApiException
import wordperch.client.LibraryConfigured
import wordperch.client.ReaderInvitation
import wordperch.client.SetupFound
import wordperch.client.SetupProgress
import wordperch.client.WordPerchClient
import wordperch.client.adminOverview
import wordperch.client.capabilities
import wordperch.client.changeSetup
import wordperch.client.claim
import wordperch.client.configureLibrary
import wordperch.client.identity
import wordperch.client.inviteReader
import wordperch.client.setupProgress
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpQrCode
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Load
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Problem
import wordperch.ui.screens.Route
import wordperch.ui.screens.failure
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.setup_back
import wordperch.ui.screens.resources.setup_back_to_reading
import wordperch.ui.screens.resources.setup_become_owner
import wordperch.ui.screens.resources.setup_cant_reach_server
import wordperch.ui.screens.resources.setup_check_again
import wordperch.ui.screens.resources.setup_checking
import wordperch.ui.screens.resources.setup_claim_already_claimed
import wordperch.ui.screens.resources.setup_claim_body
import wordperch.ui.screens.resources.setup_claim_check_name
import wordperch.ui.screens.resources.setup_claim_check_owner
import wordperch.ui.screens.resources.setup_claim_invalid_code
import wordperch.ui.screens.resources.setup_claim_private_address
import wordperch.ui.screens.resources.setup_claim_rejected
import wordperch.ui.screens.resources.setup_claim_too_many
import wordperch.ui.screens.resources.setup_claim_unreachable
import wordperch.ui.screens.resources.setup_code_help
import wordperch.ui.screens.resources.setup_code_hint
import wordperch.ui.screens.resources.setup_code_hint_short
import wordperch.ui.screens.resources.setup_connect_again
import wordperch.ui.screens.resources.setup_connect_kavita_body
import wordperch.ui.screens.resources.setup_connect_kavita_title
import wordperch.ui.screens.resources.setup_connect_library_title
import wordperch.ui.screens.resources.setup_continue
import wordperch.ui.screens.resources.setup_continue_setup
import wordperch.ui.screens.resources.setup_copied
import wordperch.ui.screens.resources.setup_copy
import wordperch.ui.screens.resources.setup_do_it_now
import wordperch.ui.screens.resources.setup_done_body
import wordperch.ui.screens.resources.setup_done_setting_up
import wordperch.ui.screens.resources.setup_done_title
import wordperch.ui.screens.resources.setup_finish_card_body
import wordperch.ui.screens.resources.setup_finish_card_title
import wordperch.ui.screens.resources.setup_get_started
import wordperch.ui.screens.resources.setup_im_done
import wordperch.ui.screens.resources.setup_invite_another
import wordperch.ui.screens.resources.setup_invite_body
import wordperch.ui.screens.resources.setup_invite_count
import wordperch.ui.screens.resources.setup_invite_make
import wordperch.ui.screens.resources.setup_invite_making
import wordperch.ui.screens.resources.setup_invite_or_code
import wordperch.ui.screens.resources.setup_invite_qr
import wordperch.ui.screens.resources.setup_invite_send_body
import wordperch.ui.screens.resources.setup_invite_send_title
import wordperch.ui.screens.resources.setup_invite_title
import wordperch.ui.screens.resources.setup_invite_username
import wordperch.ui.screens.resources.setup_invite_username_hint
import wordperch.ui.screens.resources.setup_invite_username_invalid
import wordperch.ui.screens.resources.setup_kavita_address
import wordperch.ui.screens.resources.setup_kavita_address_help
import wordperch.ui.screens.resources.setup_kavita_ca
import wordperch.ui.screens.resources.setup_kavita_dns
import wordperch.ui.screens.resources.setup_kavita_failed
import wordperch.ui.screens.resources.setup_kavita_format
import wordperch.ui.screens.resources.setup_kavita_key
import wordperch.ui.screens.resources.setup_kavita_key_help
import wordperch.ui.screens.resources.setup_kavita_key_hint
import wordperch.ui.screens.resources.setup_kavita_key_rejected
import wordperch.ui.screens.resources.setup_kavita_key_required
import wordperch.ui.screens.resources.setup_kavita_not_kavita
import wordperch.ui.screens.resources.setup_kavita_other_origin
import wordperch.ui.screens.resources.setup_kavita_owner_again
import wordperch.ui.screens.resources.setup_kavita_tls
import wordperch.ui.screens.resources.setup_kavita_too_old
import wordperch.ui.screens.resources.setup_kavita_unavailable
import wordperch.ui.screens.resources.setup_kavita_unreachable
import wordperch.ui.screens.resources.setup_list_and
import wordperch.ui.screens.resources.setup_nearly_title
import wordperch.ui.screens.resources.setup_not_kavita
import wordperch.ui.screens.resources.setup_open_admin
import wordperch.ui.screens.resources.setup_open_library
import wordperch.ui.screens.resources.setup_other_library
import wordperch.ui.screens.resources.setup_owner_name
import wordperch.ui.screens.resources.setup_owner_name_hint
import wordperch.ui.screens.resources.setup_owner_sign_in_body
import wordperch.ui.screens.resources.setup_owner_sign_in_body_library
import wordperch.ui.screens.resources.setup_owner_sign_in_label
import wordperch.ui.screens.resources.setup_owner_sign_in_title
import wordperch.ui.screens.resources.setup_preview_connected
import wordperch.ui.screens.resources.setup_preview_connected_books
import wordperch.ui.screens.resources.setup_preview_empty_body
import wordperch.ui.screens.resources.setup_preview_empty_title
import wordperch.ui.screens.resources.setup_preview_more
import wordperch.ui.screens.resources.setup_preview_no_library
import wordperch.ui.screens.resources.setup_preview_shows
import wordperch.ui.screens.resources.setup_preview_shows_in
import wordperch.ui.screens.resources.setup_preview_title
import wordperch.ui.screens.resources.setup_preview_try
import wordperch.ui.screens.resources.setup_preview_try_access
import wordperch.ui.screens.resources.setup_preview_try_add
import wordperch.ui.screens.resources.setup_preview_try_scan
import wordperch.ui.screens.resources.setup_read_failed
import wordperch.ui.screens.resources.setup_read_sign_in
import wordperch.ui.screens.resources.setup_read_signed_in
import wordperch.ui.screens.resources.setup_read_title
import wordperch.ui.screens.resources.setup_read_with_key
import wordperch.ui.screens.resources.setup_recovery_code
import wordperch.ui.screens.resources.setup_server_brand
import wordperch.ui.screens.resources.setup_server_refused
import wordperch.ui.screens.resources.setup_setting_up
import wordperch.ui.screens.resources.setup_setup_code
import wordperch.ui.screens.resources.setup_sign_in_as_owner
import wordperch.ui.screens.resources.setup_sign_in_to_read
import wordperch.ui.screens.resources.setup_signin_signing_in
import wordperch.ui.screens.resources.setup_skip_for_now
import wordperch.ui.screens.resources.setup_skipped_body
import wordperch.ui.screens.resources.setup_start_reading
import wordperch.ui.screens.resources.setup_step_done
import wordperch.ui.screens.resources.setup_step_invite
import wordperch.ui.screens.resources.setup_step_library
import wordperch.ui.screens.resources.setup_step_owner
import wordperch.ui.screens.resources.setup_step_preview
import wordperch.ui.screens.resources.setup_step_read
import wordperch.ui.screens.resources.setup_try_again
import wordperch.ui.screens.resources.setup_verify_connect
import wordperch.ui.screens.resources.setup_welcome_line_invite
import wordperch.ui.screens.resources.setup_welcome_line_owner
import wordperch.ui.screens.resources.setup_welcome_line_preview
import wordperch.ui.screens.resources.setup_welcome_server_body
import wordperch.ui.screens.resources.setup_welcome_skip_note
import wordperch.ui.screens.resources.setup_welcome_title
import wordperch.ui.screens.resources.setup_your_name
import wordperch.ui.screens.resources.setup_your_name_hint
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.number

/*
 * First run, in a browser (#76): a welcome, then five steps from an empty server to a book open in the reader.
 * Owner (claim with the one-time code the host prints), Library (connect Kavita), Preview (what it found), Invite
 * (a link or QR code per reader) and Read (the owner opens their first book with the key they already gave). Every
 * step after Owner can be skipped; the server keeps where setup stands, so it resumes at the first step left. A
 * claimed server whose owner session this browser lacks gets the owner sign-in instead. Laid out as the prototype's
 * setup boards: the server's name at the top left and one centred column with the steps above it.
 */

internal const val CLAIM_COMMAND = "docker compose exec wordperch wordperch admin claim" // i18n-ignore: shell command
internal const val RECOVER_COMMAND = "docker compose exec wordperch wordperch admin recover" // i18n-ignore: shell command
internal const val INIT_KEY_COMMAND = "docker compose exec wordperch wordperch admin init-key" // i18n-ignore: shell command

/** What this browser may do on the server, as setup and the admin need to know it. */
internal class ServerState(
    val claimed: Boolean,
    /** This browser holds the owner's session. */
    val owner: Boolean,
    val ownerName: String?,
    val library: Boolean,
    val overview: AdminOverview?,
    /** Where the household's setup stands, for the owner. */
    val progress: SetupProgress? = null,
)

/** Asks the server who this browser is to it. Throws only when the server can't be reached. */
internal suspend fun loadServerState(client: WordPerchClient): ServerState {
    if (client.setupStatus().state == "claim_required") return ServerState(false, false, null, false, null)
    val overview = try { client.adminOverview() } catch (e: ApiException) { null }
    val me = runCatching { client.identity() }.getOrNull()
    val library = overview?.kavitaOrigin != null || runCatching { client.capabilities().libraryConfigured }.getOrDefault(false)
    val progress = if (overview != null) runCatching { client.setupProgress() }.getOrNull() else null
    return ServerState(true, overview != null, me?.takeIf { it.isOwner }?.name ?: me?.name, library, overview, progress)
}

/** The server's state for a screen, reloaded when [reload] is called. Null while it loads. */
@Composable
internal fun rememberServerState(model: AppModel): Pair<Load<ServerState>, () -> Unit> {
    var round by remember { mutableIntStateOf(0) }
    val client = model.client
    val state by produceState<Load<ServerState>>(Load.Loading, client, round) {
        if (client == null) return@produceState
        value = try {
            Load.Ready(loadServerState(client))
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            failure(e)
        }
    }
    return state to { round++ }
}

/**
 * What this page remembers between steps but never keeps: the Kavita address and Auth Key just connected with, so the
 * preview can check again and the owner can start reading without entering them twice, and what was found.
 */
internal class SetupMemory {
    var origin: String? by mutableStateOf(null)
    var key: String? by mutableStateOf(null)
    var found: SetupFound? by mutableStateOf(null)
}

/** The setup steps, in order, with their names in the steps bar. */
internal val SETUP_STEPS = listOf("owner" to Res.string.setup_step_owner, "library" to Res.string.setup_step_library,
    "preview" to Res.string.setup_step_preview, "invite" to Res.string.setup_step_invite, "read" to Res.string.setup_step_read)

/** The setup page: a welcome, then Owner, Library, Preview, Invite and Read; or the owner's sign-in. [changed] runs after each step. */
@Composable
fun SetupScreen(model: AppModel, changed: () -> Unit = {}) {
    val (load, reload) = rememberServerState(model)
    val memory = remember { SetupMemory() }
    // A step the owner went to themselves; otherwise the first one left.
    var shown by remember { mutableStateOf<String?>(null) }
    var started by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val after = { reload(); changed() }
    SetupFrame(model.serverName) {
        when (val state = load) {
            Load.Loading -> Unit
            is Load.Failed -> Problem(WpIcons.serverOff, stringResource(Res.string.setup_cant_reach_server), state.message,
                primary = StateAction(stringResource(Res.string.setup_try_again), reload))
            is Load.Ready -> {
                val s = state.value
                val progress = s.progress
                // Skips a step, or marks Preview done, then shows the first step left.
                val move = { step: String, action: String ->
                    scope.launch {
                        runCatching { model.client?.changeSetup(step, action) }
                        shown = null
                        after()
                    }
                    Unit
                }
                when {
                    !s.claimed && !started -> WelcomeStep { started = true }
                    !s.claimed -> ClaimStep(model, recovering = false, libraryMissing = false, after)
                    !s.owner -> ClaimStep(model, recovering = true, libraryMissing = !s.library, after)
                    else -> when (val step = shown ?: if (!s.library && progress?.state("library") != "skipped") "library" else progress?.next) {
                        "library" -> ConnectStep(model, progress, memory, { found -> memory.found = found; shown = "preview"; after() }, { move("library", "skip") })
                        "preview" -> PreviewStep(model, s, memory, { move("preview", "done") }, { shown = "library" }, { move("preview", "skip") })
                        "invite" -> InviteStep(model, progress, { shown = null; after() }, { move("invite", "skip") })
                        "read" -> ReadStep(model, progress, memory) { move("read", "skip") }
                        else -> ReadyStep(model, s, { step -> scope.launch { runCatching { model.client?.changeSetup(step, "resume") }; shown = step; after() } }) {
                            scope.launch { runCatching { model.client?.changeSetup(null, "dismiss") }; after() }
                        }
                    }
                }
            }
        }
    }
}

/** The setup boards' frame: a warm glow at the top left, the server's name, and a centred column. */
@Composable
private fun SetupFrame(serverName: String, content: @Composable () -> Unit) {
    val c = wp.colors
    val phone = wp.isPhone
    Box(Modifier.fillMaxSize()) {
        Box(Modifier.size(1000.dp).offset((-260).dp, (-420).dp).background(Brush.radialGradient(listOf(Color(0x405F4939), Color.Transparent))))
        if (!LocalShortPhone.current) Column(Modifier.padding(start = if (phone) 20.dp else 64.dp, top = if (phone) 20.dp else 40.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(stringResource(Res.string.setup_server_brand), 15f, c.text1, weight = FontWeight.SemiBold)
            WpText(stringResource(Res.string.setup_setting_up, serverName), 13f, c.text3)
        }
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(top = if (LocalShortPhone.current) 12.dp else if (phone) 96.dp else 112.dp, bottom = 48.dp, start = 20.dp, end = 20.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(Modifier.widthIn(max = 640.dp).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (LocalShortPhone.current) 12.dp else 22.dp)) { content() }
        }
    }
}

/** The steps above the form: done ones ticked, skipped ones dimmed, the current one bright. */
@Composable
private fun Steps(current: String, progress: SetupProgress? = null) {
    val c = wp.colors
    val at = SETUP_STEPS.indexOfFirst { it.first == current }
    Row(Modifier.fillMaxWidth().padding(bottom = 18.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        SETUP_STEPS.forEachIndexed { n, (id, name) ->
            val state = progress?.state(id) ?: if (n < at) "done" else "todo"
            val done = state == "done" && n != at
            val lit = n == at || done
            Column(Modifier.weight(1f).semantics(mergeDescendants = true) {}, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Box(Modifier.fillMaxWidth().height(3.dp).clip(CircleShape).background(if (lit) c.text1 else c.control))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (done) WpIconView(WpIcons.check, 13f, c.text3)
                    if (!wp.isPhone || n == at) WpText(stringResource(name), 13f, if (n == at) c.text1 else c.text3, maxLines = 1,
                        weight = if (n == at) FontWeight.SemiBold else FontWeight.Medium)
                }
            }
        }
    }
}

/** A step's buttons: an optional way back on the left, "Skip for now" and the step's own action on the right. */
@Composable
private fun StepActions(primary: String?, onPrimary: () -> Unit, enabled: Boolean = true, skip: (() -> Unit)? = null, back: Pair<String, () -> Unit>? = null) {
    if (wp.isPhone && !LocalShortPhone.current) {
        primary?.let { WpButton(it, onPrimary, Modifier.fillMaxWidth(), enabled = enabled) }
        skip?.let { WpButton(stringResource(Res.string.setup_skip_for_now), it, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY) }
        back?.let { (label, go) -> WpButton(label, go, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED) }
    } else Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        back?.let { (label, go) -> WpButton(label, go, kind = ButtonKind.SECONDARY, icon = WpIcons.chevronLeft) }
        Spacer(Modifier.weight(1f))
        skip?.let { WpButton(stringResource(Res.string.setup_skip_for_now), it, kind = ButtonKind.DIMMED) }
        primary?.let { WpButton(it, onPrimary, enabled = enabled) }
    }
}

/** The first page of a server with no owner: what setup does, in five short lines. */
@Composable
private fun WelcomeStep(start: () -> Unit) {
    val c = wp.colors
    Heading(stringResource(Res.string.setup_welcome_title), stringResource(Res.string.setup_welcome_server_body))
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(horizontal = 20.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)) {
        listOf(
            WpIcons.user to stringResource(Res.string.setup_welcome_line_owner),
            WpIcons.plug to stringResource(Res.string.setup_connect_kavita_title),
            WpIcons.libraryBig to stringResource(Res.string.setup_welcome_line_preview),
            WpIcons.users to stringResource(Res.string.setup_welcome_line_invite),
            WpIcons.bookOpen to stringResource(Res.string.setup_read_title),
        ).forEach { (icon, line) ->
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                WpIconView(icon, 18f, c.text2)
                WpText(line, 15f, c.text1)
            }
        }
    }
    WpText(stringResource(Res.string.setup_welcome_skip_note), 14f, c.text3, lineHeight = 20f / 14f)
    StepActions(stringResource(Res.string.setup_get_started), start)
}

@Composable
private fun Heading(title: String, body: String) {
    val c = wp.colors
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(title, if (wp.isPhone) 28f else 34f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold, letterSpacing = -0.5f)
        WpText(body, 16f, c.text3, lineHeight = 23f / 16f)
    }
}

/** A form field with its label above, as the prototype's forms have them. */
@Composable
internal fun LabelledField(
    label: String, state: TextFieldState, placeholder: String, secret: Boolean = false, help: String? = null,
    modifier: Modifier = Modifier, onDone: (() -> Unit)? = null,
) {
    val c = wp.colors
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(7.dp)) {
        WpText(label, 13f, c.text2, weight = FontWeight.SemiBold)
        WpField(state, placeholder, Modifier.fillMaxWidth(), icon = null, secret = secret, onDone = onDone, height = 44.dp, radius = 10.dp, textSize = 15f)
        help?.let { WpText(it, 12f, c.text3, lineHeight = 17f / 12f) }
    }
}

/** A command to run on the server's host (or, without [prompt], a code or link), selectable so it can be copied. */
@Composable
internal fun Command(text: String, size: Float = 14f, prompt: Boolean = true) {
    val c = wp.colors
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).background(c.fill2).padding(horizontal = 14.dp, vertical = 11.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        if (prompt) WpText("$", size, c.text4, weight = FontWeight.SemiBold)
        Box(Modifier.weight(1f)) { SelectionContainer { WpText(text, size, c.text1, weight = FontWeight.Medium) } }
        CopyButton(text)
    }
}

/** Copies [text] where the platform can, as a small quiet button. */
@Composable
internal fun CopyButton(text: String, label: String? = null) {
    val copy = AdminHooks.copyText ?: return
    var copied by remember(text) { mutableStateOf(false) }
    WpButton(if (copied) stringResource(Res.string.setup_copied) else label ?: stringResource(Res.string.setup_copy), { copy(text); copied = true }, kind = ButtonKind.SECONDARY, icon = if (copied) WpIcons.check else WpIcons.copy, compact = true)
}

@Composable
internal fun ProblemLine(text: String?) {
    text ?: return
    WpText(text, 14f, wp.colors.error, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 20f / 14f)
}

private fun claimProblem(e: Throwable, recovering: Boolean): String = when {
    e is ApiException -> when (e.status) {
        401 -> tr(Res.string.setup_claim_invalid_code)
        403 -> tr(Res.string.setup_claim_private_address)
        409 -> tr(Res.string.setup_claim_already_claimed)
        429 -> tr(Res.string.setup_claim_too_many)
        422 -> tr(if (recovering) Res.string.setup_claim_check_owner else Res.string.setup_claim_check_name)
        else -> tr(Res.string.setup_claim_rejected)
    }
    else -> tr(Res.string.setup_claim_unreachable)
}

/** Claims the server, or signs its owner back in with a recovery code. */
@Composable
private fun ClaimStep(model: AppModel, recovering: Boolean, libraryMissing: Boolean, done: () -> Unit) {
    val c = wp.colors
    val name = rememberTextFieldState()
    val code = rememberTextFieldState()
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val ready = name.text.isNotBlank() && code.text.trim().length == 43
    val go = {
        val client = model.client
        if (client != null && ready && !busy) scope.launch {
            busy = true
            problem = null
            try {
                client.claim(name.text.toString(), code.text.toString())
                code.edit { replace(0, length, "") }
                done()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) {
                problem = claimProblem(e, recovering)
            }
            busy = false
        }
    }
    if (!recovering) Steps("owner")
    if (recovering) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (!LocalShortPhone.current) WpText(stringResource(Res.string.setup_owner_sign_in_label), 13f, c.text3, weight = FontWeight.SemiBold)
            Heading(stringResource(Res.string.setup_owner_sign_in_title),
                stringResource(if (libraryMissing) Res.string.setup_owner_sign_in_body_library else Res.string.setup_owner_sign_in_body))
        }
    } else {
        Heading(stringResource(Res.string.setup_become_owner), stringResource(Res.string.setup_claim_body))
    }
    Command(if (recovering) RECOVER_COMMAND else CLAIM_COMMAND)
    val short = LocalShortPhone.current
    val fields = @Composable { field: Modifier ->
        LabelledField(stringResource(if (recovering) Res.string.setup_owner_name else Res.string.setup_your_name), name,
            stringResource(if (recovering) Res.string.setup_owner_name_hint else Res.string.setup_your_name_hint), modifier = field)
        LabelledField(stringResource(if (recovering) Res.string.setup_recovery_code else Res.string.setup_setup_code), code,
            stringResource(if (short) Res.string.setup_code_hint_short else Res.string.setup_code_hint), secret = true, onDone = { go() },
            help = stringResource(Res.string.setup_code_help), modifier = field)
    }
    if (short) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp)) { fields(Modifier.weight(1f)) }
    else fields(Modifier)
    ProblemLine(problem)
    if (wp.isPhone && !LocalShortPhone.current && recovering) {
        WpButton(stringResource(if (busy) Res.string.setup_checking else Res.string.setup_sign_in_as_owner), { go() }, Modifier.fillMaxWidth(),
            enabled = ready && !busy)
        WpButton(stringResource(Res.string.setup_back_to_reading), { leaveSetup(model) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
    } else Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        if (recovering) WpButton(stringResource(Res.string.setup_back_to_reading), { leaveSetup(model) }, kind = ButtonKind.SECONDARY, icon = WpIcons.chevronLeft)
        Spacer(Modifier.weight(1f))
        WpButton(stringResource(if (busy) Res.string.setup_checking else if (recovering) Res.string.setup_sign_in_as_owner
            else Res.string.setup_become_owner), { go() }, enabled = ready && !busy)
    }
}

/** Kavita's error codes, in words the owner can act on (#76): what went wrong, then what to try. Never the key itself. */
internal fun kavitaProblem(e: Throwable): String = when (e) {
    is ApiException -> when {
        e.code == "installation_key_required" -> tr(Res.string.setup_kavita_key_required, INIT_KEY_COMMAND)
        e.code == "invalid_kavita_ca" -> tr(Res.string.setup_kavita_ca)
        e.code == "upstream_tls_error" -> tr(Res.string.setup_kavita_tls)
        e.code == "upstream_dns_error" -> tr(Res.string.setup_kavita_dns)
        e.code == "upstream_unavailable" -> tr(Res.string.setup_kavita_unavailable)
        e.code == "upstream_contract" || e.code == "upstream_not_found" -> tr(Res.string.setup_kavita_not_kavita)
        e.code == "upstream_version" -> tr(Res.string.setup_kavita_too_old)
        e.code == "upstream_key_rejected" || e.status == 401 -> tr(Res.string.setup_kavita_key_rejected)
        e.status == 409 -> tr(Res.string.setup_kavita_other_origin)
        e.status == 422 -> tr(Res.string.setup_kavita_format)
        e.status == 403 -> tr(Res.string.setup_kavita_owner_again)
        else -> tr(Res.string.setup_kavita_failed)
    }
    else -> tr(Res.string.setup_kavita_unreachable)
}

/**
 * The Kavita connection form, shared by setup and the admin's Libraries page. After an error the address stays; the
 * key is cleared only when Kavita refused it. [keep] gets the address and key that connected, for setup's later steps.
 */
@Composable
internal fun ConnectKavitaForm(
    model: AppModel, connected: (String) -> Unit, back: (() -> Unit)? = null,
    keep: ((LibraryConfigured, String, String) -> Unit)? = null, skip: (() -> Unit)? = null,
    initialOrigin: String = "",
) {
    val origin = rememberTextFieldState(initialOrigin)
    val key = rememberTextFieldState()
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val ready = origin.text.isNotBlank() && key.text.isNotBlank()
    val go = {
        val client = model.client
        if (client != null && ready && !busy) scope.launch {
            busy = true
            problem = null
            try {
                val result = client.configureLibrary(origin.text.toString(), key.text.toString())
                keep?.invoke(result, origin.text.toString().trim(), key.text.toString().trim())
                key.edit { replace(0, length, "") }
                connected(result.version)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) {
                problem = kavitaProblem(e)
                if (e is ApiException && (e.code == "upstream_key_rejected" || e.status == 401)) key.edit { replace(0, length, "") }
            }
            busy = false
        }
    }
    LabelledField(stringResource(Res.string.setup_kavita_address), origin, "http://kavita:5000",
        help = stringResource(Res.string.setup_kavita_address_help))
    LabelledField(stringResource(Res.string.setup_kavita_key), key, stringResource(Res.string.setup_kavita_key_hint), secret = true,
        onDone = { go() }, help = stringResource(Res.string.setup_kavita_key_help))
    ProblemLine(problem)
    StepActions(stringResource(if (busy) Res.string.setup_checking else Res.string.setup_verify_connect), { go() }, enabled = ready && !busy, skip = skip,
        back = back?.let { stringResource(Res.string.setup_back) to it })
}

@Composable
private fun ConnectStep(model: AppModel, progress: SetupProgress?, memory: SetupMemory, connected: (SetupFound?) -> Unit, skip: () -> Unit) {
    val c = wp.colors
    Steps("library", progress)
    Heading(stringResource(Res.string.setup_connect_library_title), stringResource(Res.string.setup_connect_kavita_body))
    ConnectKavitaForm(model, { }, keep = { result, origin, key -> memory.origin = origin; memory.key = key; connected(result.found) },
        skip = skip, initialOrigin = memory.origin.orEmpty())
    // Other kinds of library are added in admin, where each has its own form.
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        WpText(stringResource(Res.string.setup_not_kavita), 14f, c.text3)
        WpButton(stringResource(Res.string.setup_other_library), { model.reset(Route.Admin("libraries")) }, kind = ButtonKind.DIMMED, compact = true)
    }
}

/** What the library showed: its libraries, how many books and a few titles; or, when it's empty, what to do about it. */
@Composable
private fun PreviewStep(model: AppModel, state: ServerState, memory: SetupMemory, next: () -> Unit, reconnect: () -> Unit, skip: () -> Unit) {
    val c = wp.colors
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val found = memory.found ?: state.progress?.found
    Steps("preview", state.progress)
    // Asks Kavita again with the address and key this page still holds; without them, back to Library.
    val again = {
        val client = model.client
        val origin = memory.origin
        val key = memory.key
        if (client == null || origin == null || key == null) reconnect()
        else if (!busy) scope.launch {
            busy = true
            problem = null
            try {
                memory.found = client.configureLibrary(origin, key).found
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) {
                problem = kavitaProblem(e)
            }
            busy = false
        }
        Unit
    }
    if (found != null && found.books == 0) {
        Heading(stringResource(Res.string.setup_preview_empty_title),
            if (found.libraries.isEmpty()) stringResource(Res.string.setup_preview_no_library)
            else stringResource(Res.string.setup_preview_empty_body, names(found.libraries)))
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(horizontal = 20.dp, vertical = 16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)) {
            WpText(stringResource(Res.string.setup_preview_try), 15f, c.text1, weight = FontWeight.SemiBold)
            listOf(
                stringResource(Res.string.setup_preview_try_add),
                stringResource(Res.string.setup_preview_try_access),
                stringResource(Res.string.setup_preview_try_scan),
            ).forEach { WpText("• $it", 15f, c.text2, lineHeight = 21f / 15f) }
        }
        ProblemLine(problem)
        StepActions(stringResource(if (busy) Res.string.setup_checking else Res.string.setup_check_again), again, enabled = !busy, skip = skip,
            back = stringResource(Res.string.setup_connect_again) to reconnect)
        return
    }
    val books = found?.books ?: state.overview?.books
    Heading(stringResource(Res.string.setup_preview_title), when {
        found == null -> books?.let { pluralStringResource(Res.plurals.setup_preview_connected_books, it, number(it)) }
            ?: stringResource(Res.string.setup_preview_connected)
        found.libraries.isEmpty() -> pluralStringResource(Res.plurals.setup_preview_shows, found.books, number(found.books))
        else -> pluralStringResource(Res.plurals.setup_preview_shows_in, found.books, number(found.books), names(found.libraries))
    })
    if (found != null && found.titles.isNotEmpty()) Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(vertical = 6.dp)) {
        found.titles.forEach { title ->
            Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically) {
                WpIconView(WpIcons.book, 16f, c.text3)
                WpText(title, 15f, c.text1, maxLines = 1)
            }
        }
        if (found.books > found.titles.size) WpText(
            (found.books - found.titles.size).let { pluralStringResource(Res.plurals.setup_preview_more, it, number(it)) }, 14f, c.text3, Modifier.padding(horizontal = 20.dp, vertical = 8.dp))
    }
    StepActions(stringResource(Res.string.setup_continue), next, skip = null, back = stringResource(Res.string.setup_connect_again) to reconnect)
}

private fun names(list: List<String>): String = when (list.size) {
    0 -> ""
    1 -> list[0]
    else -> tr(Res.string.setup_list_and, list.dropLast(1).joinToString(", "), list.last())
}

/** Invites readers one at a time by their Kavita username: a link, its code and a QR code to scan. */
@Composable
private fun InviteStep(model: AppModel, progress: SetupProgress?, next: () -> Unit, skip: () -> Unit) {
    val c = wp.colors
    val name = rememberTextFieldState()
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    var made by remember { mutableStateOf<Pair<String, ReaderInvitation>?>(null) }
    var count by remember { mutableIntStateOf(0) }
    val scope = rememberCoroutineScope()
    Steps("invite", progress)
    val invitation = made
    if (invitation != null) {
        val (who, inv) = invitation
        val link = model.server?.let { "$it/reader/?invite=${inv.code}" }
        Heading(stringResource(Res.string.setup_invite_send_title, who), stringResource(Res.string.setup_invite_send_body))
        val words = @Composable {
            link?.let { Command(it, 12f, prompt = false) }
            WpText(stringResource(Res.string.setup_invite_or_code), 13f, c.text3)
            Command(inv.code, 12f, prompt = false)
        }
        // Side by side where there's room; on a phone the code sits above, so the link gets the whole width.
        if (wp.isPhone) {
            link?.let { Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { QrCard(it, stringResource(Res.string.setup_invite_qr, who), 148.dp) } }
            words()
        } else Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(20.dp), verticalAlignment = Alignment.CenterVertically) {
            link?.let { QrCard(it, stringResource(Res.string.setup_invite_qr, who), 136.dp) }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(10.dp)) { words() }
        }
        StepActions(stringResource(Res.string.setup_continue), next, back = stringResource(Res.string.setup_invite_another) to { made = null; name.edit { replace(0, length, "") } })
        return
    }
    val go = {
        val client = model.client
        val who = name.text.toString().trim()
        if (client != null && who.isNotEmpty() && !busy) scope.launch {
            busy = true
            problem = null
            try {
                made = who to client.inviteReader(who)
                count++
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) {
                problem = if (e is ApiException && e.status == 422) tr(Res.string.setup_invite_username_invalid) else failureMessage(e)
            }
            busy = false
        }
        Unit
    }
    Heading(stringResource(Res.string.setup_invite_title), stringResource(Res.string.setup_invite_body))
    val invited = count.coerceAtLeast(progress?.invitations ?: 0)
    LabelledField(stringResource(Res.string.setup_invite_username), name, stringResource(Res.string.setup_invite_username_hint), onDone = { go() },
        help = if (invited > 0) pluralStringResource(Res.plurals.setup_invite_count, invited, number(invited)) else null)
    ProblemLine(problem)
    StepActions(stringResource(if (busy) Res.string.setup_invite_making else Res.string.setup_invite_make), go, enabled = name.text.isNotBlank() && !busy,
        skip = if (count > 0) null else skip, back = if (count > 0) stringResource(Res.string.setup_continue) to next else null)
}

/** A QR code on its own white card, so a phone's camera reads it on a dark screen. */
@Composable
internal fun QrCard(text: String, description: String, side: androidx.compose.ui.unit.Dp) {
    Box(Modifier.clip(RoundedCornerShape(12.dp)).background(Color.White).padding(side / 14)) {
        WpQrCode(text, description, Modifier.size(side))
    }
}

private fun failureMessage(e: Throwable): String = tr(if (e is ApiException) Res.string.setup_server_refused else Res.string.setup_claim_unreachable)

/** The last step: the owner opens their first book, with the Kavita key they connected the library with when it's still here. */
@Composable
private fun ReadStep(model: AppModel, progress: SetupProgress?, memory: SetupMemory, skip: () -> Unit) {
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    Steps("read", progress)
    val reading = model.session != null
    val key = memory.key
    Heading(stringResource(Res.string.setup_read_title), stringResource(when {
        reading -> Res.string.setup_read_signed_in
        key != null -> Res.string.setup_read_with_key
        else -> Res.string.setup_read_sign_in
    }))
    ProblemLine(problem)
    val start = {
        val client = model.client
        when {
            reading -> model.tab("library")
            key == null || client == null -> model.reset(Route.SignIn)
            !busy -> scope.launch {
                busy = true
                try {
                    model.signedIn(client.signIn(key, null))
                    model.tab("library")
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Throwable) {
                    problem = tr(Res.string.setup_read_failed)
                    memory.key = null
                }
                busy = false
            }
        }
        Unit
    }
    StepActions(stringResource(if (busy) Res.string.setup_signin_signing_in else if (reading) Res.string.setup_open_library
        else if (key != null) Res.string.setup_start_reading else Res.string.setup_sign_in_to_read), start,
        enabled = !busy, skip = skip)
}

/** Every step done or skipped: what's set up, with skipped steps to come back to. */
@Composable
private fun ReadyStep(model: AppModel, state: ServerState, resume: (String) -> Unit, dismiss: () -> Unit) {
    val c = wp.colors
    val progress = state.progress
    val skipped = progress?.steps?.filter { it.state == "skipped" }.orEmpty()
    Steps("", progress)
    Heading(stringResource(if (skipped.isEmpty()) Res.string.setup_done_title else Res.string.setup_nearly_title),
        if (skipped.isEmpty()) stringResource(Res.string.setup_done_body)
        else pluralStringResource(Res.plurals.setup_skipped_body, skipped.size, skipped.size))
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(vertical = 6.dp)) {
        SETUP_STEPS.forEach { (id, name) ->
            val st = progress?.state(id) ?: "done"
            Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically) {
                WpIconView(if (st == "done") WpIcons.circleCheck else WpIcons.circleAlert, 18f, if (st == "done") c.text2 else c.text3)
                WpText(stringResource(name), 15f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
                if (st == "done") WpText(stringResource(Res.string.setup_step_done), 14f, c.text3)
                else WpButton(stringResource(Res.string.setup_do_it_now), { resume(id) }, kind = ButtonKind.SECONDARY, compact = true)
            }
        }
    }
    val reading = model.session != null
    if (wp.isPhone && !LocalShortPhone.current) {
        WpButton(stringResource(if (reading) Res.string.setup_open_library else Res.string.setup_sign_in_to_read), { leaveSetup(model) }, Modifier.fillMaxWidth())
        WpButton(stringResource(Res.string.setup_open_admin), { model.reset(Route.Admin("")) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = WpIcons.server)
        if (skipped.isNotEmpty() && progress?.dismissed != true) WpButton(stringResource(Res.string.setup_done_setting_up), dismiss, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
    } else Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        WpButton(stringResource(Res.string.setup_open_admin), { model.reset(Route.Admin("")) }, kind = ButtonKind.SECONDARY, icon = WpIcons.server)
        if (skipped.isNotEmpty() && progress?.dismissed != true) WpButton(stringResource(Res.string.setup_done_setting_up), dismiss, kind = ButtonKind.DIMMED)
        Spacer(Modifier.weight(1f))
        WpButton(stringResource(if (reading) Res.string.setup_open_library else Res.string.setup_sign_in_to_read), { leaveSetup(model) })
    }
}

/**
 * Admin's "Finish setting up" card (#76): shown on the overview until every setup step is done or the owner says
 * they're finished. It names the next step and goes back to it.
 */
@Composable
internal fun FinishSetupCard(model: AppModel) {
    val c = wp.colors
    var round by remember { mutableIntStateOf(0) }
    val progress by produceState<SetupProgress?>(null, model.client, round) { value = runCatching { model.client?.setupProgress() }.getOrNull() }
    val scope = rememberCoroutineScope()
    val p = progress ?: return
    if (!p.unfinished) return
    val left = p.steps.filter { it.state != "done" }
    val name = { id: String -> SETUP_STEPS.firstOrNull { it.first == id }?.second?.let { tr(it) } ?: id }
    Row(Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 28.dp).clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(horizontal = 20.dp, vertical = 18.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        WpIconView(WpIcons.sparkles, 20f, c.text2)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            WpText(stringResource(Res.string.setup_finish_card_title), 16f, c.text1, weight = FontWeight.SemiBold)
            WpText(pluralStringResource(Res.plurals.setup_finish_card_body, SETUP_STEPS.size, SETUP_STEPS.size - left.size, SETUP_STEPS.size,
                left.joinToString(", ") { name(it.id) }), 14f, c.text3)
        }
        if (!wp.isPhone) WpButton(stringResource(Res.string.setup_im_done), { scope.launch { runCatching { model.client?.changeSetup(null, "dismiss") }; round++ } }, kind = ButtonKind.DIMMED, compact = true)
        WpButton(stringResource(Res.string.setup_continue_setup), { model.reset(Route.Setup) }, kind = ButtonKind.SECONDARY, compact = true)
    }
}

/** Back to the reading side: the home when a reader is signed in here, else the reader's sign-in. */
internal fun leaveSetup(model: AppModel) {
    if (model.session != null) model.tab("home") else model.reset(Route.SignIn)
}

/**
 * What only some platforms can do for the admin: pick a plugin file and copy text. The web app
 * sets these; elsewhere they stay null and the admin hides what needs them.
 */
object AdminHooks {
    var pickFile: (suspend (accept: String) -> ByteArray?)? = null
    var copyText: ((String) -> Unit)? = null
}
