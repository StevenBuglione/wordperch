package wordperch.ui.screens.setup

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import wordperch.client.adminApiKeys
import wordperch.client.createAdminApiKey
import wordperch.client.revokeAdminApiKey
import wordperch.client.AdminHome
import wordperch.client.AdminHomeChange
import wordperch.client.AdminHomeDateInput
import wordperch.client.AdminHomeEdition
import wordperch.client.AdminOverview
import wordperch.client.adminHome
import wordperch.client.addAdminHomeDate
import wordperch.client.changeAdminHome
import wordperch.client.removeAdminHomeDate
import wordperch.client.AgentRuntimeStatus
import wordperch.client.HarnessReadiness
import wordperch.client.AgentImage
import wordperch.client.AgentRun
import wordperch.client.AgentRollbackRefused
import wordperch.client.rollBackAgentImage
import wordperch.client.EgressProxyStatus
import wordperch.client.EgressRefusal
import wordperch.client.agentRuntime
import wordperch.client.AdminPlugin
import wordperch.client.AdminReader
import wordperch.client.ReaderPermissions
import wordperch.client.GroupPermission
import wordperch.client.ReaderPermissionsPage
import wordperch.client.IdentitySetup
import wordperch.client.IdentitySetupChange
import wordperch.client.groupPermissions
import wordperch.client.identitySetup
import wordperch.client.passwordSignIn
import wordperch.client.readerSignInEmail
import wordperch.client.removeIdentitySetup
import wordperch.client.saveIdentitySetup
import wordperch.client.unlinkReaderOidc
import wordperch.client.useGroupPermissions
import wordperch.study.UsageSummary
import wordperch.ui.screens.settings.label
import wordperch.ui.screens.settings.used
import wordperch.client.changeReaderPermissions
import wordperch.client.readerPermissions
import wordperch.client.ApiException
import wordperch.client.FeedbackItem
import wordperch.client.ServerJob
import wordperch.client.adminServerJobs
import wordperch.client.controlJob
import wordperch.client.startBackup
import wordperch.client.LocalProviderGrant
import wordperch.client.LocalProviderGrantUpdate
import wordperch.client.PluginRefused
import wordperch.client.ReaderInvitation
import wordperch.client.ServerSettings
import wordperch.client.ReaderOpenCode
import wordperch.client.SourceReplacementPreview
import wordperch.client.WordPerchClient
import wordperch.client.activateReplacement
import wordperch.client.adminFeedback
import wordperch.client.adminJobAction
import wordperch.client.adminJobs
import wordperch.client.adminModels
import wordperch.client.adminOverview
import wordperch.client.PluginRegistry
import wordperch.client.PluginRegistryEntry
import wordperch.client.addPluginRegistry
import wordperch.client.adminPlugins
import wordperch.client.installFromRegistry
import wordperch.client.pluginRegistries
import wordperch.client.pluginRegistryListing
import wordperch.client.removePluginRegistry
import wordperch.client.adminReaders
import wordperch.client.approvePlugin
import wordperch.client.changeProviderGrant
import wordperch.client.changeServerSettings
import wordperch.client.configurePlugin
import wordperch.client.deleteMetadataSchedule
import wordperch.client.installPlugin
import wordperch.client.inviteReader
import wordperch.client.localProviderStatus
import wordperch.client.markFeedback
import wordperch.client.metadataSchedules
import wordperch.client.pauseMetadataSchedule
import wordperch.client.previewReplacement
import wordperch.client.providerGrants
import wordperch.client.removePlugin
import wordperch.client.replyFeedback
import wordperch.client.scheduleMetadata
import wordperch.client.serverSettings
import wordperch.client.setPluginEnabled
import wordperch.client.startMetadataBatch
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.DraftPrompt
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.kit.LocalSheetDismiss
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.pullToDismiss
import wordperch.ui.kit.rememberDraftGuard
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSwitch
import wordperch.ui.kit.WpText
import wordperch.ui.kit.grouped
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Problem
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.failure
import wordperch.ui.screens.library.SectionLabel
import wordperch.ui.screens.reader.operationUuid
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.zIndex
import wordperch.client.AdminLibraries
import wordperch.client.AdminLibrary
import wordperch.client.LibraryKind
import wordperch.client.NewLibrary
import wordperch.client.adminLibraries
import wordperch.client.addLibrary
import wordperch.client.enableLibrary
import wordperch.client.orderLibraries
import wordperch.client.removeLibrary
import wordperch.client.setReaderAccounts
import wordperch.ui.kit.WpIconButton

/*
 * The server's own pages, for its owner, as the prototype's admin boards lay them out: a side bar of
 * places beside one page at a time. Only what the server really does is shown: its overview and
 * health, the Kavita connection, readers and their TVs with invitations, who may use the local AI
 * model, plugins, what readers sent, and the server's settings. A browser feature: phones, tablets
 * and TVs read; they don't administer.
 */

private class AdminPlace(val id: String, val label: String, val icon: WpIcon)

private val places = listOf(
    AdminPlace("", "Overview", WpIcons.layoutGrid),
    AdminPlace("libraries", "Libraries", WpIcons.libraryBig),
    AdminPlace("readers", "Readers and devices", WpIcons.users),
    AdminPlace("sign-in", "Sign-in", WpIcons.shieldCheck),
    AdminPlace("home", "Home", WpIcons.house),
    AdminPlace("ai", "AI and X-Ray", WpIcons.sparkles),
    AdminPlace("plugins", "Plugins", WpIcons.puzzle),
    AdminPlace("jobs", "Jobs", WpIcons.history),
    AdminPlace("keys", "API keys", WpIcons.lock),
    AdminPlace("feedback", "Feedback", WpIcons.messageCircle),
    AdminPlace("settings", "Settings", WpIcons.settings),
)

/** The admin page's name, for the browser's title. */
fun adminPageTitle(page: String): String = places.firstOrNull { it.id == page }?.label ?: "Overview"

/** The admin pages' addresses, for the browser's address bar. */
val adminPages: List<String> = places.map { it.id }

/** A value from the server that keeps showing while it reloads. */
private class Live<T>(val value: T?, val problem: String?, val reload: () -> Unit)

@Composable
private fun <T> rememberLive(vararg keys: Any?, block: suspend () -> T): Live<T> {
    var round by remember(*keys) { mutableIntStateOf(0) }
    var value by remember(*keys) { mutableStateOf<T?>(null) }
    var problem by remember(*keys) { mutableStateOf<String?>(null) }
    LaunchedEffect(*keys, round) {
        try {
            value = block()
            problem = null
        } catch (e: CancellationException) {
            throw e
        } catch (e: Throwable) {
            problem = adminProblem(e)
        }
    }
    return Live(value, problem) { round++ }
}

private fun adminProblem(e: Throwable): String = when {
    e is PluginRefused -> e.detail
    e is AgentRollbackRefused -> e.detail.trimEnd('.') + "."
    e is ApiException && (e.status == 401 || e.status == 403) -> "Your owner session ended. Sign in as the owner again."
    e is ApiException && e.code == "codex_operator_reader_required" -> CODEX_NEEDS_READER
    e is ApiException && e.code == "codex_voice_operator_required" -> "Turn on the operator’s ChatGPT plan first."
    else -> failure(e).message
}

/**
 * The admin at [route]'s page. A browser without the owner's session gets the owner sign-in (or,
 * on an unclaimed server, setup) in its place, and the admin once that succeeds.
 */
@Composable
fun AdminScreen(model: AppModel, route: Route.Admin) {
    val client = model.client ?: return
    var round by remember { mutableIntStateOf(0) }
    val gate = rememberLive(client, round) { loadServerState(client) }
    val state = gate.value
    if (state != null && state.claimed && state.owner) {
        AdminShell(model, route.page.takeIf { it in adminPages } ?: "", state)
        return
    }
    // On a phone this route is inset only at the top, for the owner's sheets (AdminShell); the rest stays clear here.
    val safe = if (wp.isPhone) Modifier.windowInsetsPadding(
        (LocalSafeInsets.current ?: WindowInsets.safeDrawing).only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)) else Modifier
    Box(Modifier.fillMaxSize().then(safe)) {
        when {
            state == null && gate.problem != null -> Problem(WpIcons.serverOff, "Can't reach your server", gate.problem,
                primary = StateAction("Try again", gate.reload))
            state == null -> Unit
            else -> SetupScreen(model) { round++ }
        }
    }
}

/** What the open page shares with the side bar: the overview and the invite panel. */
private class AdminUi {
    var inviting by mutableStateOf(false)
    /** The reader whose permissions are open in the side panel. */
    var permissionsFor by mutableStateOf<AdminReader?>(null)
}

@Composable
private fun AdminShell(model: AppModel, page: String, state: ServerState) {
    val c = wp.colors
    val client = model.client ?: return
    val overview = rememberLive(client) { client.adminOverview() }
    val ui = remember { AdminUi() }
    val narrow = wp.isPhone
    val name = state.ownerName ?: (model.session as? Session.Reader)?.profile?.name ?: "Owner"
    val go: (String) -> Unit = { model.reset(Route.Admin(it)) }
    Box(Modifier.fillMaxSize()) {
        // The prototype's warm light at the top left, behind the side bar.
        Box(Modifier.size(1100.dp).offset((-380).dp, (-520).dp).background(Brush.radialGradient(listOf(Color(0x405F4939), Color.Transparent))))
        if (narrow) {
            // The page keeps clear of the home indicator and cutouts; its sheets, outside it, reach the edges.
            Column(Modifier.fillMaxSize().windowInsetsPadding(
                (LocalSafeInsets.current ?: WindowInsets.safeDrawing).only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom))) {
                PhonePlaces(page, overview.value, model.serverName, go) { leaveSetup(model) }
                Box(Modifier.weight(1f)) { PageBody(model, page, overview, ui, phone = true) }
            }
        } else {
            Row(Modifier.fillMaxSize()) {
                SideBar(page, overview.value, name, model.serverName, go) { leaveSetup(model) }
                Box(Modifier.weight(1f).fillMaxHeight()) { PageBody(model, page, overview, ui, phone = false) }
            }
        }
        if (ui.inviting) InvitePanel(model, ui) { ui.inviting = false }
        ui.permissionsFor?.let { reader -> key(reader.id) { PermissionsPanel(model, reader) { ui.permissionsFor = null } } }
    }
}

@Composable
private fun PageBody(model: AppModel, page: String, overview: Live<AdminOverview>, ui: AdminUi, phone: Boolean) {
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState())
            .padding(start = if (phone) 20.dp else 44.dp, end = if (phone) 20.dp else 48.dp, top = if (phone) 12.dp else 38.dp, bottom = 64.dp),
    ) {
        Column(Modifier.widthIn(max = 1100.dp).fillMaxWidth()) {
            when (page) {
                "libraries" -> LibrariesPage(model, overview)
                "readers" -> ReadersPage(model, ui)
                "sign-in" -> SignInPage(model)
                "ai" -> AiPage(model)
                "home" -> HomePage(model)
                "plugins" -> PluginsPage(model, overview)
                "feedback" -> FeedbackPage(model)
                "jobs" -> JobsPage(model)
                "keys" -> ApiKeysPage(model)
                "settings" -> SettingsPage(model, overview)
                else -> OverviewPage(model, overview, ui)
            }
        }
    }
}

/* The side bar. */

@Composable
private fun SideBar(page: String, overview: AdminOverview?, name: String, serverName: String, go: (String) -> Unit, back: () -> Unit) {
    val c = wp.colors
    val rule = c.hairline
    Column(
        Modifier.width(if (wp.device == wordperch.ui.tokens.Device.TABLET) 232.dp else 260.dp).fillMaxHeight()
            .background(Color.White.copy(alpha = 0.03f))
            .drawBehind { drawLine(rule, Offset(size.width - 0.5f, 0f), Offset(size.width - 0.5f, size.height), 1f) }
            .padding(start = 16.dp, end = 16.dp, top = 28.dp, bottom = 22.dp),
    ) {
        Column(Modifier.padding(start = 12.dp, bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            WpText("WordPerch Server", 15f, c.text1, weight = FontWeight.SemiBold)
            WpText(overview?.let { "$serverName, running ${uptime(it.uptimeSeconds)}" } ?: serverName, 12f, c.text3, maxLines = 1)
        }
        places.forEach { place ->
            val waiting = if (place.id == "plugins") overview?.pluginsWaiting ?: 0 else 0
            PlaceRow(place.label, place.icon, place.id == page, waiting.takeIf { it > 0 }) { go(place.id) }
        }
        Spacer(Modifier.weight(1f))
        PlaceRow("Back to reading", WpIcons.bookOpen, false, null, back)
        Row(Modifier.padding(start = 12.dp, top = 12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            Initials(name)
            Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
                WpText(name, 14f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText("Server admin", 12f, c.text3)
            }
        }
    }
}

@Composable
private fun PlaceRow(label: String, icon: WpIcon, on: Boolean, count: Int?, open: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(
        Modifier.fillMaxWidth().height(40.dp).clip(RoundedCornerShape(10.dp)).semantics { selected = on }
            .wpTap(i, open).background(if (on) Color.White.copy(alpha = 0.12f) else if (i.focused) Color.White.copy(alpha = 0.06f) else Color.Transparent)
            .padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        WpIconView(icon, 18f, if (on) c.text1 else c.text2)
        WpText(label, 15f, if (on) c.text1 else c.text2, Modifier.weight(1f), weight = if (on) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
        count?.let {
            Box(Modifier.heightIn(min = 20.dp).clip(CircleShape).background(c.control).padding(horizontal = 7.dp, vertical = 2.dp)
                .semantics { contentDescription = "$it waiting for approval" }, contentAlignment = Alignment.Center) {
                WpText("$it", 12f, c.text1, weight = FontWeight.SemiBold)
            }
        }
    }
}

@Composable
private fun Initials(name: String) {
    val initials = name.split(' ', '-', '.').filter { it.isNotBlank() }.take(2).joinToString("") { it.take(1).uppercase() }.ifEmpty { "?" }
    Box(Modifier.size(30.dp).clip(CircleShape).background(wp.colors.avatar), contentAlignment = Alignment.Center) {
        WpText(initials, 12f, wp.colors.text1, weight = FontWeight.SemiBold)
    }
}

/** A narrow window: the places as a row of chips under the server's name. */
@Composable
private fun PhonePlaces(page: String, overview: AdminOverview?, serverName: String, go: (String) -> Unit, back: () -> Unit) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth().padding(top = 16.dp, bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText("WordPerch Server", 15f, c.text1, weight = FontWeight.SemiBold)
                WpText(overview?.let { "$serverName, running ${uptime(it.uptimeSeconds)}" } ?: serverName, 12f, c.text3, maxLines = 1)
            }
            WpButton("Back to reading", back, kind = ButtonKind.SECONDARY, compact = true)
        }
        var expanded by remember(page) { mutableStateOf(false) }
        Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp)) {
            WpButton(adminPageTitle(page), { expanded = !expanded }, Modifier.fillMaxWidth(),
                icon = if (expanded) WpIcons.x else WpIcons.chevronDown, compact = true, kind = ButtonKind.SECONDARY)
            if (expanded) Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState())) {
                places.filter { it.id != page }.forEach { place ->
                    PlaceRow(place.label, place.icon, false, null) { expanded = false; go(place.id) }
                }
            }
        }
    }
}

/* Pieces every page uses. */

@Composable
private fun PageHeader(title: String, subtitle: String?, action: (@Composable () -> Unit)? = null) {
    val c = wp.colors
    val words: @Composable (Modifier) -> Unit = { modifier ->
        Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
            WpText(title, if (wp.isPhone) 28f else 32f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold, letterSpacing = -0.5f)
            subtitle?.let { WpText(it, 16f, c.text3, lineHeight = 23f / 16f) }
        }
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        // A phone held upright has no room beside the title, so the page's action sits under it. Turned
        // sideways it has the width but little height, so the action goes beside the title as on a tablet.
        if (wp.isPhone && maxWidth < 600.dp) {
            Column(Modifier.fillMaxWidth().padding(bottom = 28.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                words(Modifier.fillMaxWidth())
                action?.invoke()
            }
            return@BoxWithConstraints
        }
        Row(Modifier.fillMaxWidth().padding(bottom = if (wp.isPhone) 20.dp else 36.dp), horizontalArrangement = Arrangement.spacedBy(24.dp),
            verticalAlignment = Alignment.Top) {
            words(Modifier.weight(1f))
            action?.let { Box(Modifier.padding(top = if (wp.isPhone) 4.dp else 18.dp)) { it() } }
        }
    }
}

@Composable
private fun SectionLabel(text: String, modifier: Modifier = Modifier) =
    WpText(text, 14f, wp.colors.text2, modifier.padding(bottom = 10.dp).semantics { heading() }, weight = FontWeight.SemiBold)

/** A small round mark beside a status. */
@Composable
private fun Dot(tone: Color) = Box(Modifier.size(7.dp).clip(CircleShape).background(tone))

/** A card the admin uses for one thing that stands alone, such as the Kavita connection. */
@Composable
private fun Panel(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(wp.colors.fill2).padding(horizontal = 20.dp, vertical = 18.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp), content = content)
}

@Composable
private fun Note(text: String?) {
    text ?: return
    WpText(text, 14f, wp.colors.text2, Modifier.padding(top = 10.dp).semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 20f / 14f)
}

/** A loading or failed page's stand-in. */
@Composable
private fun Pending(problem: String?, retry: () -> Unit) {
    if (problem == null) {
        WpText("Loading…", 15f, wp.colors.text3)
        return
    }
    Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        WpText(problem, 15f, wp.colors.text2, Modifier.weight(1f, fill = false))
        WpButton("Try again", retry, kind = ButtonKind.SECONDARY, compact = true)
    }
}

/** A table's column heads; [columns] pairs each name with its share of the width. */
@Composable
private fun TableHead(vararg columns: Pair<String, Float>) {
    val c = wp.colors
    val rule = c.hairline
    Row(Modifier.fillMaxWidth().height(36.dp).drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        columns.forEach { (name, share) -> WpText(name, 13f, c.text3, Modifier.weight(share), weight = FontWeight.Medium, maxLines = 1) }
    }
}

@Composable
private fun TableRow(content: @Composable RowScope.() -> Unit) {
    val rule = wp.colors.hairline
    Row(Modifier.fillMaxWidth().heightIn(min = 54.dp).drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 12.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically, content = content)
}

/** A switch that is its own control, for a table's cell. */
@Composable
private fun Toggle(on: Boolean, label: String, enabled: Boolean = true, set: (Boolean) -> Unit) {
    val i = rememberInteraction()
    Box(Modifier.semantics { contentDescription = label; stateDescription = if (on) "On" else "Off" }
        .wpTap(i, { set(!on) }, role = Role.Switch, enabled = enabled)) { WpSwitch(on) }
}

/** Runs one change at a time and reports how it went. */
private class Actions(private val scope: kotlinx.coroutines.CoroutineScope) {
    var busy by mutableStateOf<String?>(null)
    var message by mutableStateOf<String?>(null)
    fun run(key: String, done: String? = null, block: suspend () -> Unit) {
        if (busy != null) return
        busy = key
        message = null
        scope.launch {
            try {
                block()
                message = done
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) {
                message = adminProblem(e)
            }
            busy = null
        }
    }
}

@Composable
private fun rememberActions(): Actions {
    val scope = rememberCoroutineScope()
    return remember { Actions(scope) }
}

/* Overview. */

private class Attention(val title: String, val detail: String, val urgent: Boolean, val action: String?, val place: String?)

