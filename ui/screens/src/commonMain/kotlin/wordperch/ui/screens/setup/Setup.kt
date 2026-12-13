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
import wordperch.client.WordPerchClient
import wordperch.client.adminOverview
import wordperch.client.capabilities
import wordperch.client.claim
import wordperch.client.configureLibrary
import wordperch.client.identity
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.grouped
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Load
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Problem
import wordperch.ui.screens.Route
import wordperch.ui.screens.failure

/*
 * First run, in a browser: claim the server with the one-time code its host prints, then connect
 * Kavita, then "Your server is ready". A claimed server whose owner session this browser lacks gets
 * the owner sign-in instead, with a recovery code from the host. Laid out as the prototype's setup
 * boards: the server's name at the top left and one centred column with the steps above it.
 */

internal const val CLAIM_COMMAND = "docker compose exec wordperch wordperch admin claim"
internal const val RECOVER_COMMAND = "docker compose exec wordperch wordperch admin recover"

/** What this browser may do on the server, as setup and the admin need to know it. */
internal class ServerState(
    val claimed: Boolean,
    /** This browser holds the owner's session. */
    val owner: Boolean,
    val ownerName: String?,
    val library: Boolean,
    val overview: AdminOverview?,
)

/** Asks the server who this browser is to it. Throws only when the server can't be reached. */
internal suspend fun loadServerState(client: WordPerchClient): ServerState {
    if (client.setupStatus().state == "claim_required") return ServerState(false, false, null, false, null)
    val overview = try { client.adminOverview() } catch (e: ApiException) { null }
    val me = runCatching { client.identity() }.getOrNull()
    val library = overview?.kavitaOrigin != null || runCatching { client.capabilities().libraryConfigured }.getOrDefault(false)
    return ServerState(true, overview != null, me?.takeIf { it.isOwner }?.name ?: me?.name, library, overview)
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

/** The setup page: claim, connect Kavita, ready; or the owner's sign-in. [changed] runs after each step. */
@Composable
fun SetupScreen(model: AppModel, changed: () -> Unit = {}) {
    val (load, reload) = rememberServerState(model)
    val after = { reload(); changed() }
    SetupFrame(model.serverName) {
        when (val state = load) {
            Load.Loading -> Unit
            is Load.Failed -> Problem(WpIcons.serverOff, "Can't reach your server", state.message, primary = StateAction("Try again", reload))
            is Load.Ready -> {
                val s = state.value
                when {
                    !s.claimed -> ClaimStep(model, recovering = false, libraryMissing = false, after)
                    !s.owner -> ClaimStep(model, recovering = true, libraryMissing = !s.library, after)
                    !s.library -> ConnectStep(model, after)
                    else -> ReadyStep(model, s)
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
            WpText("WordPerch Server", 15f, c.text1, weight = FontWeight.SemiBold)
            WpText("Setting up $serverName", 13f, c.text3)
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

/** The steps above the form: done ones ticked, the current one bright. */
@Composable
private fun Steps(current: Int) {
    val c = wp.colors
    val names = listOf("Claim", "Kavita", "Ready")
    Row(Modifier.fillMaxWidth().padding(bottom = 18.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        names.forEachIndexed { n, name ->
            val done = n < current
            val lit = n <= current
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Box(Modifier.fillMaxWidth().height(3.dp).clip(CircleShape).background(if (lit) c.text1 else c.control))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (done || (n == current && current == names.lastIndex)) WpIconView(WpIcons.check, 13f, c.text3)
                    WpText(name, 13f, if (n == current) c.text1 else c.text3, weight = if (n == current) FontWeight.SemiBold else FontWeight.Medium)
                }
            }
        }
    }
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
internal fun CopyButton(text: String, label: String = "Copy") {
    val copy = AdminHooks.copyText ?: return
    var copied by remember(text) { mutableStateOf(false) }
    WpButton(if (copied) "Copied" else label, { copy(text); copied = true }, kind = ButtonKind.SECONDARY, icon = if (copied) WpIcons.check else WpIcons.copy, compact = true)
}

@Composable
internal fun ProblemLine(text: String?) {
    text ?: return
    WpText(text, 14f, wp.colors.error, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 20f / 14f)
}

private fun claimProblem(e: Throwable, recovering: Boolean): String = when {
    e is ApiException -> when (e.status) {
        401 -> "The code is invalid or expired. Issue a new code on the server."
        403 -> "Use the configured private server address, or open this page on the server host."
        409 -> "An owner has already claimed this server. Use the recovery command instead."
        429 -> "There were too many attempts. Issue a new code on the server."
        422 -> if (recovering) "Check the owner name and the recovery code." else "Check your name and the setup code."
        else -> "The server could not accept that code."
    }
    else -> "Can't reach your server."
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
    if (!recovering) Steps(0)
    if (recovering) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (!LocalShortPhone.current) WpText("Owner sign-in", 13f, c.text3, weight = FontWeight.SemiBold)
            Heading("Sign in as the owner",
                (if (libraryMissing) "Your server is almost ready: its owner still needs to connect a Kavita library. " else "") +
                    "Run this on the server host for a one-time recovery code:")
        }
    } else {
        Heading("Set up your server", "This browser becomes the server's owner. Run this on the server host for a one-time setup code:")
    }
    Command(if (recovering) RECOVER_COMMAND else CLAIM_COMMAND)
    val short = LocalShortPhone.current
    val fields = @Composable { field: Modifier ->
        LabelledField(if (recovering) "Owner name" else "Your name", name,
            if (recovering) "The owner's name" else "How readers will see you", modifier = field)
        LabelledField(if (recovering) "Recovery code" else "Setup code", code,
            if (short) "43-character code" else "The 43-character code from the server", secret = true, onDone = { go() },
            help = "The code works once and expires soon.", modifier = field)
    }
    if (short) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp)) { fields(Modifier.weight(1f)) }
    else fields(Modifier)
    ProblemLine(problem)
    if (wp.isPhone && !LocalShortPhone.current && recovering) {
        WpButton(if (busy) "Checking…" else "Sign in as owner", { go() }, Modifier.fillMaxWidth(), enabled = ready && !busy)
        WpButton("Back to reading", { leaveSetup(model) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
    } else Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        if (recovering) WpButton("Back to reading", { leaveSetup(model) }, kind = ButtonKind.SECONDARY, icon = WpIcons.chevronLeft)
        Spacer(Modifier.weight(1f))
        WpButton(if (busy) "Checking…" else if (recovering) "Sign in as owner" else "Claim this server", { go() }, enabled = ready && !busy)
    }
}

/** Kavita's error codes, in words the owner can act on. */
internal fun kavitaProblem(e: Throwable): String = when (e) {
    is ApiException -> when {
        e.code == "installation_key_required" -> "On the server, run docker compose exec wordperch wordperch admin init-key. Then try again."
        e.code == "invalid_kavita_ca" -> "Check that the mounted Kavita CA bundle contains readable CA certificates."
        e.code == "upstream_tls_error" -> "Kavita certificate verification failed. Check the hostname, certificate validity and trusted CA."
        e.code == "upstream_dns_error" -> "The WordPerch server cannot resolve the Kavita hostname. Check its address and DNS settings."
        e.status == 401 -> "Kavita rejected the verification key."
        e.status == 409 -> "This installation is already bound to a different Kavita origin."
        e.status == 422 -> "Check the Kavita URL and verification key format."
        e.status == 403 -> "Sign in as the owner again, then try once more."
        else -> "Could not verify Kavita. Check the server address, TLS and supported version."
    }
    else -> "Could not reach WordPerch. Try again."
}

/** The Kavita connection form, shared by setup and the admin's Libraries page. */
@Composable
internal fun ConnectKavitaForm(model: AppModel, connected: (String) -> Unit, back: (() -> Unit)? = null) {
    val origin = rememberTextFieldState()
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
                key.edit { replace(0, length, "") }
                connected(result.version)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) {
                problem = kavitaProblem(e)
            }
            busy = false
        }
    }
    LabelledField("Kavita address", origin, "http://kavita:5000",
        help = "The address this server reaches Kavita at. For managed Kavita, enter http://kavita:5000.")
    LabelledField("Verification Auth Key", key, "An Auth Key from Kavita", secret = true, onDone = { go() },
        help = "In Kavita, open your user settings and copy an Auth Key. It is used once, to check the connection.")
    ProblemLine(problem)
    Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        back?.let { WpButton("Back", it, kind = ButtonKind.SECONDARY, icon = WpIcons.chevronLeft) }
        Spacer(Modifier.weight(1f))
        WpButton(if (busy) "Checking…" else "Verify and connect", { go() }, enabled = ready && !busy)
    }
}

