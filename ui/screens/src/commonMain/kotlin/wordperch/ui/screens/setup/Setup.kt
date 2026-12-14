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
import wordperch.ui.kit.grouped
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Load
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Problem
import wordperch.ui.screens.Route
import wordperch.ui.screens.failure

/*
 * First run, in a browser (#76): a welcome, then five steps from an empty server to a book open in the reader.
 * Owner (claim with the one-time code the host prints), Library (connect Kavita), Preview (what it found), Invite
 * (a link or QR code per reader) and Read (the owner opens their first book with the key they already gave). Every
 * step after Owner can be skipped; the server keeps where setup stands, so it resumes at the first step left. A
 * claimed server whose owner session this browser lacks gets the owner sign-in instead. Laid out as the prototype's
 * setup boards: the server's name at the top left and one centred column with the steps above it.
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
internal val SETUP_STEPS = listOf("owner" to "Owner", "library" to "Library", "preview" to "Preview", "invite" to "Invite", "read" to "Read")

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
            is Load.Failed -> Problem(WpIcons.serverOff, "Can't reach your server", state.message, primary = StateAction("Try again", reload))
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
                    if (!wp.isPhone || n == at) WpText(name, 13f, if (n == at) c.text1 else c.text3, maxLines = 1,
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
        skip?.let { WpButton("Skip for now", it, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY) }
        back?.let { (label, go) -> WpButton(label, go, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED) }
    } else Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        back?.let { (label, go) -> WpButton(label, go, kind = ButtonKind.SECONDARY, icon = WpIcons.chevronLeft) }
        Spacer(Modifier.weight(1f))
        skip?.let { WpButton("Skip for now", it, kind = ButtonKind.DIMMED) }
        primary?.let { WpButton(it, onPrimary, enabled = enabled) }
    }
}

/** The first page of a server with no owner: what setup does, in five short lines. */
@Composable
private fun WelcomeStep(start: () -> Unit) {
    val c = wp.colors
    Heading("Welcome to WordPerch", "Your household's own reading server. Setting it up takes a few minutes, here in this browser.")
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(horizontal = 20.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)) {
        listOf(
            WpIcons.user to "Become the owner, with a code from the server",
            WpIcons.plug to "Connect your Kavita library",
            WpIcons.libraryBig to "See what it found",
            WpIcons.users to "Invite the people you read with",
            WpIcons.bookOpen to "Open your first book",
        ).forEach { (icon, line) ->
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                WpIconView(icon, 18f, c.text2)
                WpText(line, 15f, c.text1)
            }
        }
    }
    WpText("You can skip any step after the first and come back to it from server admin.", 14f, c.text3, lineHeight = 20f / 14f)
    StepActions("Get started", start)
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
    if (!recovering) Steps("owner")
    if (recovering) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (!LocalShortPhone.current) WpText("Owner sign-in", 13f, c.text3, weight = FontWeight.SemiBold)
            Heading("Sign in as the owner",
                (if (libraryMissing) "Your server is almost ready: its owner still needs to connect a Kavita library. " else "") +
                    "Run this on the server host for a one-time recovery code:")
        }
    } else {
        Heading("Become the owner", "This browser becomes the server's owner. Run this on the server host for a one-time setup code:")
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
        WpButton(if (busy) "Checking…" else if (recovering) "Sign in as owner" else "Become the owner", { go() }, enabled = ready && !busy)
    }
}

/** Kavita's error codes, in words the owner can act on (#76): what went wrong, then what to try. Never the key itself. */
internal fun kavitaProblem(e: Throwable): String = when (e) {
    is ApiException -> when {
        e.code == "installation_key_required" -> "On the server, run docker compose exec wordperch wordperch admin init-key. Then try again."
        e.code == "invalid_kavita_ca" -> "Check that the mounted Kavita CA bundle contains readable CA certificates."
        e.code == "upstream_tls_error" -> "Kavita's certificate wasn't trusted. Check the address's name matches the certificate, or use http:// inside your network."
        e.code == "upstream_dns_error" -> "This server can't find that name. Check the spelling, or use Kavita's IP address. For Kavita in the same Docker setup, enter http://kavita:5000."
        e.code == "upstream_unavailable" -> "Nothing answered at that address. Check Kavita is running and the port is right. For Kavita in the same Docker setup, enter http://kavita:5000."
        e.code == "upstream_contract" || e.code == "upstream_not_found" -> "Something answered at that address, but it isn't Kavita. Check the address and port: Kavita usually listens on 5000."
        e.code == "upstream_version" -> "This Kavita is too old for WordPerch. Update Kavita, then try again."
        e.code == "upstream_key_rejected" || e.status == 401 -> "Kavita didn't accept that Auth Key. In Kavita, open your user settings, copy an Auth Key again and paste it here."
        e.status == 409 -> "This installation is already bound to a different Kavita origin."
        e.status == 422 -> "Check the Kavita URL and verification key format."
        e.status == 403 -> "Sign in as the owner again, then try once more."
        else -> "Could not verify Kavita. Check the server address, TLS and supported version."
    }
    else -> "Could not reach WordPerch. Try again."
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
    LabelledField("Kavita address", origin, "http://kavita:5000",
        help = "The address this server reaches Kavita at. For managed Kavita, enter http://kavita:5000.")
    LabelledField("Verification Auth Key", key, "An Auth Key from Kavita", secret = true, onDone = { go() },
        help = "In Kavita, open your user settings and copy an Auth Key. It is used once, to check the connection.")
    ProblemLine(problem)
    StepActions(if (busy) "Checking…" else "Verify and connect", { go() }, enabled = ready && !busy, skip = skip, back = back?.let { "Back" to it })
}