@Composable
private fun OverviewPage(model: AppModel, overview: Live<AdminOverview>, ui: AdminUi) {
    val c = wp.colors
    val value = overview.value
    val looks = value?.let { v ->
        buildList {
            if (v.kavitaOrigin == null) add(Attention("No library connected", "Connect your Kavita server so readers can sign in.", true, "Connect", "libraries"))
            if (v.pluginsWaiting > 0) add(Attention("${plural(v.pluginsWaiting, "plugin is", "plugins are")} waiting for approval",
                "Review what each one asks to do before it runs.", false, "Review", "plugins"))
            if ((v.health.diskPercent ?: 0) >= 90) add(Attention("The disk is almost full",
                "${bytes(v.health.diskUsedBytes)} of ${bytes(v.health.diskTotalBytes)} used.", true, null, null))
            if (v.readers == 0 && v.kavitaOrigin != null) add(Attention("No readers yet", "Invite someone, or sign in to read yourself.", false, "Invite", "invite"))
        }
    }
    PageHeader("Overview", when {
        looks == null -> null
        looks.isEmpty() -> "Everything is running."
        else -> "Everything is running. ${plural(looks.size, "thing could", "things could")} use a look."
    }) { WpButton("Refresh", overview.reload, kind = ButtonKind.SECONDARY, icon = WpIcons.refreshCw) }
    if (value == null) { Pending(overview.problem, overview.reload); return }
    FinishSetupCard(model)
    Stats(listOf(
        (value.books?.let(::grouped) ?: "—") to if (value.books == null) "Books (open the library once to count)" else "Books",
        "${value.readers}" to if (value.readers == 1) "Reader" else "Readers",
        "${value.devices}" to if (value.devices == 1) "Paired TV" else "Paired TVs",
        "${value.plugins}" to if (value.plugins == 1) "Plugin" else "Plugins",
        bytes(value.health.diskUsedBytes) to "of ${bytes(value.health.diskTotalBytes)} used",
    ))
    val wide = !wp.isPhone && wp.device != wordperch.ui.tokens.Device.TABLET
    val needs: @Composable (Modifier) -> Unit = { modifier ->
        Column(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
            SectionLabel("Needs a look", Modifier.padding(top = 4.dp))
            if (looks.isNullOrEmpty()) {
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(c.fill2).padding(horizontal = 18.dp, vertical = 20.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    WpIconView(WpIcons.circleCheck, 18f, c.text2)
                    WpText("Nothing needs your attention.", 16f, c.text1, weight = FontWeight.Medium)
                }
            } else looks.forEach { look ->
                Row(Modifier.fillMaxWidth().heightIn(min = 64.dp).clip(RoundedCornerShape(14.dp)).background(c.fill2).padding(start = 18.dp, end = 16.dp, top = 12.dp, bottom = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Dot(if (look.urgent) c.error else c.text2)
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        WpText(look.title, 16f, c.text1, weight = FontWeight.SemiBold)
                        WpText(look.detail, 14f, c.text3)
                    }
                    if (look.action != null && look.place != null) WpButton(look.action, {
                        if (look.place == "invite") { model.reset(Route.Admin("readers")); ui.inviting = true } else model.reset(Route.Admin(look.place))
                    }, kind = ButtonKind.SECONDARY, compact = true)
                }
            }
        }
    }
    if (wide) {
        Row(Modifier.fillMaxWidth().padding(top = 40.dp), horizontalArrangement = Arrangement.spacedBy(40.dp), verticalAlignment = Alignment.Top) {
            needs(Modifier.weight(1f))
            Health(value, model, Modifier.width(368.dp))
        }
    } else {
        Column(Modifier.padding(top = 32.dp), verticalArrangement = Arrangement.spacedBy(28.dp)) {
            needs(Modifier.fillMaxWidth())
            Health(value, model, Modifier.fillMaxWidth())
        }
    }
}

@Composable
private fun Stats(stats: List<Pair<String, String>>) {
    val c = wp.colors
    val rule = c.hairline
    if (wp.isPhone) {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            stats.chunked(2).forEach { pair ->
                Row(Modifier.fillMaxWidth()) {
                    pair.forEach { (value, label) ->
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            WpText(value, 28f, c.text1, weight = FontWeight.SemiBold)
                            WpText(label, 13f, c.text3, maxLines = 2)
                        }
                    }
                    if (pair.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }
        return
    }
    Row(Modifier.fillMaxWidth().height(96.dp)) {
        stats.forEachIndexed { n, (value, label) ->
            Column(
                Modifier.weight(1f).fillMaxHeight()
                    .drawBehind { if (n > 0) drawLine(rule, Offset(0f, 0f), Offset(0f, size.height), 1f) }
                    .padding(start = if (n > 0) 24.dp else 0.dp, top = 18.dp, end = 12.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                WpText(value, 34f, c.text1, weight = FontWeight.SemiBold, letterSpacing = -0.5f, maxLines = 1)
                WpText(label, 14f, c.text3, maxLines = 2)
            }
        }
    }
}

@Composable
private fun Health(value: AdminOverview, model: AppModel, modifier: Modifier) {
    val c = wp.colors
    val rule = c.hairline
    val host = model.server?.substringAfter("://")?.substringBefore('/').orEmpty()
    Column(modifier.clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(20.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        WpText("Server health", 14f, c.text2, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
        Meter("CPU", value.health.cpuPercent)
        Meter("Memory", value.health.memoryPercent)
        Meter("Disk", value.health.diskPercent)
        Column(Modifier.fillMaxWidth().drawBehind { drawLine(rule, Offset(0f, 0f), Offset(size.width, 0f), 1f) }.padding(top = 14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)) {
            listOf(
                "Version" to "WordPerch ${value.version}",
                "Kavita" to if (value.kavitaOrigin != null) "Connected" else "Not connected",
                "Uptime" to uptime(value.uptimeSeconds),
                "Address" to host,
            ).forEach { (label, text) ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpText(label, 14f, c.text3, Modifier.weight(1f))
                    WpText(text, 14f, c.text1, maxLines = 1)
                }
            }
        }
    }
}

@Composable
private fun Meter(label: String, percent: Int?) {
    percent ?: return
    val c = wp.colors
    Column(Modifier.fillMaxWidth().semantics { contentDescription = "$label $percent percent" }, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(Modifier.fillMaxWidth()) {
            WpText(label, 14f, c.text1, Modifier.weight(1f))
            WpText("$percent%", 14f, c.text2)
        }
        Box(Modifier.fillMaxWidth().height(4.dp).clip(CircleShape).background(c.control)) {
            Box(Modifier.fillMaxWidth(percent.coerceIn(0, 100) / 100f).height(4.dp).clip(CircleShape).background(c.text1))
        }
    }
}

/* Libraries. */

@Composable
private fun LibrariesPage(model: AppModel, overview: Live<AdminOverview>) {
    val c = wp.colors
    var connected by remember { mutableStateOf<String?>(null) }
    val value = overview.value
    if (value == null) {
        PageHeader("Libraries", null)
        Pending(overview.problem, overview.reload)
        return
    }
    if (value.kavitaOrigin == null) {
        PageHeader("Libraries", "Your books come from your Kavita server. WordPerch reads them through each reader's own Kavita account.")
        Panel {
            WpText("Connect Kavita", 18f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
            ConnectKavitaForm(model, { version -> connected = version; overview.reload() })
        }
        Note(connected?.let { "Connected to Kavita $it." })
        return
    }
    LibraryList(model)
    SectionLabel("Replace Kavita", Modifier.padding(top = 40.dp))
    ReplaceLibrary(model) { overview.reload() }
}

/*
 * The owner's libraries (#186). Kavita, the library readers sign in to, stays first; the others follow in the owner's
 * order, which readers see too. Drag a library by its handle, or use Move up and Move down; on TV only those two move
 * it, and nothing else changes there. Removing a library keeps what readers made with its books.
 */
@Composable
private fun LibraryList(model: AppModel) {
    val client = model.client ?: return
    val tv = wp.isTv
    val live = rememberLive(client) { client.adminLibraries() }
    var shown by remember { mutableStateOf<AdminLibraries?>(null) }
    LaunchedEffect(live.value) { live.value?.let { shown = it } }
    var adding by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    PageHeader("Libraries", "Readers sign in through the first library. The others follow it in this order wherever books are listed.") {
        if (!tv) WpButton("Add library", { adding = true; problem = null }, icon = WpIcons.plus)
    }
    val all = shown
    if (all == null) { Pending(live.problem, live.reload); return }
    val first = all.libraries.filter { it.first }
    var others by remember { mutableStateOf(emptyList<AdminLibrary>()) }
    LaunchedEffect(all) { others = all.libraries.filterNot { it.first } }
    /** Sends a change; the list the server answers with is the one shown. */
    fun change(block: suspend () -> AdminLibraries) {
        if (busy) return
        busy = true
        problem = null
        scope.launch {
            try { shown = block() } catch (e: CancellationException) { throw e } catch (e: Throwable) {
                problem = "Couldn't change your libraries. ${adminProblem(e)}"
                others = all.libraries.filterNot { it.first }
                live.reload()
            }
            busy = false
        }
    }
    fun save(order: List<AdminLibrary>) {
        if (busy || order.map { it.id } == all.libraries.filterNot { it.first }.map { it.id }) return
        others = order
        change { client.orderLibraries(order.map { it.id }) }
    }
    if (adding) AddLibrary(model, all.kinds, { adding = false }) { shown = it; adding = false }
    // Dragging: the row held, and how far it has moved since it last changed places.
    var held by remember { mutableStateOf<String?>(null) }
    var moved by remember { mutableFloatStateOf(0f) }
    val heights = remember { mutableStateMapOf<String, Int>() }
    Column(Modifier.fillMaxWidth().padding(top = if (adding) 24.dp else 0.dp)) {
        first.forEach { library -> key(library.id) { LibraryRow(library, null, removing = false) } }
        others.forEachIndexed { i, library ->
            key(library.id) {
                val moves = LibraryMoves(
                    up = if (i > 0) { { save(others.toMutableList().apply { add(i - 1, removeAt(i)) }) } } else null,
                    down = if (i < others.lastIndex) { { save(others.toMutableList().apply { add(i + 1, removeAt(i)) }) } } else null,
                    toggle = { change { client.enableLibrary(library.id, library.state == "disabled") } },
                    remove = { removing = library.id },
                    accounts = if (library.accounts && !tv) { { change { client.setReaderAccounts(library.id, !library.readerAccounts) } } } else null,
                    drag = if (tv) null else Modifier.pointerInput(library.id) {
                        detectDragGestures(
                            onDragStart = { held = library.id; moved = 0f },
                            onDragEnd = { held = null; moved = 0f; save(others) },
                            onDragCancel = { held = null; moved = 0f; others = all.libraries.filterNot { it.first } },
                        ) { change, drag ->
                            change.consume()
                            moved += drag.y
                            val list = others
                            val at = list.indexOfFirst { it.id == library.id }
                            val next = list.getOrNull(at + 1)
                            val previous = list.getOrNull(at - 1)
                            if (next != null && moved > (heights[next.id] ?: 0) / 2f) {
                                moved -= heights[next.id] ?: 0
                                others = list.toMutableList().apply { add(at + 1, removeAt(at)) }
                            } else if (previous != null && moved < -(heights[previous.id] ?: 0) / 2f) {
                                moved += heights[previous.id] ?: 0
                                others = list.toMutableList().apply { add(at - 1, removeAt(at)) }
                            }
                        }
                    },
                )
                Box(Modifier.onSizeChanged { heights[library.id] = it.height }.zIndex(if (held == library.id) 1f else 0f)
                    .graphicsLayer { translationY = if (held == library.id) moved else 0f }) {
                    LibraryRow(library, moves, removing = removing == library.id, lifted = held == library.id,
                        confirm = { removing = null; change { client.removeLibrary(library.id) } }, cancel = { removing = null })
                }
            }
        }
    }
    if (others.isEmpty() && !tv) Note("Add a library to offer its books beside Kavita's, to every reader you allow.")
    ProblemLine(problem)
}

/** What a library beside the first can do. Null [up] or [down]: it can't move that way. Null [drag]: no handle. */
private class LibraryMoves(
    val up: (() -> Unit)?, val down: (() -> Unit)?, val toggle: () -> Unit, val remove: () -> Unit, val drag: Modifier?,
    /** Turns readers' own accounts on or off, for a library whose kind has them. */
    val accounts: (() -> Unit)? = null,
)

@Composable
private fun LibraryRow(
    library: AdminLibrary, moves: LibraryMoves?, removing: Boolean, lifted: Boolean = false,
    confirm: () -> Unit = {}, cancel: () -> Unit = {},
) {
    val c = wp.colors
    val tv = wp.isTv
    val phone = wp.isPhone
    val status = when (library.state) {
        "disabled" -> "Disabled. Readers don't see it."
        "unavailable" -> "Unavailable. WordPerch can't open it right now."
        else -> listOfNotNull("Connected", library.books?.let { plural(it, "book", "books") },
            if (library.readerAccounts) "${plural(library.linkedReaders, "reader", "readers")} linked" else null).joinToString(" · ")
    }
    val rule = c.hairline
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(if (lifted) c.fill2 else Color.Transparent)
        .drawBehind { if (!lifted) drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 8.dp, vertical = 14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
            // The first library has no handle; the others keep their place in line with it.
            val drag = moves?.drag
            if (!tv) Box(Modifier.size(24.dp, 40.dp).then(drag ?: Modifier).then(if (drag != null) Modifier.semantics {
                contentDescription = "Drag to reorder ${library.name}"
            } else Modifier), contentAlignment = Alignment.Center) {
                if (drag != null) WpIconView(WpIcons.gripVertical, 18f, c.text3)
            }
            Box(Modifier.size(40.dp).clip(RoundedCornerShape(10.dp)).background(c.fill2), contentAlignment = Alignment.Center) {
                WpIconView(WpIcons.libraryBig, 20f, c.text2)
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    WpText(library.name, 16f, c.text1, Modifier.weight(1f, fill = false), weight = FontWeight.SemiBold, maxLines = 1)
                    if (library.first) WpText("Readers sign in here", 12f, c.text2,
                        Modifier.clip(RoundedCornerShape(6.dp)).background(c.control).padding(horizontal = 8.dp, vertical = 3.dp), maxLines = 1)
                }
                WpText("${library.kind} · ${library.location}", 14f, c.text3, maxLines = 1)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Dot(when (library.state) { "disabled" -> c.text3; "unavailable" -> c.error; else -> c.text1 })
                    WpText(status, 14f, c.text2, maxLines = 2)
                }
            }
            if (moves != null && !phone) LibraryActions(library, moves)
        }
        if (moves != null && phone) Row(Modifier.fillMaxWidth().padding(start = 38.dp)) { LibraryActions(library, moves) }
        moves?.accounts?.let { flip ->
            ReaderAccountsSwitch(library.name, library.readerAccounts, flip, Modifier.padding(start = if (phone) 38.dp else 92.dp))
        }
        if (removing) Panel(Modifier.padding(start = if (phone) 0.dp else 38.dp)) {
            WpText("Remove ${library.name}?", 16f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
            WpText("Readers lose its books from their library. Their notes, highlights and places in those books stay, " +
                "and come back if you add the same library again.", 15f, c.text2, lineHeight = 21f / 15f)
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
                WpButton("Cancel", cancel, kind = ButtonKind.SECONDARY)
                WpButton("Remove library", confirm, icon = WpIcons.trash2)
            }
        }
    }
}

@Composable
private fun LibraryActions(library: AdminLibrary, moves: LibraryMoves) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        MoveButton(WpIcons.arrowUp, "Move ${library.name} up", moves.up)
        MoveButton(WpIcons.arrowDown, "Move ${library.name} down", moves.down)
        if (!wp.isTv) {
            WpButton(if (library.state == "disabled") "Enable" else "Disable", moves.toggle, kind = ButtonKind.SECONDARY, compact = true)
            WpButton("Remove", moves.remove, kind = ButtonKind.SECONDARY, compact = true)
        }
    }
}

/** Whether readers link their own accounts on a library that has them, or read it through the owner's. */
@Composable
private fun ReaderAccountsSwitch(name: String, on: Boolean, flip: () -> Unit, modifier: Modifier = Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(modifier.fillMaxWidth().wpTap(i, flip, role = Role.Switch).padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText("Readers use their own accounts", 15f, c.text1, weight = FontWeight.Medium)
            WpText(if (on) "Each reader links their account on $name in Settings and sees only what it allows."
                else "Every reader you allow sees $name through your account.", 14f, c.text3, lineHeight = 19f / 14f)
        }
        WpSwitch(on)
    }
}

/** Move up or down, or an empty space where the library can't move further, so the buttons beside it stay put. */
@Composable
private fun MoveButton(icon: WpIcon, label: String, onClick: (() -> Unit)?) {
    if (onClick == null) Box(Modifier.size(wp.sizes.controlHeight.dp)) else WpIconButton(icon, label, onClick)
}

/** Adds a library of a kind this server has installed. Kavita isn't one: readers reach it through their own accounts. */
@Composable
private fun AddLibrary(model: AppModel, kinds: List<LibraryKind>, cancel: () -> Unit, added: (AdminLibraries) -> Unit) {
    val c = wp.colors
    var kind by remember { mutableStateOf(kinds.firstOrNull()) }
    // A library with accounts of its own lets each reader link theirs, unless the owner chooses to share their own.
    var ownAccounts by remember(kind) { mutableStateOf(kind?.accounts == true) }
    val name = rememberTextFieldState()
    val location = rememberTextFieldState()
    val credential = rememberTextFieldState()
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    Panel {
        WpText("Add a library", 18f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
        val chosen = kind
        if (chosen == null) {
            WpText("No other kind of library is installed on this server. Kavita stays the library readers sign in to, " +
                "since each reader reaches it through their own account.", 15f, c.text2, lineHeight = 21f / 15f)
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) { WpButton("Close", cancel, kind = ButtonKind.SECONDARY) }
            return@Panel
        }
        if (kinds.size > 1) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            kinds.forEach { k -> WpChip(k.name, k.id == chosen.id, { kind = k; problem = null }) }
        }
        LabelledField("Name", name, "Family shelf", help = "What readers see beside its sections.")
        LabelledField(chosen.location, location, chosen.example)
        chosen.credential?.let { LabelledField(it, credential, it, secret = true) }
        if (chosen.accounts) ReaderAccountsSwitch(name.text.toString().trim().ifEmpty { "this library" }, ownAccounts, { ownAccounts = !ownAccounts })
        ProblemLine(problem)
        val ready = name.text.isNotBlank() && location.text.isNotBlank() && (chosen.credential == null || credential.text.isNotBlank())
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
            WpButton("Cancel", cancel, kind = ButtonKind.SECONDARY, enabled = !busy)
            WpButton(if (busy) "Checking…" else "Add library", {
                val client = model.client
                if (client != null && ready && !busy) scope.launch {
                    busy = true
                    problem = null
                    try {
                        added(client.addLibrary(NewLibrary(chosen.id, name.text.toString().trim(), location.text.toString().trim(),
                            credential.text.toString().takeIf { chosen.credential != null }, readerAccounts = chosen.accounts && ownAccounts)))
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Throwable) {
                        problem = when ((e as? ApiException)?.code) {
                            "library_unreachable" -> "WordPerch couldn't open that library. Check where it is" +
                                (chosen.credential?.let { " and the ${it.lowercase()}" } ?: "") + ", then try again."
                            "library_already_added" -> "That library is already on the list."
                            "invalid_library" -> "Check the library's name and where it is."
                            else -> adminProblem(e)
                        }
                    }
                    busy = false
                }
            }, enabled = ready && !busy)
        }
    }
}