@Composable
private fun ConnectStep(model: AppModel, done: () -> Unit) {
    Steps(1)
    Heading("Connect your Kavita library", "WordPerch reads your books from Kavita and never changes them. Readers then sign in with their own Kavita accounts.")
    ConnectKavitaForm(model, { done() })
}

@Composable
private fun ReadyStep(model: AppModel, state: ServerState) {
    val c = wp.colors
    val host = model.server?.substringAfter("://")?.substringBefore('/').orEmpty()
    val overview = state.overview
    Steps(2)
    Heading("Your server is ready", "Kavita is connected. Sign in to read, or invite the people you share your library with.")
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(horizontal = 20.dp, vertical = 18.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        WpIconView(WpIcons.plug, 20f, c.text2)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            WpText(overview?.kavitaOrigin?.let { "Kavita at $it" } ?: "Kavita", 16f, c.text1, weight = FontWeight.SemiBold)
            WpText(listOfNotNull("Connected", overview?.books?.let { "${grouped(it)} books" }, "WordPerch${overview?.version?.let { " $it" }.orEmpty()} at $host").joinToString(". "),
                14f, c.text3, maxLines = 2)
        }
    }
    val reading = model.session != null
    if (wp.isPhone && !LocalShortPhone.current) {
        WpButton(if (reading) "Open the library" else "Sign in to read", { leaveSetup(model) }, Modifier.fillMaxWidth())
        WpButton("Open server admin", { model.reset(Route.Admin("")) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = WpIcons.server)
    } else Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        WpButton("Open server admin", { model.reset(Route.Admin("")) }, kind = ButtonKind.SECONDARY, icon = WpIcons.server)
        Spacer(Modifier.weight(1f))
        WpButton(if (reading) "Open the library" else "Sign in to read", { leaveSetup(model) })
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