@Composable
private fun ConnectStep(model: AppModel, progress: SetupProgress?, memory: SetupMemory, connected: (SetupFound?) -> Unit, skip: () -> Unit) {
    val c = wp.colors
    Steps("library", progress)
    Heading("Connect your library", "WordPerch reads your books from Kavita and never changes them. Readers then sign in with their own Kavita accounts.")
    ConnectKavitaForm(model, { }, keep = { result, origin, key -> memory.origin = origin; memory.key = key; connected(result.found) },
        skip = skip, initialOrigin = memory.origin.orEmpty())
    // Other kinds of library are added in admin, where each has its own form.
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        WpText("Not using Kavita?", 14f, c.text3)
        WpButton("Add another kind of library", { model.reset(Route.Admin("libraries")) }, kind = ButtonKind.DIMMED, compact = true)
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
        Heading("Your library looks empty",
            if (found.libraries.isEmpty()) "Kavita answered, but this Kavita account can't see any library." else "Kavita answered, but ${names(found.libraries)} has no books yet.")
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(horizontal = 20.dp, vertical = 16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)) {
            WpText("Try this in Kavita, then check again:", 15f, c.text1, weight = FontWeight.SemiBold)
            listOf(
                "Add a library that points at your books' folder, and let it scan.",
                "Or, if it's already there, give your account access to it under Users.",
                "Or scan the library again if you've just added books.",
            ).forEach { WpText("• $it", 15f, c.text2, lineHeight = 21f / 15f) }
        }
        ProblemLine(problem)
        StepActions(if (busy) "Checking…" else "Check again", again, enabled = !busy, skip = skip, back = "Connect again" to reconnect)
        return
    }
    val books = found?.books ?: state.overview?.books
    Heading("Here's your library", when {
        found == null -> "Kavita is connected" + (books?.let { ". It has ${grouped(it)} books." } ?: ".")
        else -> "Kavita shows ${grouped(found.books)} ${if (found.books == 1) "book" else "books"}" +
            (if (found.libraries.isEmpty()) "." else " in ${names(found.libraries)}.") + " Readers see the libraries their own Kavita account can."
    })
    if (found != null && found.titles.isNotEmpty()) Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(vertical = 6.dp)) {
        found.titles.forEach { title ->
            Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically) {
                WpIconView(WpIcons.book, 16f, c.text3)
                WpText(title, 15f, c.text1, maxLines = 1)
            }
        }
        if (found.books > found.titles.size) WpText("and ${grouped(found.books - found.titles.size)} more", 14f, c.text3, Modifier.padding(horizontal = 20.dp, vertical = 8.dp))
    }
    StepActions("Continue", next, skip = null, back = "Connect again" to reconnect)
}

private fun names(list: List<String>): String = when (list.size) {
    0 -> ""
    1 -> list[0]
    else -> list.dropLast(1).joinToString(", ") + " and " + list.last()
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
        Heading("Send $who this link", "It signs them in with their own Kavita account and works once. On a phone, they can scan the code.")
        val words = @Composable {
            link?.let { Command(it, 12f, prompt = false) }
            WpText("Or they enter this code when they sign in:", 13f, c.text3)
            Command(inv.code, 12f, prompt = false)
        }
        // Side by side where there's room; on a phone the code sits above, so the link gets the whole width.
        if (wp.isPhone) {
            link?.let { Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { QrCard(it, "A code that opens $who's invitation", 148.dp) } }
            words()
        } else Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(20.dp), verticalAlignment = Alignment.CenterVertically) {
            link?.let { QrCard(it, "A code that opens $who's invitation", 136.dp) }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(10.dp)) { words() }
        }
        StepActions("Continue", next, back = "Invite someone else" to { made = null; name.edit { replace(0, length, "") } })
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
                problem = if (e is ApiException && e.status == 422) "Enter their Kavita username, up to 80 characters." else failureMessage(e)
            }
            busy = false
        }
        Unit
    }
    Heading("Invite your household", "Each reader signs in with their own Kavita account and sees only the libraries Kavita lets them. Enter a reader's Kavita username to make their invitation.")
    LabelledField("Their Kavita username", name, "For example, sam", onDone = { go() },
        help = if (count > 0 || (progress?.invitations ?: 0) > 0) "You've invited ${count.coerceAtLeast(progress?.invitations ?: 0)} so far." else null)
    ProblemLine(problem)
    StepActions(if (busy) "Making it…" else "Make an invitation", go, enabled = name.text.isNotBlank() && !busy,
        skip = if (count > 0) null else skip, back = if (count > 0) "Continue" to next else null)
}