/** Moves WordPerch to a different Kavita: a review first, which leaves the current library active, then the switch. */
@Composable
private fun ReplaceLibrary(model: AppModel, replaced: () -> Unit) {
    val c = wp.colors
    var open by remember { mutableStateOf(false) }
    val origin = rememberTextFieldState()
    val key = rememberTextFieldState()
    var review by remember { mutableStateOf<SourceReplacementPreview?>(null) }
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    var done by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    fun reset() {
        open = false; review = null; problem = null
        key.edit { replace(0, length, "") }
    }
    if (!open) {
        Panel {
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                WpText("If you rebuilt or moved Kavita, review the new connection first. Your current library stays active during review.",
                    16f, c.text2, lineHeight = 1.4f)
                WpButton("Review new library", { open = true; done = null }, kind = ButtonKind.SECONDARY)
            }
        }
        Note(done)
        return
    }
    Panel {
        val pending = review
        if (pending == null) {
            LabelledField("Replacement Kavita address", origin, "https://kavita.example.com")
            LabelledField("Administrator Auth Key", key, "An Auth Key from a Kavita administrator", secret = true)
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WpText("${pending.origin}, Kavita ${pending.version}, ${plural(pending.availableLibraries, "library", "libraries")}", 16f, c.text1, weight = FontWeight.SemiBold)
                WpText(if (pending.matchesCurrentInstallation) "Kavita reports the current installation ID."
                    else "Kavita reports a new or previously unverified installation ID.", 15f, c.text2)
                WpText("Switch from generation ${pending.currentGeneration} to ${pending.nextGeneration}.", 15f, c.text2)
                WpText("Archives ${pending.archived.readers} reader links, ${pending.archived.titles} titles and ${pending.archived.checkpoints} reading positions. " +
                    "Readers will need to sign in again.", 15f, c.text2, lineHeight = 21f / 15f)
            }
        }
        ProblemLine(problem)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
            WpButton("Cancel", { reset() }, kind = ButtonKind.SECONDARY, enabled = !busy)
            WpButton(if (busy) "Checking…" else if (pending != null) "Activate replacement" else "Review replacement", {
                val client = model.client
                if (client != null && !busy) scope.launch {
                    busy = true
                    problem = null
                    try {
                        if (pending == null) review = client.previewReplacement(origin.text.toString(), key.text.toString())
                        else {
                            val result = client.activateReplacement(pending.reviewId, key.text.toString())
                            origin.edit { replace(0, length, "") }
                            reset()
                            done = "Kavita replaced. This is library generation ${result.generation}; readers sign in again."
                            replaced()
                        }
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Throwable) {
                        problem = when {
                            e is ApiException && e.status == 409 -> { review = null; "The review or Kavita installation changed. Review the replacement again." }
                            e is ApiException && (e.status == 401 || e.code == "kavita_admin_required") -> "Enter an Auth Key from a Kavita administrator."
                            e is ApiException -> "Could not verify the replacement. Check the server address, certificate and verification key."
                            else -> "Could not reach WordPerch. Try again."
                        }
                    }
                    busy = false
                }
            }, enabled = !busy && origin.text.isNotBlank() && key.text.isNotBlank())
        }
    }
}

/* Readers and devices. */

@Composable
private fun ReadersPage(model: AppModel, ui: AdminUi) {
    val c = wp.colors
    val client = model.client ?: return
    val readers = rememberLive(client, ui.inviting) { client.adminReaders() }
    // Totals only: counts and reported costs. What each reader asked about stays theirs.
    val totals = rememberLive(client, ui.permissionsFor) { client.readerUsage() }.value?.associateBy { it.reader }.orEmpty()
    val list = readers.value?.readers
    val devices = list.orEmpty().flatMap { r -> r.devices.map { it to r.name } }
    PageHeader("Readers and devices", list?.let { "${plural(it.size, "reader", "readers")}, ${plural(devices.size, "paired TV", "paired TVs")}." }) {
        WpButton("Invite a reader", { ui.inviting = true }, icon = WpIcons.plus)
    }
    if (list == null) { Pending(readers.problem, readers.reload); return }
    SectionLabel("Readers")
    if (!wp.isPhone && list.isNotEmpty()) TableHead("Reader" to 2f, "Status" to 1.4f, "Sign-in" to 1.2f, "TVs" to .6f, "AI, 30 days" to 1.2f, "" to 1.1f)
    if (list.isEmpty()) TableRow { WpText("No readers yet. Invite someone, or sign in to read yourself.", 15f, c.text3) }
    list.forEach { reader ->
        if (wp.isPhone) TableRow {
            BoxWithConstraints(Modifier.fillMaxWidth()) {
                val details: @Composable (Modifier) -> Unit = { modifier ->
                    Column(modifier, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        WpText(reader.name, 17f, c.text1, weight = FontWeight.SemiBold)
                        val status = if (!reader.active) "Removed" else if (reader.signedIn) "Signed in" else "Signed out"
                        WpText("$status  ·  ${signInWith(reader)}  ·  ${plural(reader.devices.size, "paired TV", "paired TVs")}", 14f, c.text2)
                        totals[reader.id]?.usage?.let { WpText(usageLine(it), 14f, c.text2) }
                    }
                }
                val permissions: @Composable (Modifier) -> Unit = { modifier ->
                    WpButton("Permissions", { ui.permissionsFor = reader }, modifier, kind = ButtonKind.SECONDARY, compact = true)
                }
                // Sideways, Permissions sits beside the reader so it stays on the short screen.
                if (maxWidth >= 600.dp) Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(16.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    details(Modifier.weight(1f))
                    permissions(Modifier)
                } else Column(Modifier.fillMaxWidth().padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    details(Modifier.fillMaxWidth())
                    permissions(Modifier)
                }
            }
        } else TableRow {
            WpText(reader.name, 15f, c.text1, Modifier.weight(2f), weight = FontWeight.SemiBold, maxLines = 1)
            Row(Modifier.weight(1.4f), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Dot(if (!reader.active) c.text4 else if (reader.signedIn) c.text1 else c.text4)
                WpText(if (!reader.active) "Removed" else if (reader.signedIn) "Signed in" else "Signed out", 15f, c.text2)
            }
            WpText(signInWith(reader), 15f, c.text2, Modifier.weight(1.2f), maxLines = 1)
            WpText("${reader.devices.size}", 15f, c.text2, Modifier.weight(.6f))
            WpText(totals[reader.id]?.usage?.let { shortUsage(it) } ?: "–", 15f, c.text2, Modifier.weight(1.2f), maxLines = 1)
            Box(Modifier.weight(1.1f), contentAlignment = Alignment.CenterEnd) {
                WpButton("Permissions", { ui.permissionsFor = reader }, kind = ButtonKind.SECONDARY, compact = true)
            }
        }
    }
    SectionLabel("Paired TVs", Modifier.padding(top = 44.dp))
    if (!wp.isPhone && devices.isNotEmpty()) TableHead("Device" to 2f, "Reader" to 1.4f, "Session ends" to 1f)
    if (devices.isEmpty()) TableRow { WpText("No TVs paired yet. Open WordPerch on a TV to pair it.", 15f, c.text3) }
    devices.forEach { (device, reader) ->
        if (wp.isPhone) TableRow {
            Column(Modifier.fillMaxWidth().padding(vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(device.name, 17f, c.text1, weight = FontWeight.SemiBold)
                WpText("$reader  ·  Expires ${dateOf(device.expiresAt)}", 14f, c.text2)
            }
        } else TableRow {
            Row(Modifier.weight(2f), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpIconView(WpIcons.tv, 16f, c.text2)
                WpText(device.name, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
            }
            WpText(reader, 15f, c.text2, Modifier.weight(1.4f), maxLines = 1)
            WpText(dateOf(device.expiresAt), 15f, c.text2, Modifier.weight(1f))
        }
    }
    WpText("Each reader can unpair their own TVs from Settings, under Devices.", 13f, c.text3, Modifier.padding(top = 14.dp))
}

private fun signInWith(reader: AdminReader) = if (reader.oidcLinked) "Kavita or ID" else "Kavita"

/** "37 requests" or "37 of 300", the owner's view of one reader's last 30 days. */
private fun shortUsage(u: UsageSummary) = used(u.month, u.limits.monthly) +
    if (u.limits.monthly == null) (if (u.month == 1) " request" else " requests") else ""

/** One reader's totals for the owner, in a sentence. */
private fun usageLine(u: UsageSummary): String = listOfNotNull(
    "AI: ${shortUsage(u)} in 30 days",
    u.costs.takeIf { it.isNotEmpty() }?.joinToString(", ") { it.label() },
    if (u.uncertain > 0) "${u.uncertain} unconfirmed" else null,
).joinToString("  ·  ")

private val dailyChoices = listOf(null, 10, 25, 50, 100)
private val monthlyChoices = listOf(null, 100, 300, 600, 1000)

/**
 * One reader's permissions, in the side panel: which of their Kavita libraries they see and what they may do.
 * Everything starts allowed; these only narrow what the Kavita account already allows. The server applies a
 * change from the reader's next request, on every device and paired TV.
 */
@Composable
private fun PermissionsPanel(model: AppModel, reader: AdminReader, close: () -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    val phone = wp.isPhone
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    val page = rememberLive(client) { client.readerPermissions(reader.id) }
    var draft by remember { mutableStateOf<ReaderPermissions?>(null) }
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val loaded = page.value
    LaunchedEffect(loaded) { if (loaded != null && draft == null) draft = loaded.permissions }
    // One standard sheet (#74): scrim, one-step Back and Escape, safe area, focus kept inside on TV.
    WpModal(close, hold = busy) {
        val draftGuard = rememberDraftGuard(!busy && loaded != null && draft != null && draft != loaded.permissions)
        Column(
            Modifier.align(if (phone) Alignment.BottomCenter else Alignment.CenterEnd).then(if (phone) Modifier.fillMaxWidth().fillMaxHeight(.9f) else Modifier.width(512.dp).fillMaxHeight())
                .padding(if (phone) 0.dp else 16.dp).pullToDismiss(if (phone) LocalSheetDismiss.current else null)
                .clip(if (phone) RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp) else RoundedCornerShape(24.dp)).background(c.raised)
                .then(if (phone) Modifier.windowInsetsPadding(safe.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)) else Modifier).padding(28.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    WpText("Permissions", 22f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
                    WpText(reader.name, 15f, c.text2, maxLines = 1)
                }
                val i = rememberInteraction()
                Box(Modifier.size(32.dp).clip(CircleShape).semantics { contentDescription = "Close" }.wpTap(i, close).background(c.control),
                    contentAlignment = Alignment.Center) { WpIconView(WpIcons.x, 16f, c.text1) }
            }
            val current = draft
            if (loaded == null || current == null) {
                Pending(page.problem, page.reload)
                return@Column
            }
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                SectionLabel("Libraries")
                PermissionRow("All their libraries", "Every library their Kavita account can see, including new ones.", current.libraries == null) { all ->
                    draft = current.copy(libraries = if (all) null else loaded.libraries.map { it.id })
                }
                val chosen = current.libraries
                if (chosen != null) loaded.libraries.forEach { library ->
                    PermissionRow(library.name, null, library.id in chosen) { on ->
                        draft = current.copy(libraries = if (on) chosen + library.id else chosen - library.id)
                    }
                }
                if (!loaded.librariesAvailable) WpText("Kavita didn't list ${reader.name}'s libraries just now. The saved choice still applies.",
                    13f, c.text3, Modifier.padding(top = 4.dp), lineHeight = 18f / 13f)
                SectionLabel("Allowed", Modifier.padding(top = 22.dp))
                PermissionRow("Download books", "Open books to read, keep them offline and export them.", current.download) { draft = current.copy(download = it) }
                PermissionRow("Upload files", "Import reading archives and metadata files.", current.upload) { draft = current.copy(upload = it) }
                PermissionRow("Edit metadata", "Change book details and run metadata jobs.", current.metadata) { draft = current.copy(metadata = it) }
                PermissionRow("Intelligence", "Ask, study, recaps and the other AI features.", current.intelligence) { draft = current.copy(intelligence = it) }
                if (current.intelligence) {
                    SectionLabel("AI request limits", Modifier.padding(top = 22.dp))
                    LimitChoice("Each day", dailyChoices, current.dailyRequests) { draft = current.copy(dailyRequests = it) }
                    LimitChoice("Each month", monthlyChoices, current.monthlyRequests) { draft = current.copy(monthlyRequests = it) }
                    WpText("A request counts once it’s sent to a model. ${reader.name} sees a gentle note at 80 % and can still use books, notes and sources at the limit.",
                        13f, c.text3, Modifier.padding(top = 4.dp), lineHeight = 18f / 13f)
                    loaded.usage?.let { u ->
                        SectionLabel("Usage", Modifier.padding(top = 22.dp))
                        UsageFact("Last 24 hours", used(u.day, u.limits.daily))
                        UsageFact("Last 30 days", used(u.month, u.limits.monthly))
                        if (u.costs.isNotEmpty()) UsageFact("Reported cost", u.costs.joinToString(", ") { it.label() })
                        if (u.unpriced > 0) UsageFact("Cost unknown", "${u.unpriced}")
                        if (u.uncertain > 0) UsageFact("Unconfirmed", "${u.uncertain}")
                        WpText("Totals only. What ${reader.name} asked about, and which books, stays private to them.",
                            13f, c.text3, Modifier.padding(top = 4.dp), lineHeight = 18f / 13f)
                    }
                }
                WpText("These add to what ${reader.name}'s Kavita account allows. Reading data stays their own either way.",
                    13f, c.text3, Modifier.padding(top = 14.dp), lineHeight = 18f / 13f)
                ReaderSignInSection(model, reader, loaded, page.reload) { fresh -> draft = fresh.permissions }
            }
            DraftPrompt(draftGuard, "Discard your changes?", "Keep editing", close)
            ProblemLine(problem ?: if (limitsValid(current)) null else "The daily limit can’t be more than the monthly limit.")
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
                WpButton("Cancel", close, kind = ButtonKind.SECONDARY)
                WpButton(if (busy) "Saving…" else "Save", {
                    if (!busy) scope.launch {
                        busy = true
                        problem = try {
                            client.changeReaderPermissions(reader.id, current)
                            close()
                            null
                        } catch (e: CancellationException) {
                            throw e
                        } catch (e: Throwable) {
                            if (e is ApiException && e.status == 403) "Sign in as the owner again to change permissions." else failure(e).message
                        }
                        busy = false
                    }
                }, enabled = !busy && current != loaded.permissions && limitsValid(current))
            }
        }
    }
}

/**
 * How a reader signs in with the owner's provider (#138): the email the owner expects, whether an account is linked,
 * and whether the provider's groups or the owner set their permissions.
 */
@Composable
private fun ReaderSignInSection(model: AppModel, reader: AdminReader, page: ReaderPermissionsPage, reload: () -> Unit,
                                changed: (ReaderPermissionsPage) -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    val actions = rememberActions()
    val email = remember(page.signInEmail) { TextFieldState(page.signInEmail.orEmpty()) }
    SectionLabel("Sign-in", Modifier.padding(top = 22.dp))
    when (page.setBy) {
        "groups" -> WpText("Set by ${reader.name}'s provider groups" + (if (page.groups.isEmpty()) "." else ": ${page.groups.joinToString(", ")}.") +
            " Saving a change here sets them by hand instead.", 13f, c.text3, Modifier.padding(horizontal = 4.dp), lineHeight = 18f / 13f)
        "owner" -> if (page.oidcLinked) Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically) {
            WpText("You set these by hand. The provider's groups don't change them.", 13f, c.text3, Modifier.weight(1f), lineHeight = 18f / 13f)
            WpButton("Use groups", { actions.run("groups") { changed(client.useGroupPermissions(reader.id)); reload() } },
                kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
        }
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText("Sign-in email", 16f, c.text1, weight = FontWeight.Medium)
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            val save = {
                actions.run("email", "Saved.") {
                    changed(client.readerSignInEmail(reader.id, email.text.toString().trim().ifEmpty { null }))
                    reload()
                }
            }
            WpField(email, "name@example.com", Modifier.weight(1f), icon = null, keyboard = androidx.compose.ui.text.input.KeyboardType.Email, onDone = { save() })
            WpButton("Save", { save() }, kind = ButtonKind.SECONDARY, compact = true,
                enabled = actions.busy == null && email.text.toString().trim() != page.signInEmail.orEmpty())
        }
        WpText("When ${reader.name} signs in at your provider with this email, and the provider has verified it, their account is linked to them.",
            13f, c.text3, lineHeight = 18f / 13f)
    }
    if (page.oidcLinked) Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically) {
        WpText("Provider account linked", 15f, c.text2, Modifier.weight(1f))
        WpButton("Unlink", { actions.run("unlink", "Unlinked.") { changed(client.unlinkReaderOidc(reader.id)); reload() } },
            kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
    }
    actions.message?.let { WpText(it, 13f, c.text2, Modifier.padding(horizontal = 4.dp).semantics { liveRegion = LiveRegionMode.Polite }) }
}

/* Sign-in (#138). */

/** What a sign-in setup refusal means, for the owner. */
private fun signInSetupProblem(e: Throwable): String = when ((e as? ApiException)?.code) {
    "oidc_unavailable" -> "The provider didn't answer at that address. Check the issuer URL."
    "oidc_issuer_mismatch" -> "The provider names a different issuer. Copy the issuer URL exactly as your provider shows it."
    "oidc_pkce_unsupported" -> "The provider doesn't support PKCE, which WordPerch requires."
    "oidc_misconfigured" -> "Check the issuer URL (https), the client ID and the provider's name (40 characters at most)."
    "oidc_secret_unavailable" -> "The kept client secret can't be opened. Enter it again."
    "oidc_managed_by_environment" -> "The server's environment sets the provider. Change it there."
    "oidc_required" -> "Set up a provider first, so readers have another way in."
    "password_sign_in_required" -> "Turn password sign-in back on first, so readers have a way in."
    "email_in_use" -> "Another reader already has that email."
    "invalid_email" -> "That doesn't look like an email address."
    "invalid_permissions" -> "Name each group once, in 128 characters at most."
    else -> adminProblem(e)
}

@Composable
private fun SignInPage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val live = rememberLive(client) { client.identitySetup() }
    var setup by remember { mutableStateOf<IdentitySetup?>(null) }
    LaunchedEffect(live.value) { live.value?.let { setup = it } }
    PageHeader("Sign-in", "How readers sign in: your identity provider, Kavita passwords and what each provider group may do.")
    val value = setup
    if (value == null) {
        Pending(live.problem, live.reload)
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(32.dp)) {
        ProviderSection(client, value) { setup = it }
        PasswordSection(client, value) { setup = it }
        if (value.source != null) GroupSection(client, value) { setup = it }
    }
}

@Composable
private fun ProviderSection(client: wordperch.client.WordPerchClient, setup: IdentitySetup, saved: (IdentitySetup) -> Unit) {
    val c = wp.colors
    val actions = rememberActions()
    var problem by remember { mutableStateOf<String?>(null) }
    Column {
        SectionLabel("Identity provider")
        if (setup.source == "environment") {
            SettingLine("Name", setup.name.orEmpty())
            SettingLine("Issuer", setup.issuer.orEmpty())
            SettingLine("Client ID", setup.clientId.orEmpty())
            Note("The server's environment sets this provider (WORDPERCH_OIDC_*). Change it there and restart the server.")
            return@Column
        }
        val name = remember(setup) { TextFieldState(setup.name.orEmpty()) }
        val issuer = remember(setup) { TextFieldState(setup.issuer.orEmpty()) }
        val clientId = remember(setup) { TextFieldState(setup.clientId.orEmpty()) }
        val secret = remember(setup) { TextFieldState() }
        val admins = remember(setup) { TextFieldState(setup.adminGroups.joinToString(", ")) }
        val readers = remember(setup) { TextFieldState(setup.readerGroups.joinToString(", ")) }
        fun list(state: TextFieldState) = state.text.toString().split(',').map(String::trim).filter(String::isNotEmpty)
        Column(verticalArrangement = Arrangement.spacedBy(14.dp), modifier = Modifier.padding(top = 8.dp).widthIn(max = 720.dp)) {
            AdminField("Name on the sign-in button", name, "Household ID")
            AdminField("Issuer URL", issuer, "https://id.example.com/application/o/wordperch/")
            AdminField("Client ID", clientId, "wordperch")
            AdminField("Client secret", secret, if (setup.hasSecret) "Kept. Enter a new one to replace it." else "Leave empty for a public client", secret = true)
            AdminField("Administrator groups", admins, "Members may administer this server. Separate with commas.")
            AdminField("Reader groups", readers, "Only members may sign in. Empty: any linked account.")
        }
        WpText("Register these at your provider:", 14f, c.text2, Modifier.padding(top = 18.dp))
        AddressLine("Redirect URI", setup.redirectUri)
        AddressLine("Back-channel logout", setup.logoutUri)
        ProblemLine(problem)
        actions.message?.let { Note(it) }
        Row(Modifier.fillMaxWidth().padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
            if (setup.source == "admin") WpButton("Remove", {
                problem = null
                actions.run("remove", "Removed. Readers sign in with Kavita.") {
                    try { saved(client.removeIdentitySetup()) } catch (e: ApiException) { problem = signInSetupProblem(e) }
                }
            }, kind = ButtonKind.SECONDARY, enabled = actions.busy == null)
            WpButton(if (actions.busy == "save") "Checking…" else "Save", {
                problem = null
                actions.run("save", "Saved. Readers can sign in with ${name.text.toString().trim()}.") {
                    try {
                        saved(client.saveIdentitySetup(IdentitySetupChange(issuer.text.toString().trim(), clientId.text.toString().trim(),
                            secret.text.toString().takeIf(String::isNotEmpty), name.text.toString().trim(), setup.roleClaim, list(admins), list(readers))))
                    } catch (e: ApiException) {
                        problem = signInSetupProblem(e)
                    }
                }
            }, enabled = actions.busy == null && issuer.text.isNotBlank() && clientId.text.isNotBlank() && name.text.isNotBlank())
        }
    }
}

@Composable
private fun PasswordSection(client: wordperch.client.WordPerchClient, setup: IdentitySetup, saved: (IdentitySetup) -> Unit) {
    val c = wp.colors
    val actions = rememberActions()
    var problem by remember { mutableStateOf<String?>(null) }
    Column {
        SectionLabel("Kavita passwords")
        Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(14.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText("Sign in with Kavita", 16f, c.text1, weight = FontWeight.Medium)
                WpText(when {
                    setup.passwordSignInForced -> "The server's environment keeps this on (WORDPERCH_PASSWORD_SIGN_IN=on)."
                    setup.source == null -> "Readers sign in with their Kavita password or key. Set up a provider to turn this off."
                    setup.passwordSignIn -> "Readers may use their Kavita password or key as well as ${setup.name ?: "your provider"}."
                    else -> "Readers sign in with ${setup.name ?: "your provider"} only. An invited reader still joins with Kavita once."
                }, 13f, c.text3, lineHeight = 18f / 13f)
            }
            Toggle(setup.passwordSignIn, "Sign in with Kavita", enabled = actions.busy == null && setup.source != null && !setup.passwordSignInForced) { on ->
                problem = null
                actions.run("password") {
                    try { saved(client.passwordSignIn(on)) } catch (e: ApiException) { problem = signInSetupProblem(e) }
                }
            }
        }
        if (!setup.passwordSignIn) Note("If the provider stops working, set WORDPERCH_PASSWORD_SIGN_IN=on on the server to sign in with Kavita again.")
        ProblemLine(problem)
    }
}

@Composable
private fun GroupSection(client: wordperch.client.WordPerchClient, setup: IdentitySetup, saved: (IdentitySetup) -> Unit) {
    val c = wp.colors
    val actions = rememberActions()
    var problem by remember { mutableStateOf<String?>(null) }
    var draft by remember(setup.groups) { mutableStateOf(setup.groups) }
    val adding = rememberTextFieldState()
    Column {
        SectionLabel("Permissions by group")
        WpText("Each sign-in sets a reader's permissions from their groups. A reader in several gets everything any of them allows. " +
            "Readers you set by hand in Readers and devices keep your choice.", 13f, c.text3, Modifier.padding(horizontal = 4.dp, vertical = 4.dp), lineHeight = 18f / 13f)
        if (draft.isNotEmpty() && wp.isPhone) draft.forEachIndexed { index, group ->
            fun set(change: GroupPermission) { draft = draft.toMutableList().also { it[index] = change } }
            Column(Modifier.fillMaxWidth().padding(top = 10.dp).clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(horizontal = 12.dp, vertical = 8.dp)) {
                Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        WpText(group.group, 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                        WpText(group.libraries?.let { "${it.size} libraries" } ?: "All libraries", 13f, c.text3, maxLines = 1)
                    }
                    WpButton("Remove", { draft = draft - group }, kind = ButtonKind.DIMMED, compact = true)
                }
                PermissionRow("Download books", null, group.download) { set(group.copy(download = it)) }
                PermissionRow("Upload files", null, group.upload) { set(group.copy(upload = it)) }
                PermissionRow("Edit metadata", null, group.metadata) { set(group.copy(metadata = it)) }
                PermissionRow("Intelligence", null, group.intelligence) { set(group.copy(intelligence = it)) }
            }
        } else if (draft.isNotEmpty()) {
            TableHead("Group" to 2f, "Download" to 1f, "Upload" to 1f, "Metadata" to 1f, "Intelligence" to 1f, "" to .6f)
            draft.forEachIndexed { index, group ->
                fun set(change: GroupPermission) { draft = draft.toMutableList().also { it[index] = change } }
                TableRow {
                    Column(Modifier.weight(2f)) {
                        WpText(group.group, 15f, c.text1, weight = FontWeight.Medium, maxLines = 1)
                        WpText(group.libraries?.let { "${it.size} libraries" } ?: "All libraries", 13f, c.text3, maxLines = 1)
                    }
                    Box(Modifier.weight(1f)) { Toggle(group.download, "${group.group}: Download") { set(group.copy(download = it)) } }
                    Box(Modifier.weight(1f)) { Toggle(group.upload, "${group.group}: Upload") { set(group.copy(upload = it)) } }
                    Box(Modifier.weight(1f)) { Toggle(group.metadata, "${group.group}: Metadata") { set(group.copy(metadata = it)) } }
                    Box(Modifier.weight(1f)) { Toggle(group.intelligence, "${group.group}: Intelligence") { set(group.copy(intelligence = it)) } }
                    Box(Modifier.weight(.6f), contentAlignment = Alignment.CenterEnd) {
                        val i = rememberInteraction()
                        Box(Modifier.size(32.dp).clip(CircleShape).semantics { contentDescription = "Remove ${group.group}" }
                            .wpTap(i, { draft = draft - group }).background(c.control), contentAlignment = Alignment.Center) { WpIconView(WpIcons.x, 14f, c.text2) }
                    }
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            val add = {
                val name = adding.text.toString().trim()
                if (name.isNotEmpty() && draft.none { it.group == name }) {
                    draft = draft + GroupPermission(name)
                    adding.clearText()
                }
            }
            WpField(adding, "Group name, as the provider sends it", Modifier.weight(1f), icon = null, onDone = { add() })
            WpButton("Add group", { add() }, kind = ButtonKind.SECONDARY, compact = true, enabled = adding.text.isNotBlank())
        }
        ProblemLine(problem)
        actions.message?.let { Note(it) }
        Row(Modifier.fillMaxWidth().padding(top = 14.dp), horizontalArrangement = Arrangement.End) {
            WpButton("Save groups", {
                problem = null
                actions.run("groups", "Saved. Each reader's next sign-in uses them.") {
                    try { saved(client.groupPermissions(draft)) } catch (e: ApiException) { problem = signInSetupProblem(e) }
                }
            }, enabled = actions.busy == null && draft != setup.groups)
        }
    }
}

/** An address the owner copies into the provider: beside its label on a wide screen, under it on a phone, whole. */
@Composable
private fun AddressLine(label: String, value: String) {
    val c = wp.colors
    if (!wp.isPhone) return SettingLine(label, value)
    val rule = c.hairline
    Column(Modifier.fillMaxWidth().drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 4.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        WpText(label, 15f, c.text1, weight = FontWeight.Medium)
        WpText(value, 14f, c.text3, lineHeight = 20f / 14f)
    }
}

@Composable
private fun AdminField(label: String, state: TextFieldState, placeholder: String, secret: Boolean = false) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText(label, 14f, wp.colors.text2, weight = FontWeight.Medium)
        WpField(state, placeholder, Modifier.fillMaxWidth(), icon = null, secret = secret)
    }
}

private fun limitsValid(p: ReaderPermissions): Boolean {
    val daily = p.dailyRequests
    val monthly = p.monthlyRequests
    return daily == null || monthly == null || daily <= monthly
}

@Composable
private fun LimitChoice(label: String, choices: List<Int?>, value: Int?, set: (Int?) -> Unit) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(label, 16f, c.text1, weight = FontWeight.Medium)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            // A limit set elsewhere (the API) sits in order among the usual ones, after "No limit".
            (listOf<Int?>(null) + (choices.filterNotNull() + listOfNotNull(value)).distinct().sorted()).forEach { n ->
                WpChip(n?.toString() ?: "No limit", n == value, { set(n) }, fullTouch = true)
            }
        }
    }
}

@Composable
private fun UsageFact(label: String, value: String) {
    val c = wp.colors
    Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        WpText(label, 15f, c.text2, Modifier.weight(1f))
        WpText(value, 15f, c.text1, weight = FontWeight.Medium)
    }
}

@Composable
private fun PermissionRow(label: String, description: String?, on: Boolean, set: (Boolean) -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).wpTap(i, { set(!on) }, role = Role.Switch)
            .semantics { stateDescription = if (on) "On" else "Off" }.padding(horizontal = 4.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(label, 16f, c.text1, weight = FontWeight.Medium, maxLines = 1)
            description?.let { WpText(it, 13f, c.text3, lineHeight = 18f / 13f) }
        }
        WpSwitch(on)
    }
}

/** The invite panel, at the right over the page as the prototype draws it. */
@Composable
private fun InvitePanel(model: AppModel, ui: AdminUi, close: () -> Unit) {
    val c = wp.colors
    val name = rememberTextFieldState()
    var invitation by remember { mutableStateOf<ReaderInvitation?>(null) }
    var invited by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val phone = wp.isPhone
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    val valid = name.text.isNotBlank() && name.text.trim().length <= 80
    val create = {
        val client = model.client
        if (client != null && valid && !busy) scope.launch {
            busy = true
            problem = null
            invitation = null
            try {
                invitation = client.inviteReader(name.text.toString())
                invited = name.text.toString().trim()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Throwable) {
                problem = when {
                    e is ApiException && e.status == 409 -> "There are too many active invitations. Try again when one expires."
                    e is ApiException && e.status == 403 -> "Sign in as the owner again to invite a reader."
                    e is ApiException -> "Could not create an invitation. Try again."
                    else -> "Can't reach your server."
                }
            }
            busy = false
        }
    }
    // One standard sheet (#74): scrim, one-step Back and Escape, safe area, focus kept inside on TV.
    WpModal(close, hold = busy) {
        Column(
            Modifier.align(if (phone) Alignment.BottomCenter else Alignment.CenterEnd).then(if (phone) Modifier.fillMaxWidth() else Modifier.width(512.dp).fillMaxHeight())
                .padding(if (phone) 0.dp else 16.dp).pullToDismiss(if (phone) LocalSheetDismiss.current else null)
                .clip(if (phone) RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp) else RoundedCornerShape(24.dp)).background(c.raised)
                .then(if (phone) Modifier.windowInsetsPadding(safe.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)) else Modifier).padding(28.dp),
            verticalArrangement = Arrangement.spacedBy(22.dp),
        ) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                WpText("Invite a reader", 22f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
                val i = rememberInteraction()
                Box(Modifier.size(32.dp).clip(CircleShape).semantics { contentDescription = "Close" }.wpTap(i, close).background(c.control),
                    contentAlignment = Alignment.Center) { WpIconView(WpIcons.x, 16f, c.text1) }
            }
            WpText("Readers sign in with their own Kavita account. An invitation lets one Kavita user in, once, even while this server takes no new readers.",
                15f, c.text3, lineHeight = 21f / 15f)
            LabelledField("Kavita username", name, "Their exact username in Kavita", onDone = { create() },
                help = "Use the name exactly as Kavita has it. Up to 80 characters.")
            ProblemLine(problem)
            invitation?.let { inv ->
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpText("Invitation for $invited", 13f, c.text2, weight = FontWeight.SemiBold)
                    Command(inv.code, prompt = false)
                    // The same code as a link: opening it fills the code into sign-in.
                    model.server?.let { server -> Command("$server/reader/?invite=${inv.code}", 12f, prompt = false) }
                    WpText("Share the code or the link with $invited. They sign in with their Kavita account; the code works once and expires in one hour.",
                        13f, c.text3, lineHeight = 18f / 13f)
                }
            }
            Spacer(Modifier.weight(1f, fill = !phone))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
                WpButton(if (invitation != null) "Done" else "Cancel", close, kind = ButtonKind.SECONDARY)
                WpButton(if (busy) "Creating…" else if (invitation != null) "Create another" else "Create invite", { create() }, enabled = valid && !busy)
            }
        }
    }
}

/* AI and X-Ray. */

@Composable
private fun AiPage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val models = rememberLive(client) { client.adminModels() }
    var selection by remember(client) { mutableStateOf<String?>(null) }
    val target = selection ?: models.value?.firstOrNull()?.id
    val grants = rememberLive(client, target) { client.providerGrants(target) }
    val jobs = rememberLive(client) { client.adminJobs() }
    val runtime = rememberLive(client) { client.agentRuntime() }
    val actions = rememberActions()
    var list by remember(client, target) { mutableStateOf<List<LocalProviderGrant>?>(null) }
    LaunchedEffect(grants.value) { grants.value?.let { list = it } }
    // While anything runs, the table follows it.
    val working = (jobs.value?.running ?: 0) + (jobs.value?.queued ?: 0) > 0
    LaunchedEffect(working, jobs.value) { if (working) { kotlinx.coroutines.delay(4_000); jobs.reload() } }
    val summary = jobs.value?.let { j ->
        when {
            j.running > 0 -> "${j.running} running, ${j.queued} waiting. Nothing it reads leaves your server."
            j.queued > 0 -> "${j.queued} waiting to run. Nothing it reads leaves your server."
            else -> "Recaps and X-Ray from your server's own AI model. Nothing it reads leaves your server."
        }
    } ?: "Recaps and X-Ray from your server's own AI model. Nothing it reads leaves your server."
    PageHeader("AI and X-Ray", summary) {
        WpButton("Refresh", { models.reload(); grants.reload(); jobs.reload(); runtime.reload() }, kind = ButtonKind.SECONDARY, icon = WpIcons.refreshCw)
    }
    // Readers' own keys come first: on a fresh server they're how readers get answers at all (#207).
    OpenCodeReaders(client, model.platform::openUrl)
    Spacer(Modifier.height(36.dp))
    // Agent programs run only in containers, so their engine comes first: one calm status block.
    AgentContainers(runtime, client)
    Spacer(Modifier.height(36.dp))
    ClaudeReaders(client)
    Spacer(Modifier.height(36.dp))
    CodexOperator(client)
    Spacer(Modifier.height(36.dp))
    JobsTable(jobs, actions, client)
    Spacer(Modifier.height(36.dp))
    PrepareBooks(model, onStarted = jobs.reload)
    Spacer(Modifier.height(36.dp))
    SectionLabel("Local model access")
    val available = models.value.orEmpty()
    if (available.isNotEmpty()) {
        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (item in available) WpChip(item.label + if (item.status == "offline") " · Offline" else "",
                item.id == target, { if (actions.busy == null) selection = item.id })
        }
        Spacer(Modifier.height(14.dp))
    }
    val shown = list
    if (shown == null) { Pending(grants.problem, grants.reload); return }
    TableHead("Reader" to 2f, "May use the model" to 1.3f, "May schedule work" to 1.3f)
    if (shown.isEmpty()) TableRow { WpText("Available after the local model is configured and a reader signs in.", 15f, c.text3) }
    shown.forEach { grant ->
        fun change(update: LocalProviderGrantUpdate) = actions.run(grant.id) {
            val updated = client.changeProviderGrant(grant.id, update, target)
            list = list?.map { if (it.id == updated.id) updated else it }
        }
        TableRow {
            WpText(grant.name, 15f, c.text1, Modifier.weight(2f), weight = FontWeight.SemiBold, maxLines = 1)
            Box(Modifier.weight(1.3f)) {
                Toggle(grant.allowed, "Model access for ${grant.name}", actions.busy == null) { change(LocalProviderGrantUpdate(allowed = it)) }
            }
            Box(Modifier.weight(1.3f)) {
                if (grant.allowed) Toggle(grant.canSchedule, "Scheduling for ${grant.name}", actions.busy == null) {
                    change(LocalProviderGrantUpdate(allowed = true, canSchedule = it))
                } else WpText("Needs model access", 14f, c.text4)
            }
        }
    }
    Note(actions.message)
    WpText("Scheduled work runs while the reader is away, such as preparing recaps for a whole book.", 13f, c.text3, Modifier.padding(top = 14.dp))
}

/** The container engine and the agent programs, read-only (#178). */
@Composable
private fun AgentContainers(status: Live<AgentRuntimeStatus>, client: WordPerchClient) {
    val c = wp.colors
    val actions = rememberActions()
    SectionLabel("Agent programs")
    val value = status.value
    if (value == null) { Pending(status.problem, status.reload); return }
    SettingLine("Containers", containerEngine(value))
    value.warning?.let { WpText(it, 14f, c.text2, Modifier.padding(start = 4.dp, top = 12.dp, bottom = 12.dp), lineHeight = 20f / 14f) }
    for (harness in value.harnesses) SettingLine(harness.label, harnessState(harness))
    if (value.engine != null) SettingLine("Updates", updateSchedule(value))
    // Each program's image and the one kept from its last update, which the owner can go back to (#177).
    for (harness in value.harnesses) {
        harness.image?.let { ImageLine("${harness.label} image", imageLine(it)) }
        harness.previous?.let { previous ->
            ImageLine("Kept for rollback", imageLine(previous)) {
                WpButton("Roll back", {
                    actions.run(harness.id, rolledBackNote(harness.label, previous)) {
                        client.rollBackAgentImage(harness.id)
                        status.reload()
                    }
                }, kind = ButtonKind.SECONDARY, enabled = actions.busy == null && previous.verified, compact = true)
            }
        }
    }
    Note(actions.message)
    for (harness in value.harnesses) harnessCheckNote(harness)?.let {
        WpText(it, 14f, c.text2, Modifier.padding(start = 4.dp, top = 12.dp), lineHeight = 20f / 14f)
    }
    containersNote(value)?.let { WpText(it, 13f, c.text3, Modifier.padding(top = 14.dp, start = 4.dp), lineHeight = 18f / 13f) }
    RecentRuns(value.harnesses)
    EgressProxies(value.egress)
}