/** A QR code on its own white card, so a phone's camera reads it on a dark screen. */
@Composable
internal fun QrCard(text: String, description: String, side: androidx.compose.ui.unit.Dp) {
    Box(Modifier.clip(RoundedCornerShape(12.dp)).background(Color.White).padding(side / 14)) {
        WpQrCode(text, description, Modifier.size(side))
    }
}

private fun failureMessage(e: Throwable): String = if (e is ApiException) "The server couldn't do that. Try again." else "Can't reach your server."

/** The last step: the owner opens their first book, with the Kavita key they connected the library with when it's still here. */
@Composable
private fun ReadStep(model: AppModel, progress: SetupProgress?, memory: SetupMemory, skip: () -> Unit) {
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    Steps("read", progress)
    val reading = model.session != null
    val key = memory.key
    Heading("Open your first book", when {
        reading -> "You're signed in to read. Pick a book from your library."
        key != null -> "Read as the Kavita account you just connected. You won't need to enter it again."
        else -> "Sign in with your own Kavita account, then pick a book."
    })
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
                    problem = "That didn't sign you in. Sign in with your Kavita username and password instead."
                    memory.key = null
                }
                busy = false
            }
        }
        Unit
    }
    StepActions(if (busy) "Signing in…" else if (reading) "Open the library" else if (key != null) "Start reading" else "Sign in to read", start,
        enabled = !busy, skip = skip)
}

/** Every step done or skipped: what's set up, with skipped steps to come back to. */
@Composable
private fun ReadyStep(model: AppModel, state: ServerState, resume: (String) -> Unit, dismiss: () -> Unit) {
    val c = wp.colors
    val progress = state.progress
    val skipped = progress?.steps?.filter { it.state == "skipped" }.orEmpty()
    Steps("", progress)
    Heading(if (skipped.isEmpty()) "Your household is set up" else "You're nearly set up",
        if (skipped.isEmpty()) "Readers can sign in with their own Kavita accounts. Server admin has everything else."
        else "You skipped ${plural(skipped.size)}. Come back to ${if (skipped.size == 1) "it" else "them"} here or from server admin.")
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(vertical = 6.dp)) {
        SETUP_STEPS.forEach { (id, name) ->
            val st = progress?.state(id) ?: "done"
            Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically) {
                WpIconView(if (st == "done") WpIcons.circleCheck else WpIcons.circleAlert, 18f, if (st == "done") c.text2 else c.text3)
                WpText(name, 15f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
                if (st == "done") WpText("Done", 14f, c.text3)
                else WpButton("Do it now", { resume(id) }, kind = ButtonKind.SECONDARY, compact = true)
            }
        }
    }
    val reading = model.session != null
    if (wp.isPhone && !LocalShortPhone.current) {
        WpButton(if (reading) "Open the library" else "Sign in to read", { leaveSetup(model) }, Modifier.fillMaxWidth())
        WpButton("Open server admin", { model.reset(Route.Admin("")) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = WpIcons.server)
        if (skipped.isNotEmpty() && progress?.dismissed != true) WpButton("I'm done setting up", dismiss, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
    } else Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        WpButton("Open server admin", { model.reset(Route.Admin("")) }, kind = ButtonKind.SECONDARY, icon = WpIcons.server)
        if (skipped.isNotEmpty() && progress?.dismissed != true) WpButton("I'm done setting up", dismiss, kind = ButtonKind.DIMMED)
        Spacer(Modifier.weight(1f))
        WpButton(if (reading) "Open the library" else "Sign in to read", { leaveSetup(model) })
    }
}

private fun plural(n: Int) = if (n == 1) "a step" else "$n steps"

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
    val name = { id: String -> SETUP_STEPS.firstOrNull { it.first == id }?.second ?: id }
    Row(Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 28.dp).clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(horizontal = 20.dp, vertical = 18.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        WpIconView(WpIcons.sparkles, 20f, c.text2)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            WpText("Finish setting up", 16f, c.text1, weight = FontWeight.SemiBold)
            WpText("${SETUP_STEPS.size - left.size} of ${SETUP_STEPS.size} steps done. Still to do: ${left.joinToString(", ") { name(it.id) }}.", 14f, c.text3)
        }
        if (!wp.isPhone) WpButton("I'm done", { scope.launch { runCatching { model.client?.changeSetup(null, "dismiss") }; round++ } }, kind = ButtonKind.DIMMED, compact = true)
        WpButton("Continue setup", { model.reset(Route.Setup) }, kind = ButtonKind.SECONDARY, compact = true)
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