/** The newest runs across agent programs (#175): what each was for, when, and how it ended. Never whose it was. */
@Composable
private fun RecentRuns(harnesses: List<HarnessReadiness>) {
    val runs = recentRuns(harnesses)
    if (runs.isEmpty()) return
    val c = wp.colors
    Spacer(Modifier.height(18.dp))
    // On a phone the start time sits under the run, so nothing is cut short.
    val phone = wp.isPhone
    if (phone) TableHead("Recent runs" to 1.3f, "Result" to 1f) else TableHead("Recent runs" to 1.6f, "Started" to 1f, "Result" to 1.8f)
    for ((label, run) in runs) TableRow {
        val result = if (run.outcome == "failed" || run.outcome == "refused") c.text1 else c.text2
        if (phone) {
            androidx.compose.foundation.layout.Column(Modifier.weight(1.3f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(runKind(label, run.kind), 15f, c.text1, maxLines = 1)
                WpText(startedAgo(run.startedAt), 13f, c.text3, maxLines = 1)
            }
            WpText(runResult(run), 15f, result, Modifier.weight(1f), maxLines = 3)
        } else {
            WpText(runKind(label, run.kind), 15f, c.text1, Modifier.weight(1.6f), maxLines = 1)
            WpText(startedAgo(run.startedAt), 15f, c.text2, Modifier.weight(1f), maxLines = 1)
            WpText(runResult(run), 15f, result, Modifier.weight(1.8f), maxLines = 2)
        }
    }
}

/** The newest runs across every program, at most [limit], each with its program's label. */
internal fun recentRuns(harnesses: List<HarnessReadiness>, limit: Int = 6): List<Pair<String, AgentRun>> =
    harnesses.flatMap { h -> h.runs.map { h.label to it } }.sortedByDescending { it.second.startedAt }.take(limit)

/** "Claude · Explain", "Claude · Sign-in check", … */
internal fun runKind(label: String, kind: String): String = "$label · " + when (kind) {
    "status" -> "Sign-in check"
    "sign_in" -> "Sign-in"
    "sign_out" -> "Sign-out"
    "explain" -> "Explain"
    "credentials" -> "Sign-in refresh"
    else -> "Start"
}

/** "Finished in 4 s", "Running", "Stopped", "Failed: …" or "Refused: …". A refreshed sign-in is "Saved". */
internal fun runResult(run: AgentRun): String {
    val reason = run.reason?.trimEnd('.')
    if (run.kind == "credentials" && run.outcome == "completed") return "Saved"
    return when (run.outcome) {
        "discarded" -> "Not needed: a newer sign-in was saved"
        "running" -> "Running"
        "completed" -> "Finished" + (run.seconds?.takeIf { it >= 1 }?.let { " in $it s" } ?: "")
        "stopped" -> "Stopped"
        "refused" -> "Refused" + (reason?.let { ": $it" } ?: "")
        else -> "Failed" + (reason?.let { ": $it" } ?: "")
    }
}

/**
 * Each agent program's network proxy (#176): whether it runs and what it let through or refused, then the most
 * recent refusals. The proxy never sees what a request carries, so neither does this.
 */
@Composable
private fun EgressProxies(proxies: List<EgressProxyStatus>) {
    if (proxies.isEmpty()) return
    val c = wp.colors
    Spacer(Modifier.height(28.dp))
    SectionLabel("Network access")
    for (proxy in proxies) SettingLine("${proxy.label} proxy", egressState(proxy))
    for (proxy in proxies) egressNote(proxy)?.let {
        WpText(it, 14f, c.text2, Modifier.padding(start = 4.dp, top = 12.dp), lineHeight = 20f / 14f)
    }
    val refusals = recentRefusals(proxies)
    if (refusals.isEmpty()) return
    Spacer(Modifier.height(18.dp))
    TableHead("Refused" to 2f, "For" to 1f, "Why" to 1.6f)
    for ((label, refusal) in refusals) TableRow {
        WpText(refusalTarget(refusal), 15f, c.text1, Modifier.weight(2f), maxLines = 1)
        WpText(label, 15f, c.text2, Modifier.weight(1f), maxLines = 1)
        WpText(refusalReason(refusal.reason), 15f, c.text2, Modifier.weight(1.6f), maxLines = 2)
    }
    WpText("Agent programs reach only the sites their provider declared, through this proxy. It logs where each request went, never what it carried.",
        13f, c.text3, Modifier.padding(top = 14.dp, start = 4.dp), lineHeight = 18f / 13f)
}

/** "Running · 12 allowed, 2 refused", "Starts when first needed", "Restarting" or "Not running". */
internal fun egressState(proxy: EgressProxyStatus): String = when (proxy.state) {
    "running" -> "Running · ${proxy.admitted} allowed, ${proxy.refused} refused"
    "stopped" -> "Starts when first needed"
    "restarting" -> "Restarting"
    else -> "Not running"
}

/** One sentence when the server had to restart a proxy, or couldn't start it. */
internal fun egressNote(proxy: EgressProxyStatus): String? {
    val problem = proxy.problem?.trimEnd('.')
    return when {
        proxy.state == "failed" -> "The ${proxy.label} proxy isn’t running, so ${proxy.label} can’t reach the internet. " +
            (problem?.let { "$it. " } ?: "") + "Your server keeps trying."
        proxy.restarts > 0 -> "Your server restarted the ${proxy.label} proxy " +
            (if (proxy.restarts == 1) "once" else "${proxy.restarts} times") + (problem?.let { ". Last time: ${it.replaceFirstChar(Char::lowercase)}." } ?: ".")
        else -> null
    }
}

/** The newest refusals across every proxy, at most [limit], each with its program's label. */
internal fun recentRefusals(proxies: List<EgressProxyStatus>, limit: Int = 6): List<Pair<String, EgressRefusal>> =
    proxies.flatMap { proxy -> proxy.refusals.map { proxy.label to it } }
        .sortedByDescending { it.second.at.orEmpty() }
        .take(limit)

internal fun refusalTarget(refusal: EgressRefusal): String =
    (refusal.host ?: "Unknown site") + (refusal.port?.takeIf { it != "443" }?.let { ":$it" } ?: "")

/** The proxy's reason, in words. */
internal fun refusalReason(reason: String?): String = when (reason) {
    "not-allowed" -> "Not a site this program may use"
    "port", "not-connect" -> "Not a secure connection"
    "private-address" -> "Points into your own network"
    "not-a-name", "bad-target" -> "Not a site name"
    "dns" -> "The site couldn’t be found"
    "dial" -> "The site didn’t answer"
    null -> "Refused"
    else -> "Refused: ${reason.replace('-', ' ')}"
}

/** An image's line, with an optional action at its end. On a phone the details sit under the label, whole. */
@Composable
private fun ImageLine(label: String, value: String, action: (@Composable () -> Unit)? = null) {
    val c = wp.colors
    val rule = c.hairline
    val line = Modifier.fillMaxWidth().heightIn(min = 48.dp)
        .drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 4.dp, vertical = 8.dp)
    if (wp.isPhone) {
        androidx.compose.foundation.layout.Column(line, verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                WpText(label, 15f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
                action?.invoke()
            }
            WpText(value, 14f, c.text3, lineHeight = 20f / 14f)
        }
        return
    }
    Row(line, horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
        WpText(label, 15f, c.text1, weight = FontWeight.Medium)
        WpText(value, 15f, c.text3, Modifier.weight(1f), maxLines = 2, align = androidx.compose.ui.text.style.TextAlign.End)
        action?.invoke()
    }
}

/**
 * "2.3.0 · recipe r2 · sha256:1a2b3c4d5e6f": the version and recipe an image was built from and the start of its
 * content digest, or that it no longer matches its record.
 */
internal fun imageLine(image: AgentImage): String {
    val digest = "sha256:" + image.digest.removePrefix("sha256:").take(12)
    if (!image.verified) return "Doesn’t match what it was built from · $digest"
    return listOfNotNull(image.version, image.revision?.let { "recipe $it" }, digest).joinToString(" · ")
}

/** What a rollback did, in one sentence. */
internal fun rolledBackNote(label: String, image: AgentImage): String =
    "$label is back on " + (image.version?.let { v -> v + (image.revision?.let { " (recipe $it)" } ?: "") } ?: "its previous image") +
        ". The image it ran is kept, so you can switch back."

/**
 * "Podman (rootless)", "Docker (rootful)", "Docker Desktop (virtual machine)", "Podman (virtual machine)" or
 * "Not available". An engine in the user's own virtual machine is never called rootful: its root is not this
 * computer's (#179).
 */
internal fun containerEngine(status: AgentRuntimeStatus): String = status.engine?.let {
    when {
        it.virtualMachine -> (if (it.kind == "podman") "Podman" else "Docker Desktop") + " (virtual machine)"
        else -> (if (it.kind == "podman") "Podman" else "Docker") + if (it.rootless) " (rootless)" else " (rootful)"
    }
} ?: "Not available"

internal fun harnessState(harness: HarnessReadiness): String = when (harness.state) {
    "ready" -> "Ready"
    "update_available" -> "Update available"
    "not_installed" -> "Not installed"
    else -> "Needs Docker or Podman"
}

/** How agent programs are kept up to date (#154). */
internal fun updateSchedule(status: AgentRuntimeStatus): String =
    if (status.updates == "manual") "When you ask" else "Daily, while not in use"

/** One sentence when the last update check of [harness] failed or is waiting; the working version stays in place. */
internal fun harnessCheckNote(harness: HarnessReadiness): String? {
    val check = harness.lastCheck ?: return null
    return when (check.outcome) {
        "failed" -> "The last ${harness.label} update didn’t go through, so the current version stays in place." +
            (check.reasons.firstOrNull()?.let { " ${it.trimEnd('.')}." } ?: "")
        "waiting_for_idle" -> "A ${harness.label} update is waiting until no one is using it."
        else -> null
    }
}

/** One sentence when no agent program can run, so the owner knows what still works. */
internal fun containersNote(status: AgentRuntimeStatus): String? = when {
    status.harnesses.any { it.state == "ready" || it.state == "update_available" } -> null
    status.engine == null -> listOfNotNull(
        status.unavailable?.takeIf { it != "Needs Docker or Podman on your server" }?.let { "$it." },
        "Tasks that use tools need Docker or Podman on your server. Everything else still works.",
    ).joinToString(" ")
    else -> "No agent program is installed yet, so tasks that use tools can’t run. Everything else still works."
}

/** Why a job stopped, in words. */
internal fun jobReason(reason: String?): String = when (reason) {
    null -> "Stopped"
    "source_changed_reselect" -> "The book's file changed. Choose it again."
    "provider_not_found", "provider_unavailable" -> "The AI model isn't available"
    "provider_grant_required" -> "This reader may no longer use the model"
    "empty_edition" -> "The book has no text to read"
    "library_unavailable", "reader_unavailable" -> "Couldn't reach Kavita"
    "download_denied" -> "Kavita doesn't allow this reader to download it"
    else -> "Stopped: ${reason.replace('_', ' ')}"
}

/** Why the server's own model can't take work, in one sentence. */
internal fun localModelProblem(reason: String?): String = when (reason) {
    null -> "Your server's AI model isn't ready."
    "local_provider_unreachable" -> "Ollama isn't answering on your server. Start it, then refresh."
    "local_provider_model_missing" -> "Ollama is running, but it doesn't have the pinned model."
    else -> "Your server's AI model isn't ready: ${jobReason(reason).lowercase()}"
}

/** A job's progress, in words, for the table. */
internal fun jobProgress(state: String, done: Int, total: Int, reason: String?): String = when (state) {
    "queued" -> "Waiting"
    "running" -> if (total > 0) "${(done * 100 / total).coerceIn(0, 99)}%" else "Starting"
    "succeeded" -> "Done"
    "partial" -> "Part done: $done of $total chapters"
    "cancelled" -> "Cancelled"
    else -> jobReason(reason)
}

private val recipes = mapOf("chapter_summary" to "Recaps")

@OptIn(kotlin.time.ExperimentalTime::class)
private fun nowSeconds(): Long = kotlin.time.Clock.System.now().epochSeconds

internal fun startedAgo(at: Long, now: Long = nowSeconds()): String {
    val s = (now - at).coerceAtLeast(0)
    return when {
        s < 60 -> "Just now"
        s < 120 -> "1 minute ago"
        s < 3600 -> "${s / 60} minutes ago"
        s < 7200 -> "1 hour ago"
        s < 86_400 -> "${s / 3600} hours ago"
        s < 2 * 86_400 -> "Yesterday"
        else -> "${s / 86_400} days ago"
    }
}

/** Every reader's jobs, newest work first, each with the one thing that can be done to it. */
@Composable
private fun JobsTable(jobs: Live<wordperch.client.AdminJobs>, actions: Actions, client: WordPerchClient) {
    val c = wp.colors
    SectionLabel("Jobs")
    val value = jobs.value
    if (value == null) { Pending(jobs.problem, jobs.reload); return }
    if (value.jobs.isNotEmpty()) TableHead("Job" to 2.4f, "For" to 1f, "Progress" to 1.6f, "Started" to 1f, "" to 0.8f)
    if (value.jobs.isEmpty()) TableRow { WpText("No jobs yet. Choose books below to prepare their recaps.", 15f, c.text3) }
    value.jobs.forEach { job ->
        TableRow {
            WpText("${recipes[job.recipe] ?: "Prepare"} for ${job.title}", 15f, c.text1, Modifier.weight(2.4f), weight = FontWeight.SemiBold, maxLines = 2)
            WpText(if (job.visibility == "shared") "All readers" else job.reader, 14f, c.text2, Modifier.weight(1f), maxLines = 1)
            WpText(jobProgress(job.state, job.completedStages, job.totalStages, job.reason), 14f,
                if (job.state in setOf("failed", "blocked")) c.text1 else c.text2, Modifier.weight(1.6f), maxLines = 2)
            WpText(if (job.state == "queued") "Queued" else startedAgo(job.createdAt), 14f, c.text3, Modifier.weight(1f), maxLines = 1)
            Box(Modifier.weight(0.8f)) {
                when (job.state) {
                    "queued", "running" -> WpButton(if (actions.busy == job.id) "Cancelling…" else "Cancel", {
                        actions.run(job.id) { try { client.adminJobAction(job.id, retry = false) } finally { jobs.reload() } }
                    }, kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
                    "failed", "blocked", "partial", "cancelled" -> WpButton(if (actions.busy == job.id) "Retrying…" else "Retry", {
                        actions.run(job.id) { try { client.adminJobAction(job.id, retry = true) } finally { jobs.reload() } }
                    }, kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
                }
            }
        }
    }
    Note(actions.message)
}

private val runTimes = listOf("01:00", "03:00", "05:00")
private val weekDays = listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")

/**
 * Choose books, across as many pages as the library has, and prepare their recaps now or on a
 * schedule. The server runs this as the signed-in reader, within what the owner allowed them.
 */
@Composable
private fun PrepareBooks(model: AppModel, onStarted: () -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    SectionLabel("Prepare books")
    if (model.session !is Session.Reader) {
        WpText("Sign in to read on this browser to choose books. Jobs run as the reader who asks, within what you allow below.", 15f, c.text3)
        return
    }
    val status = rememberLive(client) { client.localProviderStatus() }
    val allowed = status.value
    if (allowed == null) { Pending(status.problem, status.reload); return }
    if (!allowed.enabled || !allowed.ready) {
        WpText(localModelProblem(allowed.reason), 15f, c.text3)
        return
    }
    val query = rememberTextFieldState()
    var books by remember { mutableStateOf<List<wordperch.client.ShelfBook>>(emptyList()) }
    var cursor by remember { mutableStateOf<String?>(null) }
    var total by remember { mutableStateOf<Int?>(null) }
    var loading by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val chosen = remember { mutableStateOf(mapOf<String, String>()) }
    var mode by remember { mutableStateOf("now") }
    var time by remember { mutableStateOf(runTimes[1]) }
    var day by remember { mutableIntStateOf(7) }
    val actions = rememberActions()
    val scope = rememberCoroutineScope()
    fun load(more: Boolean) {
        if (loading) return
        loading = true
        scope.launch {
            try {
                val page = client.shelf(cursor = if (more) cursor else null, query = query.text.toString().trim(), sort = "title")
                books = if (more) books + page.books else page.books
                cursor = page.nextCursor
                total = page.total
                problem = null
            } catch (e: CancellationException) { throw e } catch (e: Throwable) { problem = adminProblem(e) }
            loading = false
        }
    }
    LaunchedEffect(Unit) { load(false) }
    Panel {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            WpField(query, "Find a book", Modifier.weight(1f), onDone = { load(false) }, height = 44.dp, radius = 10.dp, textSize = 15f)
            WpButton("Search", { load(false) }, kind = ButtonKind.SECONDARY, compact = true)
        }
        problem?.let { WpText(it, 14f, c.text2) }
        Column {
            books.forEach { book ->
                val on = book.id in chosen.value
                val i = rememberInteraction()
                Row(Modifier.fillMaxWidth().heightIn(min = 44.dp)
                    .semantics(mergeDescendants = true) { toggleableState = androidx.compose.ui.state.ToggleableState(on) }
                    .wpTap(i, { chosen.value = if (on) chosen.value - book.id else chosen.value + (book.id to book.title) }, role = Role.Checkbox)
                    .padding(horizontal = 4.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(20.dp).clip(RoundedCornerShape(5.dp)).background(if (on) c.primary else c.control), contentAlignment = Alignment.Center) {
                        if (on) WpIconView(WpIcons.check, 14f, c.textOnPrimary)
                    }
                    WpText(book.title, 15f, c.text1, Modifier.weight(1f), maxLines = 1)
                    book.author?.let { WpText(it, 14f, c.text3, maxLines = 1) }
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            WpText(total?.let { "Showing ${books.size} of $it" } ?: if (loading) "Loading…" else "", 13f, c.text3, Modifier.weight(1f))
            if (cursor != null) WpButton(if (loading) "Loading…" else "Show more", { load(true) }, kind = ButtonKind.SECONDARY, compact = true, enabled = !loading)
        }
    }
    Spacer(Modifier.height(18.dp))
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        WpChip("Run now", mode == "now", { mode = "now" })
        if (allowed.canSchedule) {
            WpChip("Every night", mode == "daily", { mode = "daily" })
            WpChip("Every week", mode == "weekly", { mode = "weekly" })
        }
    }
    if (!allowed.canSchedule) WpText("To run on a schedule, allow scheduling for yourself under Local model access.", 13f, c.text3, Modifier.padding(top = 8.dp))
    if (mode != "now") {
        Row(Modifier.padding(top = 12.dp).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            runTimes.forEach { t -> WpChip("At ${t.trimStart('0')}", time == t, { time = t }) }
        }
        if (mode == "weekly") Row(Modifier.padding(top = 8.dp).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            weekDays.forEachIndexed { n, d -> WpChip(d, day == n + 1, { day = n + 1 }) }
        }
    }
    val count = chosen.value.size
    val label = when {
        count == 0 -> "Choose books to prepare"
        mode == "now" -> "Prepare $count ${if (count == 1) "book" else "books"}"
        else -> "Schedule $count ${if (count == 1) "book" else "books"}"
    }
    Row(Modifier.padding(top = 18.dp), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        WpButton(if (actions.busy == "prepare") "Starting…" else label, {
            val items = chosen.value.keys.map { wordperch.client.MetadataSelection(it) }
            actions.run("prepare", if (mode == "now") "Started. Each book's progress shows under Jobs." else "Scheduled. It runs at ${time.trimStart('0')}, your time.") {
                if (mode == "now") client.startMetadataBatch(wordperch.client.MetadataBatchInput(operationUuid(), items, "chapter_summary", "en", "private", true))
                else client.scheduleMetadata(wordperch.client.MetadataScheduleInput(items, mode, time, day.takeIf { mode == "weekly" },
                    model.platform.zoneId(), "chapter_summary", "en", "private", true))
                chosen.value = emptyMap()
                onStarted()
            }
        }, enabled = count > 0 && actions.busy == null)
        if (count > 0) WpButton("Clear", { chosen.value = emptyMap() }, kind = ButtonKind.SECONDARY, compact = true)
    }
    Note(actions.message)
    WpText("Choosing books sends their text to your server's own model. Nothing leaves your server.", 13f, c.text3, Modifier.padding(top = 10.dp))
    Schedules(client)
}

@Composable
private fun Schedules(client: WordPerchClient) {
    val c = wp.colors
    val schedules = rememberLive(client) { client.metadataSchedules() }
    val actions = rememberActions()
    val list = schedules.value ?: return
    if (list.isEmpty()) return
    Spacer(Modifier.height(28.dp))
    SectionLabel("Your schedules")
    TableHead("When" to 1.6f, "Books" to 1f, "Next run" to 1.4f, "" to 1.4f)
    list.forEach { s ->
        TableRow {
            val whenText = (if (s.rule == "weekly") "Every ${weekDays.getOrNull((s.dayOfWeek ?: 1) - 1) ?: ""}" else "Every night") + " at ${s.localTime.trimStart('0')}"
            WpText(whenText, 15f, c.text1, Modifier.weight(1.6f), weight = FontWeight.SemiBold, maxLines = 1)
            WpText("${s.items.size}", 14f, c.text2, Modifier.weight(1f))
            WpText(if (s.paused) "Paused" else s.nextRunLocal?.replace('T', ' ')?.take(16) ?: "—", 14f, c.text2, Modifier.weight(1.4f), maxLines = 1)
            Row(Modifier.weight(1.4f), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                WpButton(if (s.paused) "Resume" else "Pause", {
                    actions.run(s.id) { try { client.pauseMetadataSchedule(s, !s.paused) } finally { schedules.reload() } }
                }, kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
                WpButton("Delete", {
                    actions.run(s.id) { try { client.deleteMetadataSchedule(s.id) } finally { schedules.reload() } }
                }, kind = ButtonKind.SECONDARY, compact = true, enabled = actions.busy == null)
            }
        }
    }
    Note(actions.message)
}


/* Plugins. */

private val pluginStatus = mapOf(
    "ACTIVE" to "Running", "AWAITING_APPROVAL" to "Waiting for your approval", "NEEDS_SETTINGS" to "Needs settings",
    "DISABLED" to "Off", "FAILED" to "Could not start", "INVALID" to "Not a valid plugin",
)

/** What each permission lets a plugin do, in words an owner can judge. */
private fun describe(permission: String): String = when {
    permission == "library:read" -> "Read book titles, authors and details in your library"
    permission == "storage" -> "Keep its own data on your server"
    permission == "text:read" -> "Read passages of books, only as far as each reader has read"
    permission.startsWith("network:") -> "Send requests to ${permission.removePrefix("network:")}"
    else -> permission
}

@Composable
private fun PluginsPage(model: AppModel, overview: Live<AdminOverview>) {
    val c = wp.colors
    val client = model.client ?: return
    val plugins = rememberLive(client) { client.adminPlugins() }
    val actions = rememberActions()
    var open by remember { mutableStateOf<String?>(null) }
    var removing by remember { mutableStateOf<String?>(null) }
    fun act(key: String, done: String? = null, block: suspend () -> Unit) = actions.run(key, done) {
        try { block() } finally { plugins.reload(); overview.reload() }
    }
    val pick = AdminHooks.pickFile
    PageHeader("Plugins", "Plugins add features to your readers' apps. Each asks for what it needs and runs once you allow it. " +
        "One from a registry reaches only the readers who turn it on.") {
        if (pick != null) WpButton(if (actions.busy == "install") "Installing…" else "Install a plugin", {
            act("install", "Installed. Review what it asks for, then allow it.") {
                val jar = pick(".jar,application/java-archive") ?: return@act
                client.installPlugin(jar)
            }
        }, kind = ButtonKind.SECONDARY, icon = WpIcons.plus, enabled = actions.busy == null)
    }
    val list = plugins.value
    if (list == null) { Pending(plugins.problem, plugins.reload); return }
    Note(actions.message)
    Column(Modifier.fillMaxWidth().padding(top = if (actions.message != null) 14.dp else 0.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (list.isEmpty()) Panel { WpText("No plugins installed. When you add one, you can review its permissions and choose where it appears here.", 15f, c.text2) }
        list.forEach { plugin ->
            PluginCard(plugin, open == plugin.id, removing == plugin.id, actions.busy != null,
                toggleOpen = { open = if (open == plugin.id) null else plugin.id },
                approve = { act(plugin.id, "${plugin.name} is allowed and on.") { client.approvePlugin(plugin) } },
                setOn = { on -> act(plugin.id) { client.setPluginEnabled(plugin.id, on) } },
                save = { values -> act(plugin.id, "Settings saved.") { client.configurePlugin(plugin.id, values) } },
                remove = { if (removing != plugin.id) removing = plugin.id else { removing = null; act(plugin.id, "${plugin.name} removed.") { client.removePlugin(plugin.id) } } },
                removeAll = { removing = null; act(plugin.id, "${plugin.name} and its data removed.") { client.removePlugin(plugin.id, deleteData = true) } },
                keep = { removing = null },
            )
        }
    }
    WpText("Plugins start and stop while your server runs. Removing one keeps what it stored and who turned it on, unless you delete that too.",
        13f, c.text3, Modifier.padding(top = 16.dp))
    PluginRegistries(model) { plugins.reload(); overview.reload() }
}

/**
 * Registries the owner trusts (#95): each is a static index at an https address, and the public keys whose signatures
 * WordPerch accepts for its packages. Browsing one shows each package's publisher, signature, fit and permissions;
 * installing approves exactly those permissions.
 */
@Composable
private fun PluginRegistries(model: AppModel, changed: () -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    val registries = rememberLive(client) { client.pluginRegistries() }
    val actions = rememberActions()
    var open by remember { mutableStateOf<String?>(null) }
    var adding by remember { mutableStateOf(false) }
    val label = rememberTextFieldState()
    val url = rememberTextFieldState()
    val key = rememberTextFieldState()
    SectionLabel("Registries", Modifier.padding(top = 32.dp))
    WpText("Add a registry to browse plugins its publishers signed. WordPerch installs only packages signed by a key you add here, and checks each download against its signature.",
        14f, c.text2, Modifier.padding(bottom = 12.dp), lineHeight = 20f / 14f)
    val list = registries.value
    if (list == null) { Pending(registries.problem, registries.reload); return }
    Note(actions.message)
    Column(Modifier.fillMaxWidth().padding(top = if (actions.message != null) 14.dp else 0.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        for (registry in list.registries) RegistryCard(model, registry, open == registry.id, actions.busy != null,
            toggle = { open = if (open == registry.id) null else registry.id },
            remove = { actions.run("remove-${registry.id}", "${registry.label} removed. Plugins installed from it keep running.") {
                try { client.removePluginRegistry(registry.id) } finally { registries.reload() }
            } },
            installed = changed,
        )
        if (adding) Panel {
            WpField(label, "Name, such as Community plugins", Modifier.fillMaxWidth(), icon = null)
            WpField(url, "Index address, https://…/index.json", Modifier.fillMaxWidth(), icon = null)
            WpField(key, "Publisher's public key (ed25519, base64)", Modifier.fillMaxWidth(), icon = null)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpButton("Cancel", { adding = false }, kind = ButtonKind.SECONDARY, compact = true)
                WpButton(if (actions.busy == "add") "Adding…" else "Add registry", {
                    actions.run("add", "Registry added. Browse it to see what it offers.") {
                        client.addPluginRegistry(label.text.toString(), url.text.toString(), listOf(key.text.toString().trim()))
                        adding = false
                        for (field in listOf(label, url, key)) field.edit { replace(0, length, "") }
                        registries.reload()
                    }
                }, compact = true, enabled = actions.busy == null)
            }
        } else WpButton("Add a registry", { adding = true }, kind = ButtonKind.SECONDARY, icon = WpIcons.plus, compact = true)
    }
}

@Composable
private fun RegistryCard(model: AppModel, registry: PluginRegistry, open: Boolean, busy: Boolean, toggle: () -> Unit, remove: () -> Unit, installed: () -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(c.fill2).padding(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(registry.label, 17f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText(registry.url, 13f, c.text3, maxLines = 1)
                WpText(registry.keys.joinToString(prefix = if (registry.keys.size == 1) "Trusted key " else "Trusted keys ") { it.id }, 13f, c.text3, maxLines = 1)
            }
            WpButton(if (open) "Close" else "Browse", toggle, kind = ButtonKind.SECONDARY, compact = true)
            val i = rememberInteraction()
            Box(Modifier.size(36.dp).clip(CircleShape).semantics { contentDescription = "Remove ${registry.label}" }.wpTap(i, remove, enabled = !busy)
                .background(c.control), contentAlignment = Alignment.Center) { WpIconView(WpIcons.trash2, 16f, c.text1) }
        }
        if (open) {
            val listing = rememberLive(client, registry.id) { client.pluginRegistryListing(registry.id) }
            val actions = rememberActions()
            val entries = listing.value
            if (entries == null) Pending(listing.problem, listing.reload)
            else {
                Note(actions.message)
                if (entries.plugins.isEmpty()) WpText("This registry lists no plugins yet.", 14f, c.text3)
                entries.plugins.forEach { entry ->
                    RegistryEntryRow(entry, actions.busy != null) {
                        actions.run(entry.id, "${entry.name} ${entry.version} is installed and allowed. Readers can turn it on in Settings.") {
                            try { client.installFromRegistry(registry.id, entry) } finally { listing.reload(); installed() }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun RegistryEntryRow(entry: PluginRegistryEntry, busy: Boolean, install: () -> Unit) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(c.control).padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(entry.name, 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText("Version ${entry.version}" + (entry.installed?.takeIf { it != entry.version }?.let { " (you have $it)" } ?: "") +
                    ". From ${entry.publisher}" + (entry.signedBy?.let { ", signed with key $it" } ?: "") + ".", 13f, c.text3, maxLines = 4,
                    lineHeight = 18f / 13f)
            }
            when (entry.action) {
                "install" -> WpButton("Allow and install", install, compact = true, enabled = !busy)
                "update" -> WpButton(if (entry.newPermissions.isEmpty()) "Update" else "Allow and update", install, compact = true, enabled = !busy)
                "installed" -> WpText("Installed", 14f, c.text2)
                else -> Unit
            }
        }
        if (entry.description.isNotBlank()) WpText(entry.description, 14f, c.text2, lineHeight = 20f / 14f)
        entry.problem?.let { WpText(it, 14f, c.error, lineHeight = 20f / 14f) }
        if (entry.permissions.isEmpty()) WpText("It asks for no access to your library, network or storage.", 14f, c.text3)
        else entry.permissions.forEach { p ->
            val new = p in entry.newPermissions
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                WpIconView(if (new) WpIcons.circleAlert else WpIcons.check, 14f, if (new) c.text1 else c.text3)
                WpText(describe(p) + if (new) " (new in this version)" else "", 14f, if (new) c.text1 else c.text2,
                    weight = if (new) FontWeight.SemiBold else FontWeight.Normal)
            }
        }
    }
}

@Composable
private fun PluginCard(
    plugin: AdminPlugin, open: Boolean, removing: Boolean, busy: Boolean,
    toggleOpen: () -> Unit, approve: () -> Unit, setOn: (Boolean) -> Unit, save: (Map<String, String>) -> Unit, remove: () -> Unit,
    removeAll: () -> Unit, keep: () -> Unit,
) {
    val c = wp.colors
    val waiting = plugin.status == "AWAITING_APPROVAL"
    val on = plugin.status != "DISABLED"
    val runnable = plugin.status != "INVALID" && !waiting
    val broken = plugin.status == "FAILED" || plugin.status == "INVALID"
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(c.fill2).padding(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(42.dp).clip(RoundedCornerShape(10.dp)).background(c.control), contentAlignment = Alignment.Center) {
                WpIconView(WpIcons.puzzle, 20f, c.text1)
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    WpText(plugin.name, 17f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                    WpText(listOf(plugin.version, plugin.author).filter { it.isNotBlank() }.joinToString(", "), 13f, c.text3, maxLines = 1)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Dot(when { broken -> c.error; plugin.status == "ACTIVE" -> c.text1; else -> c.text3 })
                    WpText((pluginStatus[plugin.status] ?: plugin.status) + (plugin.problem?.let { ": $it" } ?: "") + ".", 14f, if (broken) c.error else c.text3, maxLines = 2)
                }
            }
            if (waiting) {
                WpButton("Deny", remove, kind = ButtonKind.SECONDARY, compact = true, enabled = !busy)
                WpButton("Allow and turn on", approve, compact = true, enabled = !busy)
            } else {
                WpButton(if (open) "Close" else if (plugin.settings.isNotEmpty()) "Settings" else "Details", toggleOpen, kind = ButtonKind.SECONDARY, compact = true)
                if (runnable) WpButton(if (on) "Turn off" else "Turn on", { setOn(!on) }, kind = ButtonKind.SECONDARY, compact = true, enabled = !busy)
                val i = rememberInteraction()
                Box(Modifier.size(36.dp).clip(CircleShape).semantics { contentDescription = "Remove ${plugin.name}" }.wpTap(i, remove, enabled = !busy)
                    .background(c.control), contentAlignment = Alignment.Center) { WpIconView(WpIcons.trash2, 16f, c.text1) }
            }
        }
        if (waiting || open) {
            Column(Modifier.padding(start = 56.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (plugin.description.isNotBlank()) WpText(plugin.description, 14f, c.text2, lineHeight = 20f / 14f)
                if (plugin.permissions.isNotEmpty()) {
                    WpText(if (waiting) "It asks to" else "It may", 13f, c.text2, weight = FontWeight.SemiBold)
                    plugin.permissions.forEach { p ->
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                            WpIconView(if (waiting) WpIcons.circleAlert else WpIcons.check, 14f, c.text3)
                            WpText(describe(p), 14f, c.text2)
                        }
                    }
                } else WpText("It asks for no access to your library, network or storage.", 14f, c.text3)
                if (open && plugin.settings.isNotEmpty()) PluginSettings(plugin, busy, save)
            }
        }
        if (removing) {
            Row(Modifier.fillMaxWidth().padding(start = 56.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpText(if (waiting) "Deny ${plugin.name}? It is removed from your server."
                    else "Remove ${plugin.name}? What it stored, and readers' choice to use it, stay for a reinstall unless you delete them too.",
                    14f, c.text1, Modifier.weight(1f))
                WpButton("Keep it", keep, kind = ButtonKind.SECONDARY, compact = true)
                if (!waiting) WpButton("Remove and delete data", removeAll, kind = ButtonKind.SECONDARY, compact = true, enabled = !busy)
                WpButton(if (waiting) "Deny and remove" else "Remove", if (waiting) removeAll else remove, compact = true, enabled = !busy)
            }
        }
    }
}

@Composable
private fun PluginSettings(plugin: AdminPlugin, busy: Boolean, save: (Map<String, String>) -> Unit) {
    val c = wp.colors
    val texts = remember(plugin.id) {
        plugin.settings.filter { it.spec.type != "BOOLEAN" }.associate { it.spec.key to TextFieldState(if (it.spec.type == "SECRET") "" else it.value.orEmpty()) }
    }
    val flags = remember(plugin.id) {
        mutableStateOf(plugin.settings.filter { it.spec.type == "BOOLEAN" }.associate { it.spec.key to (it.value == "true") })
    }
    Column(Modifier.fillMaxWidth().padding(top = 6.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        WpText("Settings", 13f, c.text2, weight = FontWeight.SemiBold)
        plugin.settings.forEach { setting ->
            val spec = setting.spec
            if (spec.type == "BOOLEAN") {
                val value = flags.value[spec.key] == true
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        WpText(spec.label, 15f, c.text1, weight = FontWeight.Medium)
                        if (spec.help.isNotBlank()) WpText(spec.help, 13f, c.text3)
                    }
                    Toggle(value, spec.label) { flags.value = flags.value + (spec.key to it) }
                }
            } else {
                val state = texts.getValue(spec.key)
                LabelledField(spec.label + if (spec.required && !setting.isSet) " (required)" else "", state,
                    if (spec.type == "SECRET" && setting.isSet) "Saved; enter a new value to replace it" else "", secret = spec.type == "SECRET",
                    help = spec.help.ifBlank { null })
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            WpButton("Save settings", {
                val values = texts.mapValues { it.value.text.toString() }.filterValues { it.isNotEmpty() } + flags.value.mapValues { it.value.toString() }
                save(values)
            }, kind = ButtonKind.SECONDARY, enabled = !busy)
        }
    }
}

/* Feedback. */

private val feedbackKinds = mapOf("idea" to "Idea", "problem" to "Problem", "book" to "Book")

/** What readers sent from Settings, newest unread first. Nothing leaves the server. */
@Composable
private fun FeedbackPage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val feedback = rememberLive(client) { client.adminFeedback() }
    val actions = rememberActions()
    val items = feedback.value?.items
    PageHeader("Feedback", items?.let { list ->
        "${list.count { it.state == "new" }} new from your readers. Ideas, problems and reports about books, sent from Settings."
    })
    if (items == null) { Pending(feedback.problem, feedback.reload); return }
    fun mark(item: FeedbackItem, state: String) = actions.run(item.id) {
        try { client.markFeedback(item.id, state) } finally { feedback.reload() }
    }
    if (items.isNotEmpty()) TableHead("Reader" to 1.2f, "Kind" to 1f, "Message" to 3f, "Status" to 1.8f)
    if (items.isEmpty()) TableRow { WpText("No reports yet. Readers can send feedback from Help in Settings or from a book’s menu.", 15f, c.text3) }
    items.forEach { item ->
        TableRow {
            Column(Modifier.weight(1.2f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(item.reader, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText(dateOf(item.createdAt), 13f, c.text3)
            }
            WpText((feedbackKinds[item.kind] ?: item.kind) + (item.bookTitle?.let { ": $it" } ?: ""), 14f, c.text2, Modifier.weight(1f), maxLines = 2)
            Column(Modifier.weight(3f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(item.body, 15f, c.text1, lineHeight = 21f / 15f)
                item.diagnostics?.let { WpText(it, 13f, c.text3) }
                item.reply?.let { r ->
                    WpText("You replied" + (item.replyUpTo?.let { ", held until Chapter $it" } ?: "") + ": " + r, 13f, c.text2, lineHeight = 18f / 13f)
                }
                FeedbackReplyBox(item, enabled = actions.busy == null) { body, upTo ->
                    actions.run(item.id + "-reply") { try { client.replyFeedback(item.id, body, upTo) } finally { feedback.reload() } }
                }
            }
            Row(Modifier.weight(1.8f), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Dot(when (item.state) { "new" -> c.text1; else -> c.text4 })
                WpText(when (item.state) { "new" -> "New"; "read" -> "Read"; else -> "Done" }, 14f, c.text2)
                Spacer(Modifier.weight(1f))
                val free = actions.busy == null
                if (item.state == "new") WpButton("Mark read", { mark(item, "read") }, kind = ButtonKind.SECONDARY, compact = true, enabled = free)
                if (item.state != "done") WpButton("Done", { mark(item, "done") }, kind = ButtonKind.SECONDARY, compact = true, enabled = free)
                else WpButton("Reopen", { mark(item, "new") }, kind = ButtonKind.DIMMED, compact = true, enabled = free)
            }
        }
    }
    Note(actions.message)
}

/**
 * The admin's answer to one reader. About a book, it can say how far into the book it talks about,
 * so it waits in the reader's Inbox until they get there.
 */
@Composable
private fun FeedbackReplyBox(item: FeedbackItem, enabled: Boolean, send: (String, Int?) -> Unit) {
    val c = wp.colors
    var open by remember(item.id) { mutableStateOf(false) }
    if (!open) {
        WpButton(if (item.reply == null) "Reply" else "Reply again", { open = true }, kind = ButtonKind.DIMMED, compact = true, enabled = enabled)
        return
    }
    val words = androidx.compose.foundation.text.input.rememberTextFieldState()
    val chapter = androidx.compose.foundation.text.input.rememberTextFieldState()
    Column(Modifier.fillMaxWidth().padding(top = 6.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        wordperch.ui.kit.WpField(words, "Your answer, sent to ${item.reader}'s Inbox", Modifier.fillMaxWidth(), icon = null, lines = 3, autoFocus = true)
        if (item.bookId != null) {
            wordperch.ui.kit.WpField(chapter, "Up to chapter (optional)", Modifier.width(260.dp), icon = null)
            WpText("With a chapter, the reply waits in their Inbox until they've read that far.", 13f, c.text3)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val body = words.text.toString().trim()
            val upTo = chapter.text.toString().trim().toIntOrNull()?.takeIf { it in 1..999 }
            WpButton("Send reply", { send(body, upTo); open = false }, compact = true, enabled = enabled && body.isNotEmpty())
            WpButton("Cancel", { open = false }, kind = ButtonKind.SECONDARY, compact = true)
        }
    }
}

/* Jobs (#150). */

@Composable
private fun JobsPage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val jobs = rememberLive(client) { client.adminServerJobs() }
    val actions = rememberActions()
    // The list follows the server while the page is open; the work itself carries on without it.
    LaunchedEffect(client) {
        while (true) {
            kotlinx.coroutines.delay(3_000)
            jobs.reload()
        }
    }
    val list = jobs.value
    val backingUp = list?.any { it.kind == "backup" && jobOpen(it) } == true
    PageHeader("Jobs", "Long-running work on your server: library syncs, PDF pages drawn ahead of readers, and backups. It carries on when you close this page.") {
        WpButton(if (backingUp) "Backup queued" else "Back up now", {
            actions.run("backup", "A backup is queued. It's written to a new folder in the server's backup folder.") {
                try { client.startBackup() } finally { jobs.reload() }
            }
        }, kind = ButtonKind.SECONDARY, icon = WpIcons.download, enabled = actions.busy == null && list != null && !backingUp)
    }
    if (list == null) { Pending(jobs.problem, jobs.reload); return }
    val act: (ServerJob, String) -> Unit = { job, action ->
        actions.run(job.id + action) { try { client.controlJob(job.id, action) } finally { jobs.reload() } }
    }
    val failed = list.filter { it.state == "failed" }
    val open = list.filter(::jobOpen)
    val finished = list.filter { it.state == "done" || it.state == "cancelled" }
    Column(verticalArrangement = Arrangement.spacedBy(32.dp)) {
        if (failed.isNotEmpty()) JobSection("Needs attention", failed, actions.busy == null, act)
        JobSection("Running and waiting", open, actions.busy == null, act,
            empty = "Nothing is running. Syncs start when readers open WordPerch, and a PDF's pages are drawn when a reader opens it.")
        if (finished.isNotEmpty()) JobSection("Finished this week", finished, actions.busy == null, act)
    }
    Note(actions.message)
}

@Composable
private fun JobSection(label: String, jobs: List<ServerJob>, enabled: Boolean, act: (ServerJob, String) -> Unit, empty: String? = null) {
    val c = wp.colors
    Column {
        SectionLabel(label)
        if (jobs.isEmpty()) {
            empty?.let { WpText(it, 15f, c.text3, lineHeight = 21f / 15f) }
            return@Column
        }
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2)) {
            jobs.forEachIndexed { i, job ->
                if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(c.hairline))
                key(job.id) { JobRow(job, enabled, act) }
            }
        }
    }
}

@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
private fun JobRow(job: ServerJob, enabled: Boolean, act: (ServerJob, String) -> Unit) {
    val c = wp.colors
    val failed = job.state == "failed"
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(job.title, 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 2)
                val finishedAt = job.finishedAt
                val line = listOfNotNull(job.reader?.let { "For $it" }, when {
                    finishedAt != null && !jobOpen(job) -> "${jobState(job)} ${dateOf(finishedAt)}"
                    job.state == "queued" -> "Queued ${dateOf(job.createdAt)}"
                    else -> null
                }).joinToString(" · ")
                if (line.isNotEmpty()) WpText(line, 13f, c.text3, maxLines = 1)
            }
            Row(Modifier.padding(top = 3.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Dot(when (job.state) { "running" -> c.position; "failed" -> c.error; "queued" -> c.text2; else -> c.text4 })
                WpText(jobState(job), 14f, if (failed) c.error else c.text2)
            }
        }
        if (jobOpen(job)) jobFraction(job)?.let { fraction ->
            Box(Modifier.fillMaxWidth().height(4.dp).clip(CircleShape).background(c.control)
                .semantics { contentDescription = "${(fraction * 100).toInt()} percent done" }) {
                Box(Modifier.fillMaxWidth(fraction).height(4.dp).clip(CircleShape).background(if (job.state == "running") c.position else c.text3))
            }
        }
        if (jobOpen(job)) jobProgress(job)?.let { WpText(it, 13f, c.text2) }
        if (failed) job.advice?.let { WpText(it, 14f, c.text1, lineHeight = 20f / 14f) }
        if (job.actions.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            job.actions.forEach { action ->
                WpButton(jobActionLabel(action, job), { act(job, action) },
                    kind = if (action == "resume") ButtonKind.SECONDARY else ButtonKind.DIMMED, compact = true, enabled = enabled)
            }
        }
    }
}

/* API keys (#149). */

/** How long a new key lasts, in days; null never runs out. */
private val keyLifetimes = listOf<Pair<String, Int?>>("30 days" to 30, "90 days" to 90, "1 year" to 365, "No expiry" to null)

/**
 * The owner's API keys: each carries the admin scope, so a script can read the overview, readers and jobs, start a
 * backup and change the everyday settings. It can't run setup, make keys or act as a reader. The secret shows once.
 */
@Composable
private fun ApiKeysPage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val keys = rememberLive(client) { client.adminApiKeys() }
    val actions = rememberActions()
    var made by remember { mutableStateOf<wordperch.client.ApiKeyCreated?>(null) }
    var lifetime by remember { mutableStateOf<Int?>(90) }
    val label = androidx.compose.foundation.text.input.rememberTextFieldState()
    PageHeader("API keys", "Keys for your own scripts and monitoring. A key reaches the overview, readers, jobs, feedback and " +
        "everyday settings with Authorization: Bearer, never setup or readers' books. Each request is logged here.")
    Column(verticalArrangement = Arrangement.spacedBy(32.dp)) {
        made?.let { created ->
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(20.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                WpText("Key for ${created.key.label}", 16f, c.text1, weight = FontWeight.SemiBold)
                WpText("Shown this once. Copy it into your script now: your server keeps only a fingerprint of it.", 14f, c.text2, lineHeight = 20f / 14f)
                WpText(created.secret, 14f, c.text1, maxLines = 2)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpButton("Copy key", { model.platform.share(created.secret) }, kind = ButtonKind.SECONDARY, compact = true)
                    WpButton("Done", { made = null }, kind = ButtonKind.DIMMED, compact = true)
                }
            }
        }
        Column {
            SectionLabel("Make a key")
            Column(Modifier.padding(horizontal = 4.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                wordperch.ui.kit.WpField(label, "Name, such as Uptime monitor", Modifier.width(360.dp), icon = null)
                Row(Modifier.horizontalScroll(androidx.compose.foundation.rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for ((name, days) in keyLifetimes) wordperch.ui.kit.WpChip(name, days == lifetime, { lifetime = days })
                }
                WpButton("Make key", {
                    val name = label.text.toString().trim().ifEmpty { "Script" }.take(60)
                    actions.run("make") {
                        try {
                            made = client.createAdminApiKey(wordperch.client.ApiKeyInput(name, listOf("admin"), expiresInDays = lifetime))
                            label.edit { replace(0, length, "") }
                        } finally { keys.reload() }
                    }
                }, kind = ButtonKind.SECONDARY, icon = WpIcons.lock, enabled = actions.busy == null)
                Note(actions.message)
            }
        }
        val list = keys.value?.keys
        if (list == null) Pending(keys.problem, keys.reload)
        else {
            val live = list.filter { it.revokedAt == null && !it.expired }
            Column {
                SectionLabel("Your keys")
                if (live.isEmpty()) WpText("No keys yet. Each key you make is listed here with its latest requests.", 15f, c.text3, lineHeight = 21f / 15f)
                else Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2)) {
                    live.forEachIndexed { i, item ->
                        if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(c.hairline))
                        key(item.id) {
                            ApiKeyRow(item) {
                                actions.run("revoke" + item.id, "${item.label} is revoked.") { try { client.revokeAdminApiKey(item.id) } finally { keys.reload() } }
                            }
                        }
                    }
                }
            }
            val ended = list.filter { it.revokedAt != null || it.expired }
            if (ended.isNotEmpty()) Column {
                SectionLabel("Revoked and expired")
                Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2)) {
                    ended.forEachIndexed { i, item ->
                        if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(c.hairline))
                        key(item.id) { ApiKeyRow(item, null) }
                    }
                }
            }
        }
    }
}

@Composable
private fun ApiKeyRow(key: wordperch.client.ApiKey, revoke: (() -> Unit)?) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(key.label, 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText(apiKeyLine(key) { dateOf(it) }, 13f, c.text3, maxLines = 2)
            }
            revoke?.let { WpButton("Revoke", it, kind = ButtonKind.DIMMED, compact = true) }
        }
        for (use in key.recent.take(3)) WpText("${use.method} ${use.path} · ${use.status} · ${dateOf(use.at)}", 13f,
            if (use.status >= 400) c.error else c.text2, maxLines = 1)
    }
}

/* Settings. */

/**
 * How much the server keeps of prepared books, so readers go on reading while Kavita is down (#93). Least recently
 * read go first beyond it, never a book a reader is in the middle of.
 */
@Composable
private fun OfflineCopies(client: wordperch.client.WordPerchClient, settings: Live<ServerSettings>) {
    val c = wp.colors
    val actions = rememberActions()
    var chosen by remember { mutableStateOf<Int?>(null) }
    LaunchedEffect(settings.value) { settings.value?.let { chosen = it.offlineCacheGb ?: 5 } }
    Column {
        SectionLabel("While Kavita is down")
        val gb = chosen
        if (gb == null) Pending(settings.problem, settings.reload)
        else Column(Modifier.padding(horizontal = 4.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            WpText("Offline copies", 15f, c.text1, weight = FontWeight.Medium)
            val used = settings.value?.offlineCacheUsed ?: 0L
            WpText("Your server keeps the books readers open, and the next in each series they're reading, so reading goes on " +
                "while Kavita is down. ${gbLabel(used)} of $gb GB used. Past that, the least recently read go first, never a " +
                "book someone is in the middle of.", 13f, c.text3, lineHeight = 18f / 13f)
            Row(Modifier.horizontalScroll(androidx.compose.foundation.rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (size in listOf(1, 2, 5, 10, 20, 50, 100)) wordperch.ui.kit.WpChip("$size GB", size == gb, {
                    if (size == gb || actions.busy != null) return@WpChip
                    chosen = size
                    actions.run("offline") {
                        try {
                            chosen = client.changeServerSettings(ServerSettings(offlineCacheGb = size)).offlineCacheGb ?: size
                            settings.reload()
                        } catch (e: Throwable) {
                            chosen = gb
                            throw e
                        }
                    }
                })
            }
            Note(actions.message)
        }
    }
}

/** "1.4 GB", "320 MB". */
private fun gbLabel(bytes: Long): String = when {
    bytes >= 1_000_000_000 -> "${(bytes / 100_000_000) / 10.0} GB".replace(".0 GB", " GB")
    else -> "${bytes / 1_000_000} MB"
}

/**
 * The open questions the owner reviews before readers may connect their own Claude plan (#155), from
 * `providers.md#claude-subscription`. WordPerch can't answer them for the owner.
 */
internal val claudeReaderQuestions = listOf(
    "Anthropic’s terms. Running Claude in a hosted service may need Anthropic’s Commercial Terms. You run this server, so you decide whether they apply to your own use.",
    "The one-time code. Each reader’s device passes Claude’s sign-in code once to their own sign-in on your server. WordPerch never keeps or reads it.",
    "Plan sign-in only. Console, API key and cloud sign-ins are refused, because only plan sign-in has been reviewed.",
    "Ordinary use. Claude answers one Explain at a time here, with its tools, settings and memory off.",
    "Your trust. Each reader’s Claude sign-in is kept in their own volume on your server. Anyone who controls the server or its backups could read it.",
)

/**
 * AI and X-Ray → Readers' own Claude plans (#155): off until the owner turns it on, and only after confirming the open
 * questions. Turning it off hides Claude everywhere and stops its tasks; readers' sign-ins stay until they sign out.
 */
@Composable
private fun ClaudeReaders(client: WordPerchClient) {
    val c = wp.colors
    val settings = rememberLive(client) { client.serverSettings() }
    val actions = rememberActions()
    var on by remember { mutableStateOf<Boolean?>(null) }
    var confirming by remember { mutableStateOf(false) }
    LaunchedEffect(settings.value) { settings.value?.let { on = it.claudeReaders ?: false } }
    fun set(next: Boolean) = actions.run("claude") {
        on = client.changeServerSettings(ServerSettings(claudeReaders = next)).claudeReaders ?: next
        confirming = false
        settings.reload()
    }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SectionLabel("Readers’ own Claude plans")
        val now = on
        if (now == null) { Pending(settings.problem, settings.reload); return@Column }
        val offered = settings.value?.claudeOffered == true
        Row(Modifier.fillMaxWidth().semantics { stateDescription = if (now) "On" else "Off" },
            horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText("Allow readers to connect their own Claude plan", 15f, c.text1, weight = FontWeight.Medium)
                WpText(when {
                    !offered -> "Needs Claude on your server’s agent containers first."
                    now -> "On. Each reader signs in to their own plan in Settings. No one uses another reader’s plan."
                    else -> "Off. Each reader would sign in to their own plan, and Explain would use it. Review the questions below first."
                }, 13f, c.text3, lineHeight = 18f / 13f)
            }
            Toggle(now || confirming, "Allow readers to connect their own Claude plan", actions.busy == null && (offered || now)) { next ->
                when {
                    !next -> { confirming = false; if (now) set(false) }
                    else -> confirming = true
                }
            }
        }
        // The open questions are always in view, so the owner sees what they agreed to.
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (question in claudeReaderQuestions) WpText("· $question", 13f, c.text2, lineHeight = 18f / 13f)
        }
        if (confirming && !now) androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WpButton("I’ve reviewed these, and Anthropic’s terms apply to my own use. Turn on", { set(true) },
                enabled = actions.busy == null)
            WpButton("Not now", { confirming = false }, kind = ButtonKind.SECONDARY)
        }
        Note(actions.message)
    }
}

/**
 * AI → OpenCode for readers (#207): whether readers may connect OpenCode, which runs their requests with a service they
 * connect, their own OpenRouter key first, and the free model those keys use while Free models only is on. Off on a
 * fresh server.
 */
@Composable
private fun OpenCodeReaders(client: WordPerchClient, open: (String) -> Unit) {
    val c = wp.colors
    val settings = rememberLive(client) { client.serverSettings() }
    val actions = rememberActions()
    val saved = settings.value?.readerOpenCode
    var on by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(settings.value) { settings.value?.let { on = it.readerOpenCode?.on ?: false } }
    val freeModel = rememberTextFieldState()
    LaunchedEffect(saved) { saved?.let { freeModel.edit { replace(0, length, it.freeModel.orEmpty()) } } }
    var problem by remember { mutableStateOf<String?>(null) }
    // The switch changes only itself; Save keeps the free model.
    fun change(next: Boolean?) {
        val change = if (next != null) ReaderOpenCode(on = next) else ReaderOpenCode(freeModel = freeModel.text.toString().trim())
        problem = null
        val before = on
        if (next != null) on = next
        actions.run("opencode", if (next == null) "Saved." else null) {
            try {
                on = client.changeServerSettings(ServerSettings(readerOpenCode = change)).readerOpenCode?.on ?: next
                settings.reload()
            } catch (e: Throwable) {
                on = before
                if ((e as? ApiException)?.code == "invalid_settings") {
                    problem = "Use a free model’s exact name from OpenRouter. It ends in :free."
                    return@run
                }
                throw e
            }
        }
    }
    Column {
        SectionLabel("OpenCode for readers")
        val now = on
        if (now == null || saved == null) { Pending(settings.problem, settings.reload); return@Column }
        val fixed = saved.fixed == true
        val i = rememberInteraction()
        val rule = c.hairline
        Row(
            Modifier.fillMaxWidth().semantics { stateDescription = if (now) "On" else "Off" }
                .wpTap(i, { change(!now) }, role = Role.Switch, enabled = actions.busy == null && !fixed)
                .drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
                .padding(horizontal = 4.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText("Allow readers to connect OpenCode", 15f, c.text1, weight = FontWeight.Medium)
                WpText("OpenCode runs each reader’s requests on your server with a service they connect in Settings → " +
                    "Intelligence. OpenRouter, with their own key, is the first. Free models only is on for every key unless " +
                    "its reader turns it off. Private books are never sent.", 13f, c.text3, lineHeight = 18f / 13f)
            }
            WpSwitch(now)
        }
        if (fixed) {
            Spacer(Modifier.height(10.dp))
            WpText("Set by your server’s environment" + (saved.freeModel?.let { ", on $it" } ?: "") + ". Change it there.", 13f, c.text3)
        } else {
            Spacer(Modifier.height(10.dp))
            WpText(FREE_TRADE_OFF, 13f, c.text2, Modifier.fillMaxWidth(), lineHeight = 18f / 13f)
            Spacer(Modifier.height(16.dp))
            WpText("Free model on OpenRouter", 14f, c.text2, weight = FontWeight.Medium)
            Spacer(Modifier.height(4.dp))
            WpText("What readers’ keys use unless a reader chooses another free model.", 13f, c.text3, lineHeight = 18f / 13f)
            Spacer(Modifier.height(10.dp))
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                WpField(freeModel, "A free model, ending in :free", Modifier.fillMaxWidth(), icon = null)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(if (actions.busy == "opencode") "Saving…" else "Save", { change(null) },
                        enabled = actions.busy == null && freeModel.text.isNotBlank())
                    WpButton("Find free models", { open(FREE_MODELS_PAGE) }, kind = ButtonKind.SECONDARY, icon = WpIcons.externalLink)
                }
            }
        }
        problem?.let { Spacer(Modifier.height(8.dp)); WpText(it, 13f, c.error, Modifier.fillMaxWidth()) }
        Note(actions.message)
    }
}

/** What free models cost a reader instead of money (#207), said in Admin and on every reader's key. */
internal const val FREE_TRADE_OFF = "Free models may keep and use what you send to improve their service. Answers can be " +
    "slower or rate-limited."
/** OpenRouter's catalog, showing only models that cost nothing. */
internal const val FREE_MODELS_PAGE = "https://openrouter.ai/models?max_price=0"

/** Settings → Lending (#100): whether readers may lend books to each other. Turning it off ends every loan. */
@Composable
private fun Lending(client: WordPerchClient, settings: Live<ServerSettings>) {
    val c = wp.colors
    val actions = rememberActions()
    var on by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(settings.value) { settings.value?.let { on = it.lending ?: true } }
    Column {
        SectionLabel("Lending")
        val now = on
        if (now == null) { Pending(settings.problem, settings.reload); return@Column }
        val i = rememberInteraction()
        val rule = c.hairline
        Row(
            Modifier.fillMaxWidth().semantics { stateDescription = if (now) "On" else "Off" }
                .wpTap(i, {
                    val next = !now
                    on = next
                    actions.run("lending") {
                        try {
                            on = client.changeServerSettings(ServerSettings(lending = next)).lending ?: next
                            settings.reload()
                        } catch (e: Throwable) {
                            on = now
                            throw e
                        }
                    }
                }, role = Role.Switch, enabled = actions.busy == null)
                .drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
                .padding(horizontal = 4.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText("Readers can lend books", 15f, c.text1, weight = FontWeight.Medium)
                WpText("A reader can lend a book only they can open to someone else here for 21 days, renewable once. " +
                    "Borrowers read on your server and can't download it. Turning this off ends every loan now; borrowers keep their own notes and places.",
                    13f, c.text3, lineHeight = 18f / 13f)
            }
            WpSwitch(now)
        }
        Note(actions.message)
    }
}

/**
 * AI and X-Ray → The operator's ChatGPT plan through Codex (#170): off until the owner turns it on. Turning it on
 * from this browser makes the reader signed in here the operator, the only one who can use it; the terms points
 * stay in view beside it. Turning it off stops the route at once.
 */
@Composable
private fun CodexOperator(client: WordPerchClient) {
    val c = wp.colors
    val settings = rememberLive(client) { client.serverSettings() }
    val actions = rememberActions()
    var on by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(settings.value) { settings.value?.let { on = it.codexOperator ?: false } }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SectionLabel("The operator’s ChatGPT plan")
        val now = on
        if (now == null) { Pending(settings.problem, settings.reload); return@Column }
        val offered = settings.value?.codexOffered == true
        Row(Modifier.fillMaxWidth().semantics { stateDescription = if (now) "On" else "Off" },
            horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(CODEX_SWITCH, 15f, c.text1, weight = FontWeight.Medium)
                WpText(when {
                    !offered -> "Needs Codex on your server’s agent containers first."
                    now -> "On for ${settings.value?.codexOperatorName ?: "you"}, who runs this server. Other readers see it isn’t available for their account."
                    else -> "Off. Turning it on makes you, the reader signed in here, the only person who can use it."
                }, 13f, c.text3, lineHeight = 18f / 13f)
            }
            Toggle(now, CODEX_SWITCH, actions.busy == null && (offered || now)) { next ->
                actions.run("codex") {
                    on = client.changeServerSettings(ServerSettings(codexOperator = next)).codexOperator ?: next
                    settings.reload()
                }
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (point in CODEX_TERMS) WpText("· $point", 13f, c.text2, lineHeight = 18f / 13f)
        }
        // The voice is a separate choice, only ever the operator's, so it needs the plan on first.
        val voice = settings.value?.codexVoice == true
        Row(Modifier.fillMaxWidth().padding(top = 8.dp).semantics { stateDescription = if (voice) "On" else "Off" },
            horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(CODEX_VOICE_SWITCH, 15f, c.text1, weight = FontWeight.Medium)
                WpText(when {
                    !now -> "Needs the plan above on first."
                    voice -> "On for ${settings.value?.codexOperatorName ?: "you"}, on their own phone, tablet or computer, never on a TV."
                    else -> "Off. Turning it on lets the operator talk with ChatGPT about the passage they’re reading."
                }, 13f, c.text3, lineHeight = 18f / 13f)
            }
            Toggle(voice, CODEX_VOICE_SWITCH, actions.busy == null && (now || voice)) { next ->
                actions.run("codex-voice") {
                    client.changeServerSettings(ServerSettings(codexVoice = next))
                    settings.reload()
                }
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (point in CODEX_VOICE_TERMS) WpText("· $point", 13f, c.text2, lineHeight = 18f / 13f)
        }
        Note(actions.message)
    }
}

internal const val CODEX_SWITCH = "Allow the operator’s ChatGPT plan through Codex"
internal const val CODEX_VOICE_SWITCH = "Allow the operator’s ChatGPT voice through Codex"

/** What turning the operator's voice on means, from the record of OpenAI's terms (providers.md, #170). */
internal val CODEX_VOICE_TERMS = listOf(
    "Non-commercial use only. OpenAI’s terms limit ChatGPT voice output to non-commercial use, such as your own reading at home.",
    "The microphone opens only after you tap Talk, for one question at a time, and the reader shows when it’s listening.",
    "No audio is kept. Your speech and the voice pass through your server in memory; your history keeps only when each talk started and ended.",
    "It uses your plan’s Codex allowance, which OpenAI counts by the minute for voice.",
)

/** What the owner agrees to by turning the Codex route on, from the record of OpenAI's terms (providers.md, #170). */
internal val CODEX_TERMS = listOf(
    "Your own ChatGPT plan, through OpenAI’s own Codex program on the server you run: OpenAI documents this for your own headless machine.",
    "Only you can sign in to it here. Other people’s accounts wait for OpenAI’s answer on shared servers.",
    "Explain runs on it in the sandbox, with the passage you chose, and so does the voice below once it’s on. Both count against your plan’s limits.",
    "Your sign-in stays in this server’s encrypted vault. Anyone who controls the server or its backups could use it.",
)

internal const val CODEX_NEEDS_READER = "Sign in to the reader as yourself in this browser first, then turn this on."

@Composable
private fun SettingsPage(model: AppModel, overview: Live<AdminOverview>) {
    val c = wp.colors
    val client = model.client ?: return
    val settings = rememberLive(client) { client.serverSettings() }
    val actions = rememberActions()
    var covers by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(settings.value) { settings.value?.let { covers = it.signInCovers ?: true } }
    val host = model.server?.substringAfter("://")?.substringBefore('/').orEmpty()
    val value = overview.value
    PageHeader("Server settings", listOfNotNull(host, value?.let { "WordPerch ${it.version}" }).joinToString(", "))
    val wide = !wp.isPhone && wp.device != wordperch.ui.tokens.Device.TABLET
    val left: @Composable (Modifier) -> Unit = { modifier ->
        Column(modifier, verticalArrangement = Arrangement.spacedBy(32.dp)) {
            Column {
                SectionLabel("Server")
                ServerNameLine(model, client)
                SettingLine("Address", model.server.orEmpty())
                SettingLine("Version", value?.let { "WordPerch ${it.version}" } ?: "…")
                SettingLine("Kavita", value?.let { it.kavitaOrigin ?: "Not connected" } ?: "…")
            }
            Column {
                SectionLabel("Signing in")
                val on = covers
                if (on == null) Pending(settings.problem, settings.reload)
                else {
                    val i = rememberInteraction()
                    val rule = c.hairline
                    Row(
                        Modifier.fillMaxWidth().semantics { stateDescription = if (on) "On" else "Off" }
                            .wpTap(i, {
                                val next = !on
                                covers = next
                                actions.run("covers") {
                                    try {
                                        covers = client.changeServerSettings(ServerSettings(signInCovers = next)).signInCovers ?: next
                                        overview.reload()
                                    } catch (e: Throwable) {
                                        covers = on
                                        throw e
                                    }
                                }
                            }, role = Role.Switch, enabled = actions.busy == null)
                            .drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
                            .padding(horizontal = 4.dp, vertical = 12.dp),
                        horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            WpText("Show covers behind sign-in", 15f, c.text1, weight = FontWeight.Medium)
                            WpText("The sign-in page and TV pairing show a wall of covers from books your readers open" +
                                (value?.let { ", ${it.signInCovers} so far" } ?: "") + ". Turn it off to show plain colours instead.",
                                13f, c.text3, lineHeight = 18f / 13f)
                        }
                        WpSwitch(on)
                    }
                    Note(actions.message)
                }
            }
            OfflineCopies(client, settings)
            Lending(client, settings)
        }
    }
    val right: @Composable (Modifier) -> Unit = { modifier ->
        Column(modifier) {
            SectionLabel("Owner access")
            WpText("If you lose this browser's owner session, run this on the server host and use the code on the setup page:", 14f, c.text3,
                Modifier.padding(bottom = 12.dp), lineHeight = 20f / 14f)
            Command(RECOVER_COMMAND, size = 13f)
        }
    }
    if (wide) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(28.dp)) {
            left(Modifier.weight(1f))
            right(Modifier.weight(1.12f))
        }
    } else {
        Column(verticalArrangement = Arrangement.spacedBy(32.dp)) {
            left(Modifier.fillMaxWidth())
            right(Modifier.fillMaxWidth())
        }
    }
}

/** The server's name, which every device shows: changed here by the owner. */
@Composable
private fun ServerNameLine(model: AppModel, client: WordPerchClient) {
    val c = wp.colors
    val scope = rememberCoroutineScope()
    var editing by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    if (!editing) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.weight(1f)) { SettingLine("Name", model.serverName) }
            WpButton("Rename", { editing = true; problem = null }, kind = ButtonKind.DIMMED, compact = true)
        }
        return
    }
    val name = rememberTextFieldState(model.serverName)
    fun save() {
        val wanted = name.text.toString().trim()
        scope.launch {
            try {
                val saved = client.changeServerSettings(ServerSettings(name = wanted)).name ?: wanted
                model.nameServer(saved)
                editing = false
            } catch (e: Throwable) {
                problem = if ((e as? ApiException)?.code == "invalid_settings") "Use 1 to 60 characters." else failure(e).message
            }
        }
    }
    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        LabelledField("Name", name, "Home Library", onDone = { save() },
            help = "Every reader's phone, tablet, TV and browser shows this name for your server. Up to 60 characters.")
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpButton("Save", { save() }, compact = true, enabled = name.text.isNotBlank())
            WpButton("Cancel", { editing = false }, kind = ButtonKind.DIMMED, compact = true)
        }
        problem?.let { WpText(it, 13f, c.text2) }
    }
}

@Composable
private fun SettingLine(label: String, value: String) {
    val c = wp.colors
    val rule = c.hairline
    Row(Modifier.fillMaxWidth().height(48.dp).drawBehind { drawLine(rule, Offset(0f, size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
        .padding(horizontal = 4.dp), horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
        WpText(label, 15f, c.text1, weight = FontWeight.Medium)
        WpText(value, 15f, c.text3, Modifier.weight(1f), maxLines = 1, align = androidx.compose.ui.text.style.TextAlign.End)
    }
}

/* Words for numbers. */

private fun plural(n: Int, one: String, many: String) = "${grouped(n)} ${if (n == 1) one else many}"

internal fun uptime(seconds: Long): String {
    val days = seconds / 86_400
    if (days >= 1) return "$days ${if (days == 1L) "day" else "days"}"
    val hours = seconds / 3_600
    if (hours >= 1) return "$hours ${if (hours == 1L) "hour" else "hours"}"
    return "${maxOf(1, seconds / 60)} min"
}

internal fun bytes(value: Long?): String {
    value ?: return "—"
    val units = listOf("B", "KB", "MB", "GB", "TB")
    var n = value.toDouble()
    var unit = 0
    while (n >= 1000 && unit < units.lastIndex) { n /= 1000; unit++ }
    val shown = if (n >= 10 || unit == 0) "${kotlin.math.round(n).toLong()}" else "${kotlin.math.round(n * 10) / 10}"
    return "$shown ${units[unit]}"
}

private val months = listOf("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")

/** A day from Unix seconds (or milliseconds), in UTC: "Dec 10, 2026". */
internal fun dateOf(at: Long): String {
    val seconds = if (at > 100_000_000_000L) at / 1000 else at
    // Howard Hinnant's days-to-civil.
    val z = seconds.floorDiv(86_400L) + 719_468
    val era = z.floorDiv(146_097L)
    val doe = z - era * 146_097
    val yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365
    val doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
    val mp = (5 * doy + 2) / 153
    val day = doy - (153 * mp + 2) / 5 + 1
    val month = if (mp < 10) mp + 3 else mp - 9
    val year = yoe + era * 400 + if (month <= 2) 1 else 0
    return "${months[(month - 1).toInt()]} $day, $year"
}

/* Home (#99): the household edition's themed rows. */

/** "Fri, Dec 15" from an ISO date, for the owner's previews. */
internal fun homeDay(iso: String): String {
    val parts = iso.split('-').mapNotNull { it.toIntOrNull() }
    if (parts.size != 3) return iso
    val months = listOf("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")
    return "${months.getOrElse(parts[1] - 1) { "" }} ${parts[2]}"
}

/** The words the owner typed for a date, split on commas: at most eight. */
internal fun homeWords(text: String): List<String> = text.split(',').map { it.trim() }.filter { it.isNotEmpty() }.distinctBy { it.lowercase() }.take(8)

private val isoDate = Regex("\\d{4}-\\d{2}-\\d{2}")

@Composable
private fun HomePage(model: AppModel) {
    val c = wp.colors
    val client = model.client ?: return
    val live = rememberLive(client) { client.adminHome() }
    val actions = rememberActions()
    var home by remember(client) { mutableStateOf<AdminHome?>(null) }
    LaunchedEffect(live.value) { live.value?.let { home = it } }
    PageHeader("Home", "Beyond each reader's own rows, Home shows holidays, seasons and your dates, from your library's own genres and tags. Readers see only books they may open.") {
        WpButton("Refresh", { live.reload() }, kind = ButtonKind.SECONDARY, icon = WpIcons.refreshCw)
    }
    val value = home ?: run { Pending(live.problem, live.reload); return }
    fun change(key: String, update: AdminHomeChange) = actions.run(key) { home = client.changeAdminHome(update) }
    Panel {
        HomeSwitch("Write row titles with your server's model", if (value.aiAvailable)
            "Your server's own model tags books from their titles, genres and descriptions, then names each themed row and puts them in order. It never reads the books, and nothing leaves your server. Its titles arrive with the next day's Home."
        else "Needs your server's own AI model.", value.ai, value.aiAvailable && actions.busy == null) { change("ai", AdminHomeChange(ai = it)) }
        HomeSwitch("Freeze today's layout", value.frozen?.let { "Home keeps the themed rows of ${homeDay(it)} until you turn this off." }
            ?: "Keep today's themed rows instead of changing them each day.", value.frozen != null, actions.busy == null) { change("freeze", AdminHomeChange(frozen = it)) }
    }
    Spacer(Modifier.height(36.dp))
    var showToday by remember { mutableStateOf(false) }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionLabel("Preview", Modifier.weight(1f))
        WpChip("Today", showToday, { showToday = true })
        WpChip("Tomorrow", !showToday, { showToday = false })
    }
    HomeEditionPreview(if (showToday) value.today else value.tomorrow, value.frozen != null)
    Spacer(Modifier.height(36.dp))
    SectionLabel("Holidays and seasons")
    TableHead("Theme" to 2f, "When" to 1.3f, "Shows" to 0.7f, "" to 0.8f)
    value.themes.forEach { t ->
        TableRow {
            Row(Modifier.weight(2f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                WpText(t.title, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                if (t.showing && !t.off) WpText("Today", 13f, c.text3)
            }
            WpText(t.window, 14f, c.text2, Modifier.weight(1.3f), maxLines = 1)
            Box(Modifier.weight(0.7f)) {
                Toggle(!t.off, "Show ${t.title}", actions.busy == null) { on -> change(t.id, if (on) AdminHomeChange(turnOn = t.id) else AdminHomeChange(turnOff = t.id)) }
            }
            Box(Modifier.weight(0.8f)) { PinButton(t.id, t.title, value.pinned, actions.busy == null) { change("pin", it) } }
        }
    }
    Spacer(Modifier.height(36.dp))
    SectionLabel("Your dates")
    if (value.dates.isEmpty()) WpText("Add a date such as a book club meeting or a holiday of your own. Its row shows for its whole window, with books whose genres or tags match its words.", 14f, c.text3, lineHeight = 20f / 14f)
    value.dates.forEach { d ->
        TableRow {
            Column(Modifier.weight(2f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                WpText(d.title, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                WpText(d.words.joinToString(", "), 13f, c.text3, maxLines = 1)
            }
            WpText(if (d.starts == d.ends) homeDay(d.starts) else "${homeDay(d.starts)} – ${homeDay(d.ends)}", 14f, c.text2, Modifier.weight(1.3f), maxLines = 1)
            Box(Modifier.weight(0.7f)) {
                Toggle(!d.off, "Show ${d.title}", actions.busy == null) { on -> change(d.id, if (on) AdminHomeChange(turnOn = d.id) else AdminHomeChange(turnOff = d.id)) }
            }
            Row(Modifier.weight(0.8f), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                PinButton(d.id, d.title, value.pinned, actions.busy == null) { change("pin", it) }
                WpButton("Remove", { actions.run("remove-${d.id}") { home = client.removeAdminHomeDate(d.id) } }, kind = ButtonKind.DIMMED, compact = true, enabled = actions.busy == null)
            }
        }
    }
    AddHomeDate(actions.busy == null) { input -> actions.run("add-date", "Added ${input.title}.") { home = client.addAdminHomeDate(input) } }
    Note(actions.message)
}

@Composable
private fun HomeSwitch(label: String, detail: String, on: Boolean, enabled: Boolean, set: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText(label, 15f, wp.colors.text1, weight = FontWeight.SemiBold)
            WpText(detail, 14f, wp.colors.text3, lineHeight = 20f / 14f)
        }
        Toggle(on, label, enabled, set)
    }
}

@Composable
private fun PinButton(id: String, title: String, pinned: String?, enabled: Boolean, change: (AdminHomeChange) -> Unit) {
    val mine = pinned == id
    WpButton(if (mine) "Unpin" else "Pin", { change(AdminHomeChange(pin = if (mine) "" else id)) }, Modifier.semantics { contentDescription = (if (mine) "Unpin " else "Pin ") + title },
        kind = if (mine) ButtonKind.SECONDARY else ButtonKind.DIMMED, compact = true, enabled = enabled)
}

/** One day's themed rows as every reader's Home will start from them. */
@Composable
private fun HomeEditionPreview(edition: AdminHomeEdition, frozen: Boolean) {
    val c = wp.colors
    WpText(homeDay(edition.day) + " · " + when {
        frozen -> "Frozen"
        edition.source == "model" -> "Titled by your server's model"
        else -> "From the calendar and your library"
    }, 14f, c.text3, Modifier.padding(bottom = 8.dp))
    if (edition.rows.isEmpty()) {
        WpText("No themed rows: nothing in your library matches this day's holidays, season or dates.", 14f, c.text3)
        return
    }
    edition.rows.forEach { r ->
        TableRow {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    c.accent(r.accent)?.let { Dot(it) }
                    WpText(r.title, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                    if (r.pinned) WpText("Pinned", 13f, c.text3) else if (r.lead) WpText("Leads Home", 13f, c.text3)
                }
                WpText(r.why, 14f, c.text2, maxLines = 1)
                WpText(r.sample.joinToString(", ") + if (r.books > r.sample.size) " and ${r.books - r.sample.size} more" else "", 13f, c.text3, maxLines = 1)
            }
        }
    }
}

@Composable
private fun AddHomeDate(enabled: Boolean, add: (AdminHomeDateInput) -> Unit) {
    val title = rememberTextFieldState()
    val starts = rememberTextFieldState()
    val ends = rememberTextFieldState()
    val words = rememberTextFieldState()
    val phone = wp.isPhone
    Column(Modifier.fillMaxWidth().padding(top = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        wordperch.ui.kit.WpField(title, "Name, such as Book club", Modifier.fillMaxWidth(), icon = null)
        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            wordperch.ui.kit.WpField(starts, "From, 2026-12-20", if (phone) Modifier.fillMaxWidth() else Modifier.width(200.dp), icon = null)
            wordperch.ui.kit.WpField(ends, "To, 2026-12-22", if (phone) Modifier.fillMaxWidth() else Modifier.width(200.dp), icon = null)
        }
        wordperch.ui.kit.WpField(words, "Genres or tags it shows, such as Mystery, Cozy", Modifier.fillMaxWidth(), icon = null)
        val from = starts.text.toString().trim()
        val to = ends.text.toString().trim().ifEmpty { from }
        val ready = title.text.trim().length in 2..40 && isoDate.matches(from) && isoDate.matches(to) && homeWords(words.text.toString()).isNotEmpty()
        WpButton("Add date", {
            add(AdminHomeDateInput(title.text.toString().trim(), from, to, homeWords(words.text.toString())))
            listOf(title, starts, ends, words).forEach { it.clearText() }
        }, compact = true, enabled = enabled && ready, icon = WpIcons.plus)
    }
}
