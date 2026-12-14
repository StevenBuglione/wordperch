package wordperch.ui.screens.settings

import wordperch.study.providers.supports
import wordperch.study.providers.supportsDefault
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.produceState
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import wordperch.client.AiReadEntry
import wordperch.client.AiConnection
import wordperch.client.AiConnections
import wordperch.client.ApiException
import wordperch.client.CredentialSlot
import wordperch.client.LibraryAccount
import wordperch.study.providers.PersonalAccounts
import wordperch.study.providers.Provider
import wordperch.client.CredentialStatus
import wordperch.client.DisplayDevice
import wordperch.client.FeedbackInput
import wordperch.client.PairingCandidate
import wordperch.client.AgentToken
import wordperch.client.AutomationChange
import wordperch.client.AutomationCreated
import wordperch.client.AutomationDelivery
import wordperch.client.AutomationInput
import wordperch.client.AutomationList
import wordperch.client.AutomationResult
import wordperch.client.AutomationTarget
import wordperch.client.ReaderPlugin
import wordperch.client.AgentTokenCreated
import wordperch.client.ReadingAppCreated
import wordperch.client.ReadingAppPassword
import wordperch.client.ReaderSignIn
import wordperch.client.oidcStartUrl
import wordperch.client.readerSignIn
import wordperch.client.signInResultMessage
import wordperch.client.unlinkOidc
import wordperch.client.ReaderData
import wordperch.client.ShelfBook
import wordperch.client.WordPerchClient
import wordperch.study.*
import wordperch.study.providers.AccountSample
import wordperch.ui.kit.DraftPrompt
import wordperch.ui.kit.rememberDraftGuard
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpSwitch
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppBuild
import wordperch.ui.screens.AppVersion
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.hasChats
import wordperch.ui.screens.Failed
import wordperch.ui.screens.HomeRow
import wordperch.ui.screens.Load
import wordperch.ui.screens.Loaded
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.afterAMoment
import wordperch.ui.screens.presentOnChange
import wordperch.ui.screens.ToolbarButton
import wordperch.ui.screens.destinations
import wordperch.ui.screens.failure
import wordperch.ui.screens.moveTab
import wordperch.ui.screens.notebook.NotesConnection
import wordperch.ui.screens.notebook.Page
import wordperch.ui.screens.notebook.noteNotSaved
import wordperch.ui.screens.reader.ReaderLook
import wordperch.ui.screens.reader.LayoutControl
import wordperch.ui.screens.reader.PageLayout
import wordperch.ui.screens.reader.ReaderTypefaces
import wordperch.ui.screens.reader.focusSpeeds
import wordperch.ui.screens.reader.listenRates
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.reader.pageThemes
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.setup.ReadingWay
import wordperch.ui.screens.shortTyping
import wordperch.ui.screens.sizeLabel
import wordperch.ui.screens.study.StudyMotion
import wordperch.ui.tokens.Mode
import kotlin.math.roundToInt

/*
 * Settings, as the prototype lays them out: the same sections in the same order on every device (a sidebar
 * on tablet and TV, grouped rows on a phone), each a page of grouped options. Settings that follow the
 * reader live on their server; how this device looks and reads is kept on the device. Only settings the
 * app really has are listed.
 */

private const val SCALE_KEY = "reader.textScale"
private val textSizes = listOf("Small" to 0.92f, "Medium" to 1f, "Large" to 1.2f, "Larger" to 1.35f)
private val modes = listOf(Mode.DARK to "Dark", Mode.PAPER to "Paper", Mode.CONTRAST to "High contrast")
private val keepDays = listOf("7" to "7 days", "30" to "30 days", "90" to "90 days", "365" to "A year", "0" to "Until I clear it")

private class Category(val name: String, val icon: WpIcon, val summary: String?, val heading: String = name, val content: @Composable ColumnScope.() -> Unit)

/** A page inside a section, such as the AI log, opened from one of its rows. */
private class Page(val title: String, val parent: Page? = null, val content: @Composable ColumnScope.() -> Unit)

/** A choice among a few values, shown as a sheet. */
private class Pick(
    val title: String, val options: List<Pair<String, String>>, val selected: String,
    val guide: Pair<IntelligenceState, String>? = null, val choose: (String) -> Unit,
)

/** A question before something that can't be undone. */
private class Confirm(val title: String, val body: String, val action: String, val run: suspend () -> Unit)

/** What a value shows as, beside an option's label. */
private sealed interface Trailing {
    data class Value(val text: String) : Trailing
    data class Action(val label: String, val kind: ButtonKind = ButtonKind.SECONDARY, val run: () -> Unit) : Trailing
    /** The row opens something: a page, a choice or a question; [value] shows beside the chevron. */
    data class Next(val value: String? = null, val run: () -> Unit) : Trailing
    data class Toggle(val on: Boolean, val set: (Boolean) -> Unit) : Trailing
    data object None : Trailing
}

/** The open sheets and pages of Settings, shared by its rows. */
private class SettingsUi {
    val tvSection = androidx.compose.ui.focus.FocusRequester()
    var page by mutableStateOf<Page?>(null)
    var pick by mutableStateOf<Pick?>(null)
    var confirm by mutableStateOf<Confirm?>(null)
    var review by mutableStateOf<DepartureReview?>(null)
    var planInfo by mutableStateOf(false)
    var planSample by mutableStateOf(false)
    var feedback by mutableStateOf<String?>(null)
    var note by mutableStateOf<String?>(null)
    /** The secret the reader is typing in, to link or replace; never kept once the sheet closes. */
    var secretFor by mutableStateOf<CredentialSlot?>(null)
    /** Changes when a secret is linked, replaced or removed, so the list loads again. */
    var vault by mutableStateOf(0)
    /** The library whose account the reader is linking or replacing (#186), and a count that reloads Your libraries. */
    var libraryLink by mutableStateOf<LibraryAccount?>(null)
    var libraries by mutableStateOf(0)
    /** The Connect sheet for an AI account (#101), and a count that reloads the accounts after a change. */
    var ai by mutableStateOf<AiSheetRequest?>(null)
    var aiReload by mutableStateOf(0)
    /** The provider whose consent sheet is open (#17). */
    var consentFor by mutableStateOf<String?>(null)
    /** OpenRouter's free-models disclosure is open (#207), and whether it was shown on its own this visit. */
    var freeTerms by mutableStateOf(false)
    var freeTermsAsked = false

    fun beforeLeaving(model: AppModel, departure: Departure, finish: () -> Unit) {
        if (review != null) return
        val session = model.session as? Session.Reader
        val server = model.server
        val client = model.client
        if (session == null || server == null || model.isTv) return finish()
        val accounts = model.platform.accounts(server, session.profile.id)
        if (accounts == null || accounts.sampleOnly) return finish()
        review = DepartureReview(departure, accounts) { pending ->
            if (review === pending) {
                review = null
                if (model.session === session && model.client === client && model.server == server) finish()
            }
        }
    }
}

/** The reader's settings and records on their server, loaded once Settings opens. */
private class ServerSide(
    private val client: WordPerchClient?, private val display: Boolean, private val scope: CoroutineScope,
    /** Called with the reader's settings after each change the server accepted. */
    private val changed: (Map<String, String>) -> Unit = {},
) {
    var prefs by mutableStateOf<Map<String, String>>(emptyMap())
    var data by mutableStateOf<ReaderData?>(null)
    suspend fun load() {
        val c = client ?: return
        runCatching { c.preferences(display) }.onSuccess { prefs = it }
        runCatching { c.readerData(display) }.onSuccess { data = it }
    }
    operator fun get(name: String, fallback: String) = prefs[name] ?: fallback
    fun set(name: String, value: String) {
        val before = prefs
        prefs = prefs + (name to value)
        scope.launch {
            runCatching { client?.changePreferences(mapOf(name to value), display) }
                .onSuccess { if (it != null) { prefs = it; changed(it) } }.onFailure { prefs = before }
            if (name == "ask.keepDays") refresh()
        }
    }
    fun refresh() { scope.launch { runCatching { client?.readerData(display) }.getOrNull()?.let { data = it } } }
}

@Composable
fun SettingsScreen(model: AppModel) {
    val store = model.platform.store
    var scale by remember { mutableFloatStateOf(store.get(SCALE_KEY)?.toFloatOrNull() ?: 1f) }
    val size = textSizes.minBy { kotlin.math.abs(it.second - scale) }
    var devices by remember { mutableStateOf<List<DisplayDevice>?>(null) }
    val client = model.client
    val reader = model.session as? Session.Reader
    val tvSession = model.session as? Session.Display
    val scope = rememberCoroutineScope()
    val ui = remember(client, model.session, model.server) { SettingsUi() }
    // Moving between the phone and split layouts must not tear down an active
    // account flow or lose an action receipt. A new reader gets a new instance.
    val intelligence = remember(model, ui) {
        movableContentOf { IntelligenceSettings(model, ui) }
    }
    val server = remember(client) {
        ServerSide(client, tvSession != null, scope) { prefs ->
            // Alerts follow the account's notification choices: this device re-reads them and tells the server again.
            if (tvSession == null) { model.alerts.remember(prefs); model.syncAlerts() }
        }
    }
    LaunchedEffect(client, reader) {
        if (client != null && reader != null) devices = runCatching { client.devices() }.getOrNull()
    }
    LaunchedEffect(server) { server.load() }
    val reading = remember(client) { StatsHolder(client, model.platform.timeZone, tvSession != null, scope) }
    LaunchedEffect(reading) { reading.load() }
    val host = model.server?.substringAfter("://")?.substringBefore('/').orEmpty()
    val look = remember { ReaderLook(store) }
    fun setScale(v: Float) { scale = v; store.put(SCALE_KEY, v.toString()); look.scale(v) }
    val data = server.data
    val askKeep = keepDays.firstOrNull { it.first == server["ask.keepDays", "90"] }?.second ?: "90 days"

    val categories = buildList {
        add(Category("Reading", WpIcons.bookOpen, "${look.pace} words a minute") {
            Preview(look, scale)
            Group("Display", "Defaults on this device. A book with its own display settings keeps them.") {
                Option("App theme", Trailing.None) { WpSegmented(modes.map { it.second }, modes.indexOfFirst { it.first == model.mode }, { model.setTheme(modes[it].first) }) }
                Option("Text size", Trailing.None, "How large book text is in the reader.") {
                    WpSegmented(textSizes.map { it.first }, textSizes.indexOf(size), { setScale(textSizes[it].second) })
                }
                // One pace for every "min left" and "h left" on this device; Focus and Listen keep their own (#181).
                Option("Reading speed", Trailing.Next("${model.readingSpeed} words a minute") {
                    ui.pick = Pick("Reading speed", wordperch.ui.screens.reader.ReadingSpeed.choices.map { "$it" to "$it words a minute" },
                        "${model.readingSpeed}") { model.readingSpeed(it.toInt()) }
                }, "How fast you usually read. Time left in Page, Home, the book page and Contents follows it.")
                // The bar is the line alone by default; its numbers are a tap away and in Contents (#73).
                Option("Show progress in the player", Trailing.Toggle(model.style.value.playerProgress) {
                    model.style.apply(model.style.value.copy(playerProgress = it))
                }, if (wp.isTv) "Adds the chapter's share and time left beside the progress line. Press down to it for the chapter and the book."
                    else "Adds the chapter's share and time left beside the progress line. Tap the line for the chapter and the book.")
                if (!wp.isTv) {
                    var way by remember { mutableStateOf(ReadingWay.of(model)) }
                    Option("How you like to read", Trailing.None, "Page opens for reading. Focus and Listen wait for Play.") {
                        WpSegmented(ReadingWay.ways.map { it.second }, ReadingWay.ways.indexOfFirst { it.first == way }, {
                            way = ReadingWay.ways[it].first; store.put(ReadingWay.KEY, way)
                        })
                    }
                }
            }
            Group("The page") {
                Option("Page", Trailing.None, "The reader's page colour, also in its Display sheet.") {
                    WpSegmented(pageThemes.map { it.label }, pageThemes.indexOf(look.theme), { look.theme(pageThemes[it]) })
                }
                TypefaceOption(look, ui)
                // Book keeps how the book is set; each control changes only itself. Display in a book has a custom value too (#144).
                for (control in PageLayout.all) LayoutOption(look, control, ui)
                Option("Alignment", Trailing.None) { WpSegmented(listOf("Left", "Justified"), if (look.justify) 1 else 0, { look.justify(it == 1) }) }
                if (model.platform.hyphenation) Option("Hyphenation", Trailing.Toggle(look.hyphens) { look.hyphens(it) }, "Breaks long words at line ends.")
            }
            Group("Fonts", "Read in typefaces of your own, on every device you use.") {
                val fonts = ReaderTypefaces.fonts
                LaunchedEffect(client) { ReaderTypefaces.refresh(model, tvSession != null) }
                Option("Your fonts", Trailing.Next(fonts?.let { fontCount(it) } ?: "") { ui.page = Page("Your fonts") { YourFonts(model, ui, look) } })
            }
            Group("Home", "Only on this ${if (wp.isTv) "TV" else "device"}. A row with nothing in it stays out of the way on its own.") {
                for (row in model.homeRows) Option(row.label, Trailing.Toggle(row.shown) { on ->
                    model.arrangeHome(model.homeRows.map { if (it.id == row.id) it.copy(shown = on) else it })
                })
            }
            Group(null, "Choose a row to put it first. Do it again to build the order you want.") {
                Option("Order of rows", Trailing.Next(model.homeRows.filter { it.shown }.joinToString(", ") { it.label }.ifEmpty { "No rows" }) {
                    ui.pick = Pick("Put first", model.homeRows.map { it.id to it.label }, model.homeRows.first().id) { id ->
                        val chosen = model.homeRows.first { it.id == id }
                        model.arrangeHome(listOf(chosen) + model.homeRows.filter { it.id != id })
                    }
                })
                Option("Back to the usual order", Trailing.Action("Reset", run = { model.arrangeHome(HomeRow.read(null)) }))
            }
            Group("Focus", "Focus shows the book a few words at a time, from where you are.") {
                Option("Pace", Trailing.Next("${look.pace} words a minute") {
                    ui.pick = Pick("Pace", look.speeds.map { "$it" to "$it words a minute" }, "${look.pace}") { look.pace(it.toInt()) }
                })
                Option("Words at a time", Trailing.None) { WpSegmented(listOf("1", "2", "3"), look.focusWords - 1, { look.focusWords(it + 1) }) }
                Option("Pause at punctuation", Trailing.Toggle(look.focusPause) { look.focusPause(it) }, "Lingers at commas and the ends of sentences.")
            }
        })
        add(Category("Personalize", WpIcons.layoutGrid, "Navigation, player and notes") {
            val style = model.style.value
            val change = model.style::apply
            val startOptions = listOf("home" to "Home", "library" to "Library", "notebook" to "Notes")
            TabPreview(style, model.hasChats)
            Group("Navigation") {
                Option("Open on", Trailing.Next(startOptions.firstOrNull { it.first == style.start }?.second ?: "Home") {
                    ui.pick = Pick("Open on", startOptions, style.start) { change(style.copy(start = it)) }
                })
                Option("Show labels", Trailing.Toggle(style.labels) { change(style.copy(labels = it)) })
                Option("Arrange tabs", Trailing.Next { ui.page = Page("Arrange tabs") { ArrangeTabs(model) } })
                if (wp.isPhone) {
                    Option("Resume in the tab bar", Trailing.Toggle(style.resume) { change(style.copy(resume = it)) })
                    if (style.resume && model.canAsk) Option("Ask beside Resume", Trailing.Toggle(style.ask) { change(style.copy(ask = it)) })
                } else {
                    Option("Series and Authors", Trailing.Toggle(style.libraryTabs) { change(style.copy(libraryTabs = it)) })
                    if (model.canAsk) Option("Ask shortcut", Trailing.Toggle(style.ask) { change(style.copy(ask = it)) })
                }
            }
            Group("Player") {
                PlayerPreview(style)
                Option("Compact controls", Trailing.Toggle(style.compactPlayer) { change(style.copy(compactPlayer = it)) })
                if (!style.compactPlayer) Option("Show cover", Trailing.Toggle(style.playerArt) { change(style.copy(playerArt = it)) })
                Option("Sentence when paused", Trailing.Toggle(style.sentence) { change(style.copy(sentence = it)) })
                Option("Ambient cover colors", Trailing.Toggle(style.ambient) { change(style.copy(ambient = it)) })
            }
            Group("Notes") {
                Option("Sort by", Trailing.Next(style.noteOrder.label) {
                    ui.pick = Pick("Sort by", NoteOrder.entries.map { it.name to it.label }, style.noteOrder.name) {
                        change(style.copy(noteOrder = NoteOrder.valueOf(it)))
                    }
                })
                Option("Compact list", Trailing.Toggle(style.compactNotes) { change(style.copy(compactNotes = it)) })
                Option("Related notes", Trailing.Toggle(style.connections) { change(style.copy(connections = it)) })
            }
            Group("On this device") {
                Option("Reset personalization", Trailing.Next {
                    ui.confirm = Confirm("Reset personalization?", "Restore navigation, player and note layout defaults on this device. Your notes and pins stay.", "Reset") {
                        change(Appearance())
                    }
                })
            }
        })
        // Intelligence, Ask and X-Ray settings only matter while the owner lets this reader use them.
        val asks = model.canAsk
        if (asks) add(Category("Intelligence", WpIcons.sparkles, if (tvSession != null) "On this server" else "Models and privacy") {
            intelligence()
        })
        add(Category(if (asks) "Voice and Ask" else "Voice", WpIcons.mic, null) {
            var rate by remember { mutableStateOf(store.get("listen.rate")?.toFloatOrNull()?.takeIf { it in listenRates } ?: 1.0f) }
            val speaker = model.platform.speaker
            var speaking by remember { mutableStateOf(false) }
            var failed by remember { mutableStateOf(false) }
            DisposableEffect(speaker) { onDispose { if (speaking) speaker?.stop() } }
            Group("Listen", if (asks) "Choose a voice in Listen. You can always type a question in Ask." else "Choose a voice in Listen.") {
                if (speaker == null || speaker.unavailable || failed)
                    Option("Speech unavailable", Trailing.None, "Check that a voice is installed on this device.")
                else Option("Voice sample", Trailing.Action(if (speaking) "Stop" else "Play") {
                    if (speaking) { speaking = false; speaker.stop() }
                    else {
                        speaking = true
                        speaker.speak("The quiet hour before anyone else was awake was the best time to read.",
                            rate, store.get("listen.voice"), deviceOnly = false, onWord = { _, _ -> }) { complete ->
                            failed = speaking && !complete
                            speaking = false
                        }
                    }
                })
                Option("Speed", Trailing.Next(speedLabel(rate)) {
                    ui.pick = Pick("Speed", listenRates.map { "$it" to speedLabel(it) }, "$rate") { store.put("listen.rate", it); rate = it.toFloat() }
                })
            }
            if (asks) Group("Ask", "Answers use only the chapters you have read. The answers themselves are never kept.") {
                Option("Speak a question", Trailing.Value(if (model.platform.canListen) "Mic ready" else "Type instead"),
                    if (model.platform.canListen) "Tap the mic anywhere to ask out loud." else "This device has no speech input.")
                Option("Keep Ask history for", Trailing.Next(askKeep) {
                    ui.pick = Pick("Keep Ask history for", keepDays, server["ask.keepDays", "90"]) { server.set("ask.keepDays", it) }
                })
                if (reader != null) Option("Clear Ask history", Trailing.Next(data?.let { plural(it.asks, "question") }) {
                    ui.confirm = Confirm("Clear Ask history?", "This removes your questions and completed model activity from your server. Your notes stay.", "Clear") {
                        client?.clearAskHistory(); server.refresh()
                    }
                })
            }
        })
        add(Category("Notes and export", WpIcons.notebookPen, data?.let { count(it.notes + it.highlights) }) {
            Group("On ${model.serverName}") {
                Option("Notes", Trailing.Value(data?.notes?.let(::count) ?: "…"))
                Option("Highlights", Trailing.Value(data?.highlights?.let(::count) ?: "…"))
                Option("Open your Notebook", Trailing.Next { model.tab("notebook") })
            }
            if (reader != null) Group("Take it with you") {
                ExportOption(model, client, ui, scope)
                if (model.platform.canPickFiles && model.permissions.upload) Option("Import a WordPerch export", Trailing.Action("Import") { importAll(model, client, ui, scope) },
                    "Puts back notes, bookmarks, places and marks. Nothing already here changes.")
            }
        })
        if (asks) add(Category("X-Ray and spoilers", WpIcons.scanText, null) {
            Group("Spoilers", "WordPerch never shows what comes after your place in a book.") {
                Option("X-Ray", Trailing.Value("Up to your chapter"), "People, places and recaps appear once you reach them.")
                Option("Ask", Trailing.Value("Up to your chapter"), "Answers draw only on the pages you have read.")
            }
            Group("Your server's AI") {
                Option("What your server's AI read", Trailing.Next { ui.page = Page("What your server's AI read") { AiLog(model, client, tvSession != null) } })
            }
        })
        when (val session = model.session) {
            is Session.Display -> add(Category("This TV", WpIcons.tv, "Paired") {
                Group("This TV") {
                    Option(session.device.name, Trailing.Action("Unpair") { model.signOut() }, "Paired with a reader's account. Unpairing removes this TV's access.")
                }
            })
            is Session.Reader -> add(Category("Devices", WpIcons.monitorSmartphone, devices?.size?.toString()) {
                Group("Paired TVs") {
                    val list = devices
                    when {
                        list == null -> Option("Checking your TVs…", Trailing.None)
                        list.isEmpty() -> Option("No TVs yet", Trailing.None, "Pair one below to show your library on the big screen.")
                        else -> list.forEach { device ->
                            Option(device.name, Trailing.Next("Remote") { model.open(Route.Remote(device.id, device.name)) },
                                "Paired  ·  Control playback, turn pages or save a note.")
                        }
                    }
                }
                if (!devices.isNullOrEmpty()) Group("Manage access") {
                    devices.orEmpty().forEach { device ->
                        Option(device.name, Trailing.Action("Unpair", ButtonKind.DIMMED) {
                            ui.confirm = Confirm("Unpair ${device.name}?", "This TV will lose access to your library until you pair it again.", "Unpair") {
                                checkNotNull(client).removeDevice(device.id)
                                devices = devices?.filterNot { it.id == device.id }
                            }
                        })
                    }
                }
                Group("Connect a TV") {
                    // The TV joins the list once it has collected its approval, a moment after this; look again until it's there.
                    ApprovePairing(model) {
                        client?.let { c ->
                            val before = devices?.size ?: 0
                            scope.launch {
                                repeat(10) {
                                    devices = runCatching { c.devices() }.getOrNull() ?: devices
                                    if ((devices?.size ?: 0) > before) return@launch
                                    kotlinx.coroutines.delay(1500)
                                }
                            }
                        }
                    }
                }
            })
            null -> Unit
        }
        add(Category("Notifications", WpIcons.bell, "Inbox") {
            val alerts = model.alerts
            val here = deviceWord()
            val delivery = when {
                !model.platform.canAlert || !alerts.enabled -> "Alerts are off on this $here. Check your Inbox for updates."
                else -> "Alerts are on for this $here and follow your delivery and quiet hours choices."
            }
            Group("Inbox") {
                Option("Open your Inbox", Trailing.Next(model.inboxUnread.takeIf { it > 0 }?.let { "$it new" }) { model.tab("inbox") }, delivery)
            }
            Group("What reaches you", "Inbox only keeps news without an alert. Off doesn't keep it at all. The app icon never shows a count.") {
                for ((kind, label, _) in alerts.kinds) {
                    val key = "notify.$kind"
                    val value = server[key, "inbox"]
                    Option(label, Trailing.Next(alerts.routeChoices.first { it.first == value }.second) {
                        ui.pick = Pick(label, alerts.routeChoices, value) { server.set(key, it) }
                    })
                }
                val reminder = server["notify.reminder", "off"]
                Option("Reading reminder", Trailing.Next(alerts.reminderChoices.first { it.first == reminder }.second.let {
                    if (reminder == "off") it else "$it, phones and tablets"
                }) {
                    ui.pick = Pick("Reading reminder", alerts.reminderChoices, reminder) { server.set("notify.reminder", it) }
                }, "A nudge each day on your phones and tablets, skipped on days you've already read.")
            }
            Group("Quiet") {
                val quiet = server["notify.quiet", "22-7"]
                Option("Quiet hours", Trailing.Next(alerts.quietChoices.first { it.first == quiet }.second) {
                    ui.pick = Pick("Quiet hours", alerts.quietChoices, quiet) { server.set("notify.quiet", it) }
                }, "By each device's own clock. Everything waits in your Inbox until they end.")
                Option("Hold alerts while I'm reading", Trailing.Toggle(server["notify.whileReading", "hold"] == "hold") { on ->
                    server.set("notify.whileReading", if (on) "hold" else "alert")
                }, "Nothing interrupts a session, on any device. It waits until you stop.")
            }
            if (model.platform.canAlert) Group("On this device", alerts.closedLine(here)) {
                Option("Alerts on this $here", Trailing.Toggle(alerts.enabled) { on ->
                    scope.launch {
                        if (!alerts.enable(on)) ui.note = "Alerts are off for WordPerch in this $here's settings. Turn them on there first."
                        else model.client?.let { alerts.sync(it) }
                    }
                })
                if (alerts.closed == "on") Option("Send a test alert", Trailing.Next(null) {
                    scope.launch {
                        val sent = model.client?.let { alerts.test(it) } == true
                        ui.note = if (sent) "Sent. It should arrive in a moment, even if you close WordPerch."
                            else "Your server couldn't send it. Alerts still work while WordPerch is open."
                    }
                }, "Checks that news reaches this $here while WordPerch is closed.")
            } else Group("On this device") {
                Option(if (wp.isTv) "This TV doesn't alert" else "Alerts", Trailing.None,
                    if (wp.isTv) "Nothing interrupts what's on the screen. News waits in your Inbox." else "This device can't show alerts. News waits in your Inbox.")
            }
        })
        add(Category("Accessibility", WpIcons.accessibility, listOfNotNull(
            "High contrast".takeIf { model.mode == Mode.CONTRAST }, "Larger text".takeIf { scale > 1.01f }, "Bold text".takeIf { model.boldText },
        ).joinToString(", ").ifEmpty { null }) {
            Preview(look, scale)
            Group("Text") {
                Option("Text size", Trailing.None) { WpSegmented(textSizes.map { it.first }, textSizes.indexOf(size), { setScale(textSizes[it].second) }) }
                Option("Bold text", Trailing.Toggle(model.boldText) { model.boldText(it) }, "Every word on screen a step heavier.")
            }
            Group("Reading text") {
                TypefaceOption(look, ui, "Reading font")
                LayoutOption(look, PageLayout.lineSpacing, ui)
                LayoutOption(look, PageLayout.letters, ui)
                LayoutOption(look, PageLayout.words, ui)
            }
            Group("Seeing and motion") {
                Option("Increase contrast", Trailing.Toggle(model.mode == Mode.CONTRAST) { model.setTheme(if (it) Mode.CONTRAST else Mode.DARK) },
                    "Pure black and white, with stronger outlines.")
                Option("Reduce transparency", Trailing.Toggle(model.access.solid) { model.access(model.access.copy(solid = it)) },
                    "Bars, menus and the dimming behind sheets are solid.")
                Option("Focus ring", Trailing.None, "The outline around what the keyboard or remote is on.") {
                    WpSegmented(listOf("Standard", "Bold"), if (model.access.boldRing) 1 else 0, { model.access(model.access.copy(boldRing = it == 1)) })
                }
                if (model.systemReduceMotion) Option("Reduce motion", Trailing.Value("On"),
                    "Your device is reducing motion. Your WordPerch preference is saved.")
                else Option("Reduce motion", Trailing.Toggle(model.reduceMotion) { model.reduceMotion(it) },
                    "Buttons and loading rows stay still.")
            }
            Group("Focus and Listen") {
                Option("Words at a time", Trailing.None) { WpSegmented(listOf("1", "2", "3"), look.focusWords - 1, { look.focusWords(it + 1) }) }
                Option("Top speed", Trailing.Next("${look.top} words a minute") {
                    ui.pick = Pick("Top speed", focusSpeeds.map { "$it" to "$it words a minute" }, "${look.top}") { look.top(it.toInt()) }
                }, "Focus never goes faster than this.")
                Option("Words follow the voice", Trailing.Toggle(model.followVoice) { model.followVoice(it) },
                    "When Listen reads, each word is marked as it's said.")
            }
            Group("Screen reader") {
                Option("Detail", Trailing.None, "Full reads out the words you highlighted, not just that a paragraph has one.") {
                    WpSegmented(listOf("Brief", "Full"), if (model.access.fullDetail) 1 else 0, { model.access(model.access.copy(fullDetail = it == 1)) })
                }
            }
        })
        add(Category("Library and server", WpIcons.server, model.serverName) {
            Group("Server") {
                Option("Your server", Trailing.Value(model.serverName), "WordPerch on your own server, reading from your Kavita library. At $host.")
                // Server admin lives in the browser; its owner signs in there with the server's recovery code.
                if (model.platform.canAdminister) Option("Server admin", Trailing.Next { model.open(Route.Admin()) },
                    "For your server's owner: readers, libraries, plugins and AI.")
            }
            SavedHere(model, ui)
            // Libraries beside the server's own where each reader links their own account (#186). Not on a TV.
            if (reader != null && !wp.isTv) YourLibraries(model, ui)
            // A series shows the volumes the reader's library lacks (#136), unless they'd rather not see them. On every device.
            Group("Series") {
                Option("Hide missing volumes", Trailing.Toggle(server["library.missingVolumes", "show"] == "hide") { on ->
                    server.set("library.missingVolumes", if (on) "hide" else "show")
                }, "Leave out the books in a series that your library doesn't have, and stop saying which ones reading on skips.")
            }
            // Other e-reader apps read this reader's library over OPDS (#129). Made from a reader's own sign-in, never on a TV.
            if (reader != null && !wp.isTv) Group("Other reading apps", "Other apps don't sync your place with WordPerch.") {
                Option("Reading apps", Trailing.Next { ui.page = Page("Reading apps") { ReadingApps(model, ui) } },
                    "Browse and download your books in another e-reader app with its own password.")
            }
            // Plugins the owner approved from a registry run for a reader only once they turn them on (#95). Not on a TV.
            if (reader != null && !wp.isTv) Group("Your plugins") {
                Option("Plugins", Trailing.Next { ui.page = Page("Plugins") { ReaderPlugins(model, ui) } },
                    "Turn on, just for you, the plugins your server's owner allowed.")
            }
            // Each plugin with a settings view gets its own page here (#107), drawn from the plugin's data with the kit.
            PluginPages(model, ui)
            // The reader's automations send what they do to their notes app, Readwise, a webhook or a plugin (#108). Not on a TV.
            if (reader != null && !wp.isTv) Group("Your automations", "Only what you choose is sent, and never text from books you keep private.") {
                Option("Automations", Trailing.Next { ui.page = Page("Automations") { Automations(model, ui) } },
                    "Send highlights, notes and finished books to an Obsidian folder, Readwise, a webhook or a plugin.")
            }
            // The reader's own AI agents reach the library over MCP (#109), each with a token. Never made on a TV.
            if (reader != null && !wp.isTv && model.permissions.intelligence) Group("Your AI agents", "Agents read only what you can, and quote only what you've read.") {
                Option("AI agents", Trailing.Next { ui.page = Page("AI agents") { AgentTokens(model, ui) } },
                    "Let an AI app you use, such as Claude Desktop, look up your books, notes and reading.")
            }
            // The reader's own scripts reach the library over the API with a scoped key (#149). Never made on a TV.
            if (reader != null && !wp.isTv) Group("Your scripts", "A key reaches only what you choose, and every request is logged.") {
                Option("API keys", Trailing.Next { ui.page = Page("API keys") { ApiKeys(model, ui) } },
                    "Let your own scripts read your library, notes and progress, or add notes.")
            }
            Group("Connection") {
                Option("Use a different server", Trailing.Action("Change", ButtonKind.DIMMED) {
                    ui.beforeLeaving(model, Departure.CHANGE_SERVER) {
                        ui.confirm = Confirm("Change server?", "This signs you out of ${model.serverName} on this device. Your library stays on that server.", "Change") {
                            model.forgetServer()
                        }
                    }
                }, "Signs this device out of the current server.")
            }
        })
        add(Category("Privacy", WpIcons.shieldCheck, "What the AI read") {
            YourData(model, client, data, askKeep, server, ui, scope, reader != null)
        })
        add(Category("Connected accounts", WpIcons.link, "Kavita") {
            ServerAccounts(model, ui)
        })
        if (reader != null) add(Category("Account", WpIcons.user, null) {
            Group("Account") {
                Option(reader.profile.name, Trailing.Action("Sign out", ButtonKind.SECONDARY) {
                    ui.beforeLeaving(model, Departure.SIGN_OUT) { model.signOut() }
                }, "Signed in with your Kavita account.")
            }
            if (model.platform.canBrowserSignIn) ProviderSignIn(model, client)
            Group("Remove profile", "Deletion removes your WordPerch notes and reading history across devices. Your Kavita account and books stay.") {
                Option("Delete my profile", Trailing.Next { deleteProfile(model, client, ui) }, "Review what will be deleted.", danger = true)
            }
        })
        // A TV holds no reader sign-in of its own: its Account says whose library it shows, and how to change that.
        if (reader == null && model.session is Session.Display) add(Category("Account", WpIcons.user, null) {
            Group("Account") {
                Option(model.readerName?.takeIf { it.isNotBlank() } ?: "The reader who paired this TV",
                    Trailing.Value("Shown here"), "This TV shows this reader's library, place and notes. It can't change them.")
                Option("Show someone else's library", Trailing.Action("Pair again", ButtonKind.SECONDARY) { model.signOut() },
                    "Unpairs this TV, then shows a new code for another reader to approve from their phone.")
            }
        })
        add(Category("About", WpIcons.circleQuestionMark, AppVersion, heading = "Help and about") {
            Group("Explore WordPerch") {
                Option("Ask about your book", Trailing.Next { ui.page = Page("Explore WordPerch") { NewFeatures(model) } }, "Answers stop at your chapter.")
                // Search in book is on phone, tablet and web; a remote has no good way to type a search.
                if (!wp.isTv) Option("Search in book", Trailing.Next { ui.page = Page("Explore WordPerch") { FeatureGuide() } }, "Find any words in the book you're reading.")
                Option("Feature guide", Trailing.Next { ui.page = Page("Feature guide") { FeatureGuide() } }, "Reading and study tools at a glance.")
            }
            Group("Help") {
                Option("Getting started", Trailing.Next { ui.page = Page("Getting started") { GettingStarted(model) } }, "About 5 minutes.")
                when {
                    wp.isTv -> Option("Your remote", Trailing.Next { ui.page = Page("Your remote") { HowTo(remoteHelp) } })
                    wp.device == wordperch.ui.tokens.Device.WEB -> Option("Keyboard shortcuts", Trailing.Next { ui.page = Page("Keyboard shortcuts") { HowTo(keyHelp) } })
                    else -> Option("Gestures", Trailing.Next { ui.page = Page("Gestures") { HowTo(touchHelp) } })
                }
            }
            Group("Feedback") {
                Option("Tell your server's admin", Trailing.Next { ui.feedback = "idea" }, "Requests, problems and ideas. Only your admin sees it.")
                Option("Report a problem with a book", Trailing.Next { ui.note = "Open the book, choose More, then Report a problem with this book." },
                    "Wrong cover, missing pages, a bad match.")
            }
            Group("WordPerch") {
                val release = key(client) { rememberLoad { client?.release() } }
                val line = versionLine(AppBuild, AppVersion, (release.state as? Load.Ready)?.value, wp.device)
                Option("Version", Trailing.Value(line.value), line.detail)
                // A TV has no browser to open the page in.
                if (!wp.isTv && client != null) Option("Release notes", Trailing.Next {
                    model.platform.openUrl(client.releaseNotesUrl())
                }, "What changed in each release.")
                Option("Connected to", Trailing.Value(host))
            }
            // Long-running work on the server (#150), read-only: the owner steers it from the admin in a browser.
            Group("On your server") { ServerWork(model) }
        })
        if (reader != null || tvSession != null) add(Category(YOUR_READING, WpIcons.history, reading.summary(), heading = "Your reading") {
            YourReading(model, client, reading, ui)
        })
    }
    val phone = wp.isPhone
    val fromExplanation = model.fromExplanation
    var chosen by remember(fromExplanation) {
        mutableStateOf(when {
            fromExplanation -> categories.indexOfFirst { it.name == "Intelligence" }.takeIf { it >= 0 }
            phone -> null
            else -> 0
        })
    }
    val explanation: (() -> Unit)? = if (fromExplanation) ({ model.back() }) else null
    val name = reader?.profile?.name ?: model.readerName.orEmpty()
    val choose: (Int?) -> Unit = { chosen = it; ui.page = null }
    // Back (or Escape) closes what's open first: a sheet (its own Back layer, see Overlays), then a phone's section page.
    DisposableEffect(ui, phone, fromExplanation) {
        model.backStep = {
            when {
                ui.page != null -> { ui.page = ui.page?.parent; true }
                phone && chosen != null && !fromExplanation -> { choose(null); true }
                else -> false
            }
        }
        model.backStepWants = { ui.page != null || phone && chosen != null && !fromExplanation }
        onDispose { model.backStep = null; model.backStepWants = null }
    }
    LaunchedEffect(chosen) { model.settingsSection = chosen?.let { categories.getOrNull(it)?.name } }
    DisposableEffect(Unit) { onDispose { model.settingsSection = null } }
    LaunchedEffect(model.requestedSettingsSection) {
        val asked = model.requestedSettingsSection ?: return@LaunchedEffect
        model.requestedSettingsSection = null
        if (asked.isBlank()) {
            choose(if (phone) null else 0)
            return@LaunchedEffect
        }
        // A section by its name or the start of it ("voice", "Privacy", "xray"), as web addresses and tours give it.
        fun norm(s: String) = s.lowercase().filter { it.isLetter() }
        val want = norm(when {
            asked.equals("accounts", true) -> "connected accounts"
            asked.equals("stats", true) || asked.equals("goals", true) -> YOUR_READING
            else -> asked
        })
        (categories.indexOfFirst { norm(it.name) == want }.takeIf { it >= 0 }
            ?: categories.indexOfFirst { norm(it.name).startsWith(want) }.takeIf { it >= 0 })?.let(choose)
    }
    val review = ui.review
    val surface = Modifier.presentOnChange(chosen, ui.page, review, review?.items, review?.selected, ui.confirm)
    BoxWithConstraints(surface.fillMaxSize()) {
        if (wp.isTv) {
            TvSettings(categories, chosen ?: 0, { choose(it) }, ui, model.serverName)
        } else {
            // A tablet taskbar can draw its buttons above the reported inset. Keep the outer
            // margin outside both scroll viewports, including after resizing an open phone page.
            val margin = if (minOf(maxWidth, maxHeight) >= 600.dp) 40.dp else 0.dp
            val covered = ui.review != null || ui.confirm != null
            Box(Modifier.fillMaxSize().windowInsetsPadding(LocalSafeInsets.current ?: WindowInsets.safeDrawing)
                .then(if (covered) Modifier.clearAndSetSemantics { }.focusProperties { canFocus = false } else Modifier)
                .padding(bottom = margin)) {
                if (phone) PhoneSettings(categories, chosen, choose, name, ui, explanation) { model.tab("home") }
                else TabletSettings(categories, chosen ?: 0, { choose(it) }, name, ui, explanation)
            }
        }
        Overlays(ui, model, client, tvSession != null)
    }
}

/** A private build may supply a local voice preview. Ordinary clients have no voice bridge. */
val LocalVoicePreview = androidx.compose.runtime.staticCompositionLocalOf<(@Composable (WordPerchClient, String, () -> Unit) -> Unit)?> { null }

/* The accounts and keys the reader keeps on their server (#91): one row per secret, never its value or handle. */

internal fun CredentialStatus.stateLabel() = when (state) {
    "needs_relink" -> "Needs relinking"
    "expired" -> "Expired"
    else -> "Linked"
}

@OptIn(kotlin.time.ExperimentalTime::class)
private fun nowSeconds() = kotlin.time.Clock.System.now().epochSeconds

/** When a secret was last used, as "5 min ago"; null when it never was. */
internal fun usedAgo(at: Long?, now: Long = nowSeconds()): String? {
    if (at == null) return null
    val s = (now - at).coerceAtLeast(0)
    return when {
        s < 60 -> "just now"
        s < 3600 -> "${s / 60} min ago"
        s < 86_400 -> "${s / 3600} h ago"
        s < 2 * 86_400 -> "yesterday"
        else -> "${s / 86_400} days ago"
    }
}

/** A row's second line: "Linked · Last used 5 min ago". */
internal fun CredentialStatus.summary(now: Long = nowSeconds()) =
    "${stateLabel()} · ${usedAgo(lastUsedAt, now)?.let { "Last used $it" } ?: "Not used yet"}"

/** What the reader is told a secret is for, on its page and when they type it in. */
private fun CredentialSlot.purpose() = when (provider) {
    "kavita" -> "WordPerch reads your library as you with your Kavita Auth Key. You'll find it in Kavita under Settings, Account."
    "openrouter" -> "WordPerch uses your OpenRouter key only for your own requests. Create one in your OpenRouter account."
    "openai" -> "WordPerch uses your OpenAI API key only for your own requests. Create one in your OpenAI account."
    "codex" -> "Codex's own sign-in keeps this for you. To change it, sign in to Codex again under Intelligence."
    else -> "WordPerch uses this only on your behalf."
}

private fun CredentialStatus.slot() = CredentialSlot(kind, provider, method, title)

/** Providers that send passages off this server on the reader's own key, so ask first (#17). */
internal val CONSENT_PROVIDERS = setOf("openrouter", "openai")

/**
 * Whether a key needs the reader's approval with spend limits now (#17). OpenRouter's Free models only spends nothing
 * and asks only for the free models' terms (#157, #207); the approval waits until the reader turns it off.
 */
internal suspend fun needsKeyApproval(client: WordPerchClient, provider: String, readerId: String?): Boolean = runCatching {
    provider in CONSENT_PROVIDERS &&
        !(provider == "openrouter" && client.intelligence(false, null, readerId).settings.openRouterFreeOnly) &&
        client.consentTerms(provider).consent == null
}.getOrDefault(false)

/** Whether the reader allowed this key to be used, and their spend limits, on the key's own page. */
@Composable
private fun ConsentRow(client: WordPerchClient, ui: SettingsUi, provider: String) {
    val loaded = rememberLoad(client, provider, ui.consentFor, ui.vault) { client.consentTerms(provider) }
    val terms = (loaded.state as? Load.Ready)?.value
    val given = terms?.consent
    val detail = when {
        terms == null -> null
        given == null -> "WordPerch sends nothing with this key until you allow it."
        given.perTask != null && given.daily != null ->
            "Up to ${wordperch.study.spendText(given.perTask!!, given.currency)} a request, ${wordperch.study.spendText(given.daily!!, given.currency)} a day."
        else -> "Set a spending limit on your ${terms.label} account."
    }
    Group(null) {
        Option("Sending your text", if (terms == null) Trailing.None
            else Trailing.Next { ui.consentFor = provider }, detail ?: if (loaded.state is Load.Failed) "Couldn't check. Try again later." else "Checking…")
    }
}

@Composable
private fun ConsentOverlay(model: AppModel, client: WordPerchClient, ui: SettingsUi, provider: String, modifier: Modifier) {
    val scope = rememberCoroutineScope()
    val loaded = rememberLoad(client, provider) { client.consentTerms(provider) }
    var busy by remember(provider) { mutableStateOf(false) }
    var message by remember(provider) { mutableStateOf<String?>(null) }
    val close = { if (!busy) ui.consentFor = null }
    when (val state = loaded.state) {
        is Load.Ready -> ProviderConsentSheet(state.value, busy, message,
            onAccept = { change ->
                busy = true
                scope.launch {
                    runCatching { client.allowProvider(provider, change) }
                        .onSuccess { ui.consentFor = null; ui.vault++; ui.note = if (state.value.consent == null) "Allowed." else "Limits saved." }
                        .onFailure { e ->
                            message = when ((e as? ApiException)?.code) {
                                "intelligence_conflict" -> "This changed on another device. Close this and open it again."
                                else -> failure(e).message
                            }
                        }
                    busy = false
                }
            },
            onWithdraw = {
                busy = true
                scope.launch {
                    runCatching { client.withdrawProvider(provider) }
                        .onSuccess { ui.consentFor = null; ui.vault++; ui.note = "WordPerch won't send anything with this key." }
                        .onFailure { e -> message = failure(e).message }
                    busy = false
                }
            },
            onDismiss = close, openUrl = { model.platform.openUrl(it) }, modifier = modifier)
        is Load.Failed -> WpSheet("Couldn't check", modifier, onDismiss = close) {
            WpText(state.message, if (wp.isTv) 22f else 15f, wp.colors.text2, Modifier.fillMaxWidth())
            WpButton("Try again", { loaded.retry() }, Modifier.fillMaxWidth())
        }
        is Load.Loading -> WpSheet("Checking…", modifier, onDismiss = close) { wordperch.ui.kit.WpSkeleton(Modifier.fillMaxWidth().height(120.dp)) }
    }
}

@Composable
private fun ServerAccounts(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val tv = model.isTv
    val display = model.session is Session.Display
    val loaded = rememberLoad(client, display, ui.vault) { client.credentials(display) }
    // AI accounts are one list under Intelligence (#27), and other libraries' under Library and server (#186); this page
    // keeps Kavita's.
    fun shown(kind: String, provider: String) = kind == "library" && !provider.startsWith("member-")
    val footer = when {
        tv -> "Manage on your phone or the web."
        model.canAsk -> "Your server keeps these encrypted and never shows them again, to you or its owner. AI accounts are under Intelligence."
        else -> "Your server keeps these encrypted and never shows them again, to you or its owner."
    }
    Group("On your server", footer) {
        when (val state = loaded.state) {
            is Load.Loading -> Option("Loading…", Trailing.None)
            is Load.Failed -> Option(state.message, if (tv) Trailing.None else Trailing.Action("Try again") { loaded.retry() })
            is Load.Ready -> {
                val list = state.value
                list.credentials.filter { shown(it.kind, it.provider) }.forEach { secret ->
                    val detail = secret.summary()
                    if (tv) Option(secret.title, Trailing.None, detail)
                    else Option(secret.title, Trailing.Next {
                        ui.page = Page(secret.title) {
                            // A slot only its provider's own sign-in writes, such as Codex's, can't be pasted into.
                            CredentialPage(model, ui, secret, replaceable = list.slots.any { it.kind == secret.kind && it.provider == secret.provider })
                        }
                    }, detail)
                }
                if (!tv) list.slots.filter { slot -> shown(slot.kind, slot.provider) && list.credentials.none { it.kind == slot.kind && it.provider == slot.provider } }
                    .forEach { slot -> Option(slot.title, Trailing.Action("Link") { ui.secretFor = slot }, "Not linked") }
            }
        }
    }
}

/**
 * Your libraries (#186): the other libraries where the owner lets each reader link their own account. What that account
 * sees there is what shows, and only for this reader. Hidden on a server with none, or one from before them.
 */
@Composable
private fun YourLibraries(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val loaded = rememberLoad(client, ui.libraries) {
        try { client.libraryAccounts() } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Exception) { emptyList() }
    }
    val list = (loaded.state as? Load.Ready)?.value.orEmpty()
    if (list.isEmpty()) return
    Group("Your libraries", "Books from these libraries show only for you, as your account there allows.") {
        list.forEach { library ->
            when (library.state) {
                "linked" -> Option(library.name, Trailing.Next { ui.page = Page(library.name) { LibraryAccountPage(model, ui, library) } },
                    library.account?.let { "Linked as $it" } ?: "Linked")
                "needs_relink" -> Option(library.name, Trailing.Action("Link again") { ui.libraryLink = library },
                    "${library.name} stopped accepting your key. Its books are hidden until you link it again.")
                else -> Option(library.name, Trailing.Action("Link") { ui.libraryLink = library }, "Link your account there to see its books.")
            }
        }
    }
}

@Composable
private fun LibraryAccountPage(model: AppModel, ui: SettingsUi, library: LibraryAccount) {
    val client = model.client ?: return
    Group(null, "Your server keeps your key encrypted and uses it only to show you ${library.name}'s books.") {
        Option("Status", Trailing.Value("Linked"))
        library.account?.let { Option("Account", Trailing.Value(it)) }
        usedAgo(library.linkedAt)?.let { Option("Linked", Trailing.Value(it.replaceFirstChar(Char::uppercase))) }
    }
    Group(null) {
        Option("Replace key", Trailing.Next { ui.libraryLink = library })
        Option("Unlink", Trailing.Next {
            ui.confirm = Confirm("Unlink ${library.name}?",
                "Its books leave your library. Your places and notes in them stay, and come back if you link it again.", "Unlink") {
                client.unlinkLibraryAccount(library.id)
                ui.page = null
                ui.libraries++
                ui.note = "Unlinked ${library.name}."
            }
        }, danger = true)
    }
}

@Composable
private fun CredentialPage(model: AppModel, ui: SettingsUi, secret: CredentialStatus, replaceable: Boolean, note: String? = null) {
    val client = model.client ?: return
    val kavita = secret.provider == "kavita"
    val footer = when {
        note != null -> note
        replaceable && secret.state == "needs_relink" -> "${secret.title.substringBefore(' ')} stopped accepting this. Replace it to keep using it."
        replaceable && secret.state == "expired" -> "This has expired. Replace it to keep using it."
        else -> secret.slot().purpose()
    }
    Group(null, footer) {
        Option("Status", Trailing.Value(secret.stateLabel()))
        Option("Last used", Trailing.Value(usedAgo(secret.lastUsedAt)?.replaceFirstChar(Char::uppercase) ?: "Not yet"))
        secret.label?.let { Option("Name", Trailing.Value(it)) }
    }
    if (replaceable && secret.provider in CONSENT_PROVIDERS) ConsentRow(client, ui, secret.provider)
    Group(null) {
        if (replaceable) Option("Replace", Trailing.Next { ui.secretFor = secret.slot() })
        Option("Remove", Trailing.Next {
            ui.confirm = if (kavita) Confirm("Remove your Kavita account?",
                "WordPerch can't reach your library without it, so you'll be signed out on every device. Sign in with Kavita to link it again.",
                "Remove") {
                client.removeCredential(secret.handle)
                ui.page = null
                model.signOut()
            } else Confirm("Remove your ${secret.title}?",
                "WordPerch stops using it right away. This doesn't cancel it at ${secret.title.substringBefore(' ')}; do that there if you no longer need it.",
                "Remove") {
                client.removeCredential(secret.handle)
                ui.page = null
                ui.vault++
                ui.note = "Removed."
            }
        }, danger = true)
    }
}

/** Everything the Accounts and Permissions sections show: the server's AI accounts and the secrets the vault keeps. */
internal class AiOverview(val connections: AiConnections, val kept: List<CredentialStatus>)

@Composable
private fun rememberAiOverview(model: AppModel, ui: SettingsUi): Loaded<AiOverview>? {
    val client = model.client ?: return null
    val display = model.session is Session.Display
    return key(client, model.session, ui.aiReload, ui.vault) {
        rememberLoad {
            val connections = client.aiConnections()
            // An older server has no vault; the accounts it offers still show.
            val kept = try { client.credentials(display).credentials } catch (e: kotlinx.coroutines.CancellationException) { throw e }
                catch (_: Exception) { emptyList() }
            AiOverview(connections, kept.filter { it.kind == "intelligence" })
        }
    }
}

/** A key or sign-in the vault keeps that no account the server offers covers any more, such as one the owner turned off. */
internal fun AiOverview.leftover() = kept.filter { secret ->
    connections.connections.none { it.provider == secret.provider || it.credential == "${secret.kind}/${secret.provider}" }
}

/** The routes a reader's own device still runs itself until the server covers them (#171); never one the server offers. */
internal fun deviceRoutes(accounts: PersonalAccounts?, overview: AiOverview?): List<Provider> {
    if (accounts == null || accounts.sampleOnly) return emptyList()
    // A provider the server offers, or whose key the vault already keeps, is never listed twice.
    val served = overview?.connections?.connections.orEmpty().map { it.provider }.toSet() + overview?.kept.orEmpty().map { it.provider }
    return Provider.entries.filter { it in accounts.supported && it.name.lowercase() !in served }
}

/**
 * Accounts (#27): one list of the reader's AI accounts. Rows from the server come first (#101, #91), then any route
 * this device still runs itself, marked "On this device", then a paired computer. A TV only shows them, with a QR
 * code the reader's phone scans to sign in there. Values and handles never appear.
 */
@Composable
private fun AiAccountsSection(model: AppModel, ui: SettingsUi, load: Loaded<AiOverview>, pairing: Boolean = false, planTrial: Boolean = false) {
    val client = model.client ?: return
    val overview = (load.state as? Load.Ready)?.value
    val tv = model.isTv || overview?.connections?.signInHere == false
    val reader = (model.session as? Session.Reader)?.profile
    val device = remember(model.server, reader?.id, model.platform) {
        if (model.isTv || reader == null) null else model.server?.let { model.platform.accounts(it, reader.id) }
    }
    // A QR code scanned on this phone: start that provider's sign-in here, as the same reader.
    val pending = model.pendingAiHandoff
    LaunchedEffect(pending, overview) {
        val (provider, reference) = pending ?: return@LaunchedEffect
        val state = overview ?: return@LaunchedEffect
        model.pendingAiHandoff = null
        if (tv) return@LaunchedEffect
        val connection = state.connections.connections.firstOrNull { it.provider == provider }
        if (connection == null) ui.note = "That QR code is for an AI account your server no longer offers."
        else ui.ai = AiSheetRequest(connection, reference = reference, reader = reader?.name)
    }
    // A TV's free-models QR code, scanned here: OpenCode → OpenRouter, with the disclosure open (#207).
    LaunchedEffect(model.pendingFreeTerms, overview) {
        if (!model.pendingFreeTerms || overview == null) return@LaunchedEffect
        model.pendingFreeTerms = false
        if (tv) return@LaunchedEffect
        val router = overview.connections.connections.firstOrNull { it.provider == "openrouter" && it.harness == OPENCODE }
        if (router == null) { ui.note = "Your server’s owner turned OpenCode off."; return@LaunchedEffect }
        val parent = openCodePage(model, ui)
        ui.page = Page(router.label, parent = parent) { KeyAccount(model, ui, router.provider) }
        ui.freeTermsAsked = true
        ui.freeTerms = true
    }
    // A provider chosen in the chat's Connect an account (#211): open it where its sign-in or key lives.
    LaunchedEffect(model.pendingAiConnect, overview) {
        val provider = model.pendingAiConnect ?: return@LaunchedEffect
        val state = overview ?: return@LaunchedEffect
        model.pendingAiConnect = null
        if (tv) return@LaunchedEffect
        val connection = state.connections.connections.firstOrNull { it.provider == provider }
        when {
            connection == null -> ui.note = "Your server no longer offers that account."
            connection.harness == OPENCODE -> {
                val parent = openCodePage(model, ui)
                ui.page = Page(connection.label, parent = parent) { KeyAccount(model, ui, connection.provider) }
            }
            connection.method == "paste_code" -> ui.page = Page(connection.label) { AiAccountPage(model, ui, connection.provider) }
            connection.method == "api_key" -> ui.page = Page(connection.label) { KeyAccount(model, ui, connection.provider) }
            connection.state != "connected" && connection.state != "not_for_you" -> ui.ai = AiSheetRequest(connection, reader = reader?.name)
        }
    }
    // A refused request's Review in Activity (#211): the key's page, with its approval and limits open.
    LaunchedEffect(model.pendingAiApproval, overview) {
        val provider = model.pendingAiApproval ?: return@LaunchedEffect
        val state = overview ?: return@LaunchedEffect
        model.pendingAiApproval = null
        if (tv) return@LaunchedEffect
        val offered = state.connections.connections.filter { it.provider == provider }
        val connection = offered.firstOrNull { it.state == "connected" } ?: offered.firstOrNull()
        if (connection == null) { ui.note = "Your server no longer offers that account."; return@LaunchedEffect }
        val parent = if (connection.harness == OPENCODE) openCodePage(model, ui) else null
        ui.page = Page(connection.label, parent = parent) { KeyAccount(model, ui, connection.provider) }
        // The approval is what's asked for, not the free models' notice the page may otherwise show first.
        ui.freeTermsAsked = true
        ui.consentFor = connection.provider
    }
    val routes = deviceRoutes(device, overview)
    val now = remember(overview) { kotlin.time.Clock.System.now().epochSeconds }
    val none = overview != null && overview.connections.connections.isEmpty() && overview.leftover().isEmpty() &&
        routes.isEmpty() && !(pairing && !tv)
    Group("Your AI accounts", when {
        none -> null
        tv -> "Sign in from your phone or the web. Your sign-in stays on your server, never on this TV."
        routes.isNotEmpty() -> "Sign-ins and keys stay on your server. Accounts marked On this device stay on this device until your server runs them."
        else -> "Sign in with your own account. Sign-ins and keys stay on your server, never on this device."
    }) {
        when (val state = load.state) {
            is Load.Loading -> Option("Loading…", Trailing.None)
            is Load.Failed -> Option("Accounts unavailable", if (tv) Trailing.None else Trailing.Action("Try again", run = load.retry), state.message)
            is Load.Ready -> {
                val view = state.value
                // Services OpenCode runs (#207) are one row: OpenCode, with each service on its page.
                val openCode = view.connections.connections.filter { it.harness == OPENCODE }
                if (openCode.isNotEmpty()) {
                    val connected = openCode.filter { it.state == "connected" }
                    Option("OpenCode", Trailing.Next(if (connected.isEmpty()) "Not connected" else connected.joinToString { it.label }) {
                        ui.page = openCodePage(model, ui)
                    }, if (tv) "Connect a service from your phone or the web." else "Runs your requests with a service you connect, such as your own OpenRouter key.")
                }
                for (connection in view.connections.connections) {
                    if (connection.harness == OPENCODE) continue
                    val key = connection.method == "api_key"
                    // A plan the reader signs in to at the provider has its own page (#155), on a TV too.
                    if (connection.method == "paste_code") {
                        Option(connection.label, Trailing.Next(aiAccountCategory(connection)) {
                            ui.page = Page(connection.label) { AiAccountPage(model, ui, connection.provider) }
                        }, aiRowNote(connection, now, tv))
                        continue
                    }
                    val trailing = when {
                        tv && connection.state == "connected" -> Trailing.None
                        // Listed so the reader knows it exists, with nothing to tap until it can serve them (#170).
                        connection.state == "not_for_you" -> Trailing.None
                        // A key has one page: adding it, its check, spending limits, features and Remove (#207).
                        !tv && key -> Trailing.Next(when (connection.state) {
                            "connected" -> "Connected"
                            "needs_sign_in" -> "Replace key"
                            "unavailable" -> "Unavailable"
                            else -> "Add your key"
                        }) { ui.page = Page(connection.label) { KeyAccount(model, ui, connection.provider) } }
                        tv -> Trailing.Action("Show QR") { ui.ai = AiSheetRequest(connection, qrOnly = true) }
                        connection.state == "connected" -> Trailing.Action("Disconnect", ButtonKind.DIMMED) { confirmDisconnect(client, ui, connection) }
                        connection.state == "unavailable" -> Trailing.Action("Retry", run = load.retry)
                        connection.state == "needs_sign_in" -> Trailing.Action(if (key) "Replace key" else "Sign in again", ButtonKind.PRIMARY) {
                            ui.ai = AiSheetRequest(connection)
                        }
                        else -> Trailing.Action(if (key) "Add key" else "Connect", ButtonKind.PRIMARY) { ui.ai = AiSheetRequest(connection) }
                    }
                    Option(connection.label, trailing, aiRowNote(connection, now, tv))
                }
                for (secret in view.leftover()) {
                    val note = "${secret.summary()} · Not offered by your server"
                    if (tv) Option(secret.title, Trailing.None, note)
                    else Option(secret.title, Trailing.Next {
                        ui.page = Page(secret.title) {
                            CredentialPage(model, ui, secret, replaceable = false,
                                note = "Your server no longer offers ${secret.title.substringBefore(' ')}, so nothing uses this. Remove it if you don’t need it.")
                        }
                    }, note)
                }
                if (device != null && reader != null) for (provider in routes) key(provider) { DeviceAccount(model, ui, provider, device, reader.id) }
                if (pairing && !tv) {
                    val title = if (planTrial) "Personal connections" else "Try the connector"
                    Option(title, Trailing.Next {
                        ui.page = Page(title) { key(client, model.session) { PersonalConnections(model, client, ui, planTrial) } }
                    }, "Paired computer · " + if (planTrial) "One-time ChatGPT trial" else "A private sample with no account or charges")
                }
                if (none) Option("None available", Trailing.None, "Your server’s owner hasn’t turned on any AI accounts.")
            }
        }
    }
}

/**
 * One plan's own page, such as Claude's (#155): what kind of account is signed in, never its email or name; Sign in
 * and Sign out; Scan to sign in, which a TV offers too; and the provider's own site. It reads the account again after
 * every change, so it always shows what the server holds.
 */
@Composable
private fun AiAccountPage(model: AppModel, ui: SettingsUi, provider: String) {
    val client = model.client ?: return
    val load = rememberAiOverview(model, ui) ?: return
    val overview = (load.state as? Load.Ready)?.value
    val connection = overview?.connections?.connections?.firstOrNull { it.provider == provider }
    val tv = model.isTv || overview?.connections?.signInHere == false
    val reader = (model.session as? Session.Reader)?.profile?.name
    if (connection == null) {
        Group(null) {
            when (load.state) {
                is Load.Loading -> Option("Loading…", Trailing.None)
                is Load.Failed -> Option("Account unavailable", if (tv) Trailing.None else Trailing.Action("Try again", run = load.retry))
                else -> Option("Not offered", Trailing.None, "Your server’s owner turned this off.")
            }
        }
        return
    }
    val signedIn = connection.state in setOf("connected", "other_account")
    Group(null, if (tv) "Sign in from your phone or the web. Your sign-in stays on your server, never on this TV."
        else "Your sign-in stays on your server. WordPerch shows what kind of account it is, never your email.") {
        Option("Account", Trailing.Value(aiAccountCategory(connection)),
            if (connection.state == "other_account") "Sign out, then sign in with the account that has your ${connection.label} plan." else null)
        if (!tv) {
            if (signedIn) Option("Sign out of ${connection.label}", Trailing.Action("Sign out", ButtonKind.DIMMED) {
                confirmDisconnect(client, ui, connection)
            }, "On all your devices.")
            else Option("Sign in to ${connection.label}", Trailing.Action("Sign in", ButtonKind.PRIMARY) {
                ui.ai = AiSheetRequest(connection, reader = reader)
            }, "You sign in at ${connection.domain} and paste its code here once.")
        }
        if (!signedIn) Option("Scan to sign in", Trailing.Next { ui.ai = AiSheetRequest(connection, qrOnly = true) },
            if (tv) "Sign in on your phone with a QR code." else "Sign in on another phone or tablet with a QR code.")
        if (!tv) Option("Open ${connection.label}", Trailing.Action("Open") { model.platform.openUrl("https://${connection.domain}") },
            connection.domain)
    }
    if (connection.cost != null || connection.dataHandling != null) Group("What it uses") {
        connection.cost?.let { Option("Who pays", Trailing.None, it) }
        connection.dataHandling?.let { Option("What it receives", Trailing.None, it) }
    }
}

private fun confirmDisconnect(client: WordPerchClient, ui: SettingsUi, connection: AiConnection) {
    if (connection.method == "api_key") {
        ui.confirm = Confirm("Remove your ${connection.label} key?",
            "Your server deletes it, on all your devices, and nothing uses ${connection.label} until you add a key again. " +
                "To stop the key itself, delete it at ${connection.domain}.", "Remove") {
            client.disconnectAi(connection.provider)
            ui.aiReload++
        }
        return
    }
    val plan = connection.method == "paste_code"
    ui.confirm = Confirm(if (plan) "Sign out of ${connection.label}?" else "Disconnect ${connection.label}?",
        "This removes your ${connection.label} sign-in from your server, on all your devices. " +
            "To end it at ${connection.domain} too, sign out there.", if (plan) "Sign out" else "Disconnect") {
        val gone = client.disconnectAi(connection.provider)
        ui.aiReload++
        if (!gone.removed) ui.note = "Couldn’t confirm sign-out at ${connection.domain}. Sign out there to finish."
    }
}

/** A route this device still runs itself, until the server covers it (#171). Its page is the device's own controls. */
@Composable
private fun DeviceAccount(model: AppModel, ui: SettingsUi, provider: Provider, accounts: PersonalAccounts, reader: String) {
    var summary by remember(accounts, provider) { mutableStateOf<AccountSummary?>(null) }
    LaunchedEffect(accounts, provider) { summary = accounts.overview(provider) }
    val slot = summary?.slot ?: 0
    Option(provider.title, Trailing.Next {
        // This instance belongs to the open page. Disposing AccountControls cancels browser sign-in, so only do it on a real exit.
        val detail = movableContentOf {
            key(reader, accounts) { ProviderDetail(model, provider, accounts, slot) { ui.planInfo = true } }
        }
        ui.page = Page(provider.title) { detail() }
    }, "On this device · " + (summary?.label ?: "Checking…"))
}

/**
 * Permissions (#27): what each feature may use, and for each AI account the server offers, what it may run, who pays
 * and what it receives, in the provider's own declared words (#17). Read-only on a TV.
 */
@Composable
private fun PermissionsSection(model: AppModel, ui: SettingsUi, load: Loaded<AiOverview>, byFeature: Pair<String, () -> Unit>?) {
    val tv = model.isTv
    val offered = (load.state as? Load.Ready)?.value?.connections?.connections.orEmpty()
        // An account that isn't for this reader (#170) may run nothing for them, so it has no permissions to show.
        .filter { it.tasks.isNotEmpty() && it.state != "not_for_you" }
    if (offered.isEmpty() && byFeature == null) return
    Group("Permissions", "Private books never go to an AI account. Disconnecting an account stops it on every device.") {
        byFeature?.let { (value, open) -> Option("By feature", Trailing.Next(value, open), "Which model each feature uses.") }
        for (connection in offered) {
            val note = permissionNote(connection)
            if (tv) Option(connection.label, Trailing.None, note)
            else Option(connection.label, Trailing.Next {
                ui.page = Page(connection.label) {
                    if (connection.method == "api_key") KeyAccount(model, ui, connection.provider) else AccountPermissions(model, ui, connection)
                }
            }, note)
        }
    }
}

/** "May run Explain, Recap and Quiz · Not connected", one account's line under Permissions. */
internal fun permissionNote(connection: AiConnection): String {
    val tasks = connection.tasks.map(::taskName)
    val list = when (tasks.size) {
        0 -> "nothing yet"
        1 -> tasks[0]
        else -> tasks.dropLast(1).joinToString(", ") + " and " + tasks.last()
    }
    return "May run $list" + when (connection.state) {
        "connected" -> ""
        "needs_sign_in" -> " · Needs sign-in again"
        else -> " · Not connected"
    }
}

/** The harness that runs a reader's own services, such as OpenRouter (#207, #157). */
private const val OPENCODE = "opencode"

private fun openCodePage(model: AppModel, ui: SettingsUi): Page = Page("OpenCode") { OpenCodeAccounts(model, ui) }

/**
 * OpenCode (#207): it runs the reader's requests on their server with a service they connect. A service is a
 * subscription OpenCode supports, signed in to, or a service's API key; OpenRouter, with the reader's own key, is the
 * first. Each service has its own page; a TV shows a QR code for the phone instead.
 */
@Composable
private fun OpenCodeAccounts(model: AppModel, ui: SettingsUi) {
    val load = rememberAiOverview(model, ui) ?: return
    val tv = model.isTv
    val now = remember(load.state) { kotlin.time.Clock.System.now().epochSeconds }
    val services = ((load.state as? Load.Ready)?.value)?.connections?.connections.orEmpty().filter { it.harness == OPENCODE }
    // A TV shows whether free models' terms wait on the reader, and hands accepting them to the phone (#207).
    val termsNeeded = if (!tv) null else model.client?.let { client ->
        key(client, ui.aiReload, ui.freeTerms) {
            (rememberLoad { client.intelligence(false, null, (model.session as? Session.Reader)?.profile?.id) }.state as? Load.Ready)
                ?.value?.settings?.let { it.openRouterFreeOnly && it.openRouterFreeAcceptedAt == null }
        }
    }
    Group("API keys", "OpenCode runs on your server. It sends a service only what a request needs, and never your private books.") {
        when (load.state) {
            is Load.Loading -> Option("Loading…", Trailing.None)
            is Load.Failed -> Option("Couldn’t load your services", if (tv) Trailing.None else Trailing.Action("Try again", run = load.retry))
            else -> if (services.isEmpty()) Option("None offered", Trailing.None, "Your server’s owner turned OpenCode off.")
        }
        for (connection in services.filter { it.method == "api_key" }) {
            val trailing = when {
                tv && connection.state == "connected" && connection.provider == "openrouter" && termsNeeded == true ->
                    Trailing.Action("Accept on phone", ButtonKind.PRIMARY) { ui.freeTerms = true }
                tv && connection.state == "connected" -> Trailing.None
                tv -> Trailing.Action("Show QR") { ui.ai = AiSheetRequest(connection, qrOnly = true) }
                else -> Trailing.Next(when (connection.state) {
                    "connected" -> "Connected"
                    "needs_sign_in" -> "Replace key"
                    "unavailable" -> "Unavailable"
                    else -> "Add your key"
                }) { ui.page = Page(connection.label, parent = ui.page) { KeyAccount(model, ui, connection.provider) } }
            }
            Option(connection.label, trailing, aiRowNote(connection, now, tv))
        }
    }
    Group("Subscriptions", "Subscriptions OpenCode supports appear here when your server offers them.") {
        val plans = services.filter { it.method != "api_key" }
        if (plans.isEmpty()) Option("Sign in to a subscription", Trailing.None, "None offered by your server yet.")
        for (connection in plans) Option(connection.label,
            if (tv) Trailing.Action("Show QR") { ui.ai = AiSheetRequest(connection, qrOnly = true) }
            else Trailing.Action(if (connection.state == "connected") "Disconnect" else "Sign in", ButtonKind.SECONDARY) {
                if (connection.state == "connected") confirmDisconnect(model.client ?: return@Action, ui, connection)
                else ui.ai = AiSheetRequest(connection)
            }, aiRowNote(connection, now, tv))
    }
}

/** What a reader's OpenRouter key uses with Free models only off (#207). */
internal const val ZERO_RETENTION = "With Free models only off, OpenCode uses zero-retention models, billed to your own OpenRouter key."

/** The disclosure a reader accepts before OpenRouter's free models read anything (#207). */
internal const val FREE_TERMS = "OpenRouter’s free models may keep and use the text you send, including book passages. " +
    "Turn off Free models only to use zero-retention models, billed to your own key."

/** Where the TV's QR code takes the phone: this disclosure, on the reader's own phone (#207). */
internal fun freeTermsLink(server: String) = "${server.trimEnd('/')}/reader/?terms=openrouter"

/**
 * OpenRouter's free-models disclosure (#207). Accept records when; Not now leaves OpenRouter unusable, and says so. A TV
 * never accepts here: it shows the words and a QR code that opens this sheet on the reader's phone, and closes once
 * they accept there.
 */
@Composable
private fun FreeTermsSheet(model: AppModel, client: WordPerchClient, ui: SettingsUi, modifier: Modifier) {
    val c = wp.colors
    val tv = wp.isTv
    val scope = rememberCoroutineScope()
    val readerId = (model.session as? Session.Reader)?.profile?.id
    var saving by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    if (tv) LaunchedEffect(Unit) {
        while (true) {
            kotlinx.coroutines.delay(3000)
            val now = runCatching { client.intelligence(false, null, readerId).settings }.getOrNull() ?: continue
            if (now.openRouterFreeAcceptedAt != null || !now.openRouterFreeOnly) {
                ui.freeTerms = false; ui.aiReload++; ui.note = "Accepted on your phone."
                return@LaunchedEffect
            }
        }
    }
    WpSheet("Free models on OpenRouter", modifier) {
        WpText(FREE_TERMS, if (tv) 24f else 16f, c.text1, Modifier.fillMaxWidth(), lineHeight = 1.45f)
        if (tv) {
            WpText("Scan with your phone to accept or turn off Free models only there. Nothing to type here.", 20f, c.text2,
                Modifier.fillMaxWidth(), lineHeight = 1.4f)
            Box(Modifier.size(300.dp).clip(RoundedCornerShape(24.dp)).background(Color(0xFFF5F5F7)).padding(24.dp).align(Alignment.CenterHorizontally),
                contentAlignment = Alignment.Center) {
                wordperch.ui.kit.WpQrCode(freeTermsLink(model.server.orEmpty()), "Code to scan with your phone's camera", Modifier.fillMaxSize())
            }
            WpButton("Not now", { ui.freeTerms = false }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
            return@WpSheet
        }
        WpText("Until you accept, OpenRouter isn’t used. You can withdraw this in Settings at any time.", 14f, c.text2,
            Modifier.fillMaxWidth(), lineHeight = 1.4f)
        problem?.let { WpText(it, 14f, c.error, Modifier.fillMaxWidth()) }
        WpButton(if (saving) "Saving…" else "Accept", {
            if (saving) return@WpButton
            saving = true
            scope.launch {
                try {
                    val state = client.intelligence(false, null, readerId)
                    client.changeIntelligence(IntelligenceChange(state.revision,
                        state.settings.copy(openRouterFreeAcceptedAt = kotlin.time.Clock.System.now().epochSeconds)), readerId)
                    ui.freeTerms = false; ui.aiReload++; ui.note = "Accepted. Free models can answer with your key."
                } catch (e: kotlinx.coroutines.CancellationException) {
                    throw e
                } catch (_: Throwable) {
                    problem = "Couldn’t save that. Check your connection and try again."
                } finally { saving = false }
            }
        }, Modifier.fillMaxWidth(), enabled = !saving)
        WpButton("Not now", {
            ui.freeTerms = false
            ui.note = "OpenRouter stays off until you accept, or turn off Free models only."
        }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
    }
}

/**
 * One key's page (#207), for a provider the reader pays with their own key, such as OpenRouter: add it (the provider
 * checks it first), what the check found, the spending limits WordPerch holds it to, which features use it, and Remove.
 * Reloads with the accounts list, so it follows a key added or removed from here.
 */
@Composable
private fun KeyAccount(model: AppModel, ui: SettingsUi, provider: String) {
    val client = model.client ?: return
    val load = rememberAiOverview(model, ui) ?: return
    val connection = ((load.state as? Load.Ready)?.value)?.connections?.connections?.firstOrNull { it.provider == provider }
    if (connection == null) {
        Group(null) {
            when (load.state) {
                is Load.Loading -> Option("Loading…", Trailing.None)
                is Load.Failed -> Option("Couldn’t load your key", Trailing.Action("Try again", run = load.retry), "Check your connection.")
                else -> Option("Not offered", Trailing.None, "Your server’s owner turned this off. Any key you added stays on your server.")
            }
        }
        return
    }
    val now = remember(load.state) { kotlin.time.Clock.System.now().epochSeconds }
    Group("Your key", if (connection.state == "signed_out") keyHelp(connection, adding = false) else null) {
        when (connection.state) {
            "connected" -> {
                Option("Key", Trailing.Action("Remove", ButtonKind.DIMMED) { confirmDisconnect(client, ui, connection) },
                    "Checked by ${connection.label}: it works and has a credit limit." +
                        (connection.lastUsedAt?.let { " Last used ${ago(it, now)}." } ?: " Not used yet."))
                Option("Replace key", Trailing.Action("Replace") { ui.ai = AiSheetRequest(connection) }, "Paste a new key. The old one is deleted.")
            }
            "needs_sign_in" -> {
                Option("Key", Trailing.Action("Replace key", ButtonKind.PRIMARY) { ui.ai = AiSheetRequest(connection) },
                    "${connection.label} stopped accepting this key. Add a new one to keep using it.")
                Option("Remove key", Trailing.Action("Remove", ButtonKind.DIMMED) { confirmDisconnect(client, ui, connection) })
            }
            "unavailable" -> Option("Key", Trailing.Action("Try again", run = load.retry), "Couldn’t check your key right now.")
            else -> {
                Option("Key", Trailing.Action("Add your key", ButtonKind.PRIMARY) { ui.ai = AiSheetRequest(connection) },
                    "Not added yet.")
                if (connection.provider == "openrouter")
                    Option("Get a key", Trailing.Action("openrouter.ai") { model.platform.openUrl(OPENROUTER_KEYS) },
                        "Make one with a credit limit.")
            }
        }
    }
    // The spending limits WordPerch holds the key to (#17), once there's a key to hold.
    // OpenRouter's shows under Free models, only while that is off: a free request spends nothing (#157).
    if (connection.provider in CONSENT_PROVIDERS && connection.provider != "openrouter" && connection.state != "signed_out")
        ConsentRow(client, ui, connection.provider)
    AccountFeatures(model, ui, connection)
    Group(null) {
        connection.cost?.let { Option("Who pays", Trailing.None, it) }
        connection.dataHandling?.let { Option("What it receives", Trailing.None, it) }
        Option("Private books", Trailing.None, "Never sent to ${connection.label}, or to any other AI account.")
    }
}

/** Which features use this account (#191), one tap to use it for all of them, and By feature for the rest. */
@Composable
private fun AccountFeatures(model: AppModel, ui: SettingsUi, connection: AiConnection) {
    val client = model.client ?: return
    val readerId = (model.session as? Session.Reader)?.profile?.id
    val scope = rememberCoroutineScope()
    val load = key(client, model.session, ui.aiReload) { rememberLoad { client.intelligence(false, null, readerId) } }
    var saved by remember(client, model.session, ui.aiReload) { mutableStateOf<IntelligenceState?>(null) }
    var saving by remember { mutableStateOf(false) }
    val state = saved ?: (load.state as? Load.Ready)?.value ?: return
    val choice = "account:${connection.provider}"
    fun save(next: wordperch.study.IntelligencePreferences, done: String? = null) {
        if (saving) return
        saving = true
        scope.launch {
            try {
                saved = client.changeIntelligence(IntelligenceChange(state.revision, next), readerId)
                done?.let { ui.note = it }
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Throwable) {
                load.retry()
                ui.note = "Couldn’t save your choice. Check your connection and try again."
            } finally { saving = false }
        }
    }
    // OpenRouter's free models (#207): on unless the reader turns it off, and the trade-off always in view. While it's
    // on, nothing runs until the reader accepts the disclosure; it is shown once a key is added, and can be withdrawn.
    if (connection.provider == "openrouter") {
        val free = state.settings.openRouterFreeOnly
        val accepted = state.settings.openRouterFreeAcceptedAt
        LaunchedEffect(free, accepted, connection.state, ui.ai, ui.consentFor) {
            if (free && accepted == null && connection.state == "connected" && ui.ai == null && ui.consentFor == null && !ui.freeTermsAsked) {
                ui.freeTermsAsked = true
                ui.freeTerms = true
            }
        }
        Group("Free models", if (free) wordperch.ui.screens.setup.FREE_TRADE_OFF else ZERO_RETENTION) {
            Option("Free models only", Trailing.Toggle(free) { on ->
                save(state.settings.copy(openRouterFreeOnly = on))
                // Off, the key may spend: it waits for the reader's approval and limits, asked for here (#17).
                if (!on) scope.launch {
                    if (runCatching { client.consentTerms("openrouter").consent == null }.getOrDefault(false)) ui.consentFor = "openrouter"
                }
            },
                if (free) "Never a paid model, whatever credit your key has." else "Zero-retention models only, billed to your own key.")
            if (free) {
                Option("Free models’ terms", if (accepted != null)
                    Trailing.Action(if (saving) "Saving…" else "Withdraw", ButtonKind.DIMMED) {
                        save(state.settings.copy(openRouterFreeAcceptedAt = null), "Withdrawn. OpenRouter won’t be used until you accept again.")
                    } else Trailing.Action("Review", ButtonKind.PRIMARY) { ui.freeTerms = true },
                    if (accepted != null) "Accepted ${ago(accepted, kotlin.time.Clock.System.now().epochSeconds)}. Free models may keep what you send."
                    else "Not accepted. OpenRouter can’t be used until you accept, or turn off Free models only.")
                Option("Free model", Trailing.Next(state.settings.openRouterFreeModel ?: "Server’s choice") {
                    val back = ui.page
                    ui.page = Page("Free model", parent = back) { FreeModelPage(model, ui, state.settings.openRouterFreeModel) { chosen ->
                        save(state.settings.copy(openRouterFreeModel = chosen), "Saved.")
                        ui.page = back
                    } }
                })
            }
        }
        // Off, the key may spend: the reader's approval and spending limits (#17).
        if (!free && connection.state != "signed_out") ConsentRow(client, ui, connection.provider)
    }
    // A service OpenCode runs has features once the server can answer with it (#157); until then, the key waits.
    val option = state.models.firstOrNull { it.id == choice }
    if (option == null) {
        if (connection.harness == OPENCODE) Group("Features") {
            Option("Not yet", Trailing.None, "Your server can’t answer with OpenCode yet. Your key is ready for when it can.")
        }
        return
    }
    val tasks = readingTasks.filter { it in option.tasks }
    if (tasks.isEmpty()) return
    val ready = option.status == "ready"
    val using = tasks.filter { state.settings.tasks[it] == choice }
    Group("Features", if (ready) "Each feature uses ${connection.label} only when you choose it here or under By feature."
        else "Add your key, then choose the features that use it.") {
        for (task in tasks) Option(taskName(task), Trailing.Value(when {
            task in using -> connection.label
            else -> state.settings.tasks[task]?.let(state::nameOf) ?: "Not set"
        }))
        if (ready && using.size < tasks.size) Option("Use ${connection.label} for every feature",
            Trailing.Action(if (saving) "Saving…" else "Use for all", ButtonKind.PRIMARY) {
                save(state.settings.copy(tasks = state.settings.tasks + tasks.associateWith { choice }))
            }, "${tasks.size} features: ${tasks.joinToString(", ") { taskName(it) }}.")
        Option("By feature", Trailing.Next { ui.page = Page("By feature", parent = ui.page) { IntelligenceSettings(model, ui, features = true) } },
            "Choose a model for each feature.")
    }
}

/**
 * The reader's own free model (#207), or their server's choice. Only a `:free` model can be chosen here, so free models
 * only stays free.
 */
@Composable
private fun FreeModelPage(model: AppModel, ui: SettingsUi, current: String?, choose: (String?) -> Unit) {
    val c = wp.colors
    val text = rememberTextFieldState(current.orEmpty())
    val typed = text.text.toString().trim()
    val valid = FREE_MODEL.matches(typed)
    Column(Modifier.fillMaxWidth().padding(horizontal = 4.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        WpText("Your server chooses a free model that works with WordPerch. To use another, copy its name from OpenRouter’s " +
            "list of free models. It ends in :free.", 15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
        WpField(text, "Such as provider/model-name:free", Modifier.fillMaxWidth(), icon = null)
        if (typed.isNotEmpty() && !valid) WpText("A free model’s name ends in :free.", 14f, c.error, Modifier.fillMaxWidth())
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpButton("Use this model", { choose(typed) }, enabled = valid && typed != current)
            WpButton("Find free models", { model.platform.openUrl(wordperch.ui.screens.setup.FREE_MODELS_PAGE) },
                kind = ButtonKind.SECONDARY, icon = WpIcons.externalLink)
        }
        if (current != null) WpButton("Use your server’s choice", { choose(null) }, kind = ButtonKind.SECONDARY)
    }
}

private val FREE_MODEL = Regex("[a-zA-Z0-9][a-zA-Z0-9_.-]*/[a-zA-Z0-9][a-zA-Z0-9_.-]*:free")

@Composable
private fun AccountPermissions(model: AppModel, ui: SettingsUi, connection: AiConnection) {
    Group("May run", "Choose which model each feature uses under By feature.") {
        for (task in connection.tasks) Option(taskName(task), Trailing.None)
    }
    // A kept key sends nothing until the reader allows it, once, with their spend limits (#17).
    val client = model.client
    if (client != null && connection.method == "api_key" && connection.provider in CONSENT_PROVIDERS && connection.state != "signed_out")
        ConsentRow(client, ui, connection.provider)
    Group(null) {
        connection.cost?.let { Option("Who pays", Trailing.None, it) }
        connection.dataHandling?.let { Option("What it receives", Trailing.None, it) }
        Option("Private books", Trailing.None, "Never sent to ${connection.label}, or to any other AI account.")
    }
}

/**
 * Usage (#27, #52): the reader's own totals and limits, then their recent requests and any whose charge is unconfirmed.
 * Calm at every level: a warning from 80 % and a plain stop at the limit, each saying what still works. Never on a
 * shared screen: the server sends no totals to a paired TV.
 */
@Composable
private fun UsageSection(model: AppModel, ui: SettingsUi, state: IntelligenceState) {
    if (model.isTv) return
    val usage = state.usage
    val unknown = state.recent.count { it.state == "unknown" }
    val planUnknown = state.recent.any { it.needsPlanReview }
    val limited = usage != null && (usage.limits.daily != null || usage.limits.monthly != null)
    val footer = when {
        planUnknown -> "An unconfirmed request may have used your plan. Check usage before trying again."
        usage?.limitNote() != null -> usage.limitNote()
        limited -> "Your server owner sets these limits. A request counts once it’s sent to a model."
        state.recent.any { it.destination == "openai" } -> "Check Recent activity for requests made with your ChatGPT plan."
        else -> "Requests sent to a model. Questions, passages and answers aren’t kept here."
    }
    Group("Usage", footer) {
        if (usage != null) {
            @Composable fun window(label: String, n: Int, limit: Int?) {
                val bar: (@Composable () -> Unit)? = limit?.let { { LimitBar(n.toFloat() / it) } }
                Option(label, Trailing.Value(used(n, limit)), below = bar)
            }
            window("Last 24 hours", usage.day, usage.limits.daily)
            window("Last 30 days", usage.month, usage.limits.monthly)
            if (usage.costs.isNotEmpty()) Option("Reported cost", Trailing.Value(usage.costs.joinToString(", ") { it.label() }),
                "Last 30 days, as your providers reported it. Plan requests use your plan’s allowance instead.")
            if (usage.unpriced > 0) Option("Cost unknown", Trailing.Value(count(usage.unpriced.toLong())),
                "The provider didn’t report a cost. These may still have been charged.")
        }
        Option("Recent activity", Trailing.Next(when {
            planUnknown -> "Review usage"
            unknown > 0 -> "$unknown to check"
            state.recent.isEmpty() -> null
            else -> state.recent.size.toString()
        }) {
            ui.page = Page("Recent activity") {
                key(model.client, model.session) { RecentActivity(model) }
            }
        })
    }
}

@Composable
private fun IntelligenceSettings(model: AppModel, ui: SettingsUi, features: Boolean = false) {
    val client = model.client ?: return
    val voice = LocalVoicePreview.current
    val readerId = (model.session as? Session.Reader)?.profile?.id
    if (voice != null && !features && !model.isTv && readerId != null) {
        key(model.session, client) {
            voice(client, readerId) {
                model.settingsSection = null
                model.tab("home")
            }
        }
        return
    }
    val display = model.session is Session.Display
    val scope = rememberCoroutineScope()
    val origin = if (!features && model.fromExplanation && !model.isTv && readerId != null) model.studyReturn else null
    val load = key(client, model.session, origin?.book) {
        rememberLoad { client.intelligence(display, origin?.book, readerId) }
    }
    var saved by remember(client, model.session) { mutableStateOf<IntelligenceState?>(null) }
    var saving by remember { mutableStateOf(false) }
    val fetched = (load.state as? Load.Ready)?.value
    val state = saved ?: fetched
    if (state == null) {
        val problem = load.state as? Load.Failed
        if (origin == null && !features && problem != null && !problem.profileChanged) rememberAiOverview(model, ui)?.let { AiAccountsSection(model, ui, it) }
        if (problem != null) Group(null) {
            if (problem.profileChanged) Option("Profile changed", Trailing.Action("Retry", run = load.retry), problem.message)
            else if (origin != null) Option("Privacy unavailable", Trailing.Action("Retry", run = load.retry),
                "Check your connection and make sure you’re still signed in to the same profile.")
            else Option("Models unavailable", Trailing.Action("Retry", run = load.retry), "Check the connection and server version. You can keep reading.")
        } else wordperch.ui.kit.WpSkeleton(Modifier.fillMaxWidth().height(68.dp))
        return
    }
    // A preferences PATCH has no book scope. Its defaults must never reset the book switch.
    if (origin != null && readerId != null && fetched != null)
        BookPrivacyControl(client, readerId, origin.book, wordperch.study.BookPrivacy(fetched.bookRevision, fetched.bookPrivate), origin.bookTitle)
    val prefs = state.settings
    if (state.pairingAvailable && !features && !display && !model.isTv) {
        val owner = (model.session as? Session.Reader)?.profile?.id
        val desktop = remember(model.server, owner, model.platform) {
            model.server?.let { server -> owner?.let { model.platform.accounts(server, it) } }
        }
        if (desktop?.sampleOnly == true) {
            key(owner, desktop) {
                PersonalSample(model, desktop, { ui.planSample = true; ui.planInfo = true }) { mode ->
                    if (mode == AccountSample.NOTES_PLAN || mode == AccountSample.NOTES_PRACTICE)
                        NotesConnection(model, mode == AccountSample.NOTES_PLAN)
                    else PersonalConnections(model, client, ui, trials = true, sample = mode)
                }
            }
            return
        }
    }
    val current by rememberUpdatedState(state)
    fun save(update: IntelligencePreferences) {
        if (saving || update == current.settings || display) return
        saving = true
        scope.launch {
            try {
                saved = client.changeIntelligence(IntelligenceChange(current.revision, update), readerId)
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (e: Throwable) {
                saved = null
                load.retry()
                ui.note = if ((e as? ApiException)?.code == "intelligence_conflict")
                    "Another device changed these settings. Check the latest choices and try again."
                else "Couldn’t save your choice. Check your connection and model access."
            } finally { saving = false }
        }
    }
    fun choose(task: String? = null) {
        val prefs = current.settings
        ui.pick = Pick(task?.let(::taskName) ?: "Default model", current.taskChoices(task),
            if (task == null) prefs.defaultModel else prefs.tasks[task] ?: "inherit",
            guide = task?.let { current to it }) { id ->
            save(prefs.selectModel(task, id))
        }
    }
    // The parent category leaves composition when a detail page opens. Keep the request scope
    // and current settings with the page doing the edit, including on narrow displays.
    if (features) {
        Group("Model overrides", "Changing the default leaves these choices in place.") {
            readingTasks.forEach { task ->
                val label = prefs.tasks[task]?.let(state::nameOf) ?: "Default"
                Option(taskName(task), if (saving) Trailing.Value(label) else Trailing.Next(label) { choose(task) })
            }
        }
        return
    }
    val shared = display || model.isTv
    val summary = state.defaultSummary()
    val canChoose = !shared && !saving && (state.models.any { it.supportsDefault() } ||
        prefs.defaultModel != "source" && prefs.defaultModel != "auto")
    if (state.companionPractice) key(client, model.session) {
        var show by remember { mutableStateOf(true) }
        if (show) Group("Practice with your computer") {
            CompanionPractice(model, client, display) {
                if (model.isTv) ui.tvSection.requestFocus()
                show = false
            }
        }
    }
    ModelOverview(summary, if (canChoose) ({ choose() }) else null)
    val accounts = rememberAiOverview(model, ui)
    if (shared) {
        Group("Available on this TV", "Change defaults in Intelligence on your phone or computer. Accounts and activity stay private.") {
            for (item in state.models) Option(item.label, Trailing.Value(when {
                readingTasks.none(item::supports) -> "Unavailable"
                else -> "Ready"
            }))
            Option("Sources only", Trailing.Value("Always available"), "View passages and practice questions directly from your book.")
        }
        accounts?.let { AiAccountsSection(model, ui, it) }
        accounts?.let { PermissionsSection(model, ui, it, null) }
        return
    }
    val fallback = when (state.localState) {
        "restricted" -> "Ask the server owner for model access."
        "offline" -> "The model is offline. You can still use sources."
        "unconfigured" -> "Your server owner can connect a model."
        else -> null
    }
    // A server with no model of its own says nothing about one: readers' own accounts are how it answers (#207).
    if (fallback != null && state.localState != "unconfigured") Group(null, "Your books and questions stay on this server. AI accounts are separate.") {
        Option("Server models", Trailing.Action("Check again") { saved = null; load.retry() }, fallback)
    }
    accounts?.let { AiAccountsSection(model, ui, it, state.pairingAvailable, state.planTrialAvailable) }
    // What each task may use: one model choice per feature, and what each account may run.
    val byFeature = if (fallback == null || prefs.tasks.isNotEmpty() || state.models.any { it.id.startsWith("account:") }) ({
        ui.page = Page("By feature") { IntelligenceSettings(model, ui, features = true) }
    }) else null
    accounts?.let { PermissionsSection(model, ui, it, byFeature?.let { open -> (if (prefs.tasks.isEmpty()) "Use default" else prefs.tasks.size.toString()) to open }) }
    // Personal totals only for the reader themself, never on a shared screen.
    if (model.session is Session.Reader) UsageSection(model, ui, state)
    val missing = state.missingFavorites()
    if (missing.isNotEmpty() || state.models.any { it.id in prefs.favorites || readingTasks.any(it::supports) }) Group("Favorites", "Favorites appear first, in the order you add them.") {
        if (state.automaticModelId != null && state.models.size > 1) {
            Option("Use favorites for Automatic", Trailing.Toggle(prefs.rankFavorites) {
                save(prefs.copy(rankFavorites = it))
            }, "Start with your first authorized favorite. Choices for a specific task still apply.")
        }
        for (id in missing) {
            Option("Unavailable favorite ${prefs.rank(id) + 1}", Trailing.Action("Remove") {
                if (!saving) save(prefs.copy(favorites = prefs.favorites - id))
            }, "Restore access to the same model to use it again. Your other choices stay in place.")
        }
        for (item in state.models.sortedBy { prefs.rank(it.id) }) {
            val on = item.id in prefs.favorites
            if (!on && readingTasks.none(item::supports)) continue
            Option(item.label, Trailing.Toggle(on) {
                save(prefs.copy(favorites = if (it) prefs.favorites + item.id else prefs.favorites - item.id))
            }, if (item.status == "ready") null else "Offline")
        }
    }
    if (prefs.tasks.isNotEmpty() || prefs.favorites.isNotEmpty() || prefs.rankFavorites ||
        prefs.defaultModel !in setOf("auto", "source")) Group("Model preferences") {
        Option("Reset model choices", if (saving) Trailing.Value("Saving") else Trailing.Action("Reset") {
            ui.confirm = Confirm("Reset model choices?", "Use sources only for every feature and clear your favorites. Connected accounts and saved work stay in place.", "Reset") {
                save(sourceSettings)
            }
        })
    }
}

@Composable
private fun LimitBar(fraction: Float) {
    val c = wp.colors
    Box(Modifier.fillMaxWidth().padding(top = 6.dp, bottom = 2.dp).height(if (wp.isTv) 6.dp else 4.dp)
        .clip(RoundedCornerShape(3.dp)).background(c.control)) {
        Box(Modifier.fillMaxWidth(fraction.coerceIn(0f, 1f)).fillMaxHeight().clip(RoundedCornerShape(3.dp))
            .background(if (fraction >= 1f) c.text2 else c.position))
    }
}

@Composable
private fun RecentActivity(model: AppModel) {
    val client = model.client ?: return
    val reader = (model.session as? Session.Reader)?.profile?.id ?: return
    if (model.isTv) return
    val usage = key(client, model.session) { rememberLoad { client.modelUsage(reader) } }
    when (val load = usage.state) {
        Load.Loading -> wordperch.ui.kit.WpSkeleton(Modifier.fillMaxWidth().height(68.dp))
        is Load.Failed -> Group(null) {
            Option("Activity unavailable", Trailing.Action("Retry", run = usage.retry), load.message)
        }
        is Load.Ready -> {
            val receipts = load.value
            if (receipts.any { it.state == "started" }) LaunchedEffect(Unit) {
                while (true) {
                    kotlinx.coroutines.delay(5_000)
                    usage.refresh()
                }
            }
            val scope = rememberCoroutineScope()
            var busy by remember { mutableStateOf<String?>(null) }
            var note by remember { mutableStateOf<String?>(null) }
            fun act(receipt: ModelReceipt, work: suspend () -> ModelReceipt) {
                if (busy != null) return
                busy = receipt.id
                scope.launch {
                    note = try {
                        val after = work()
                        usage.refresh()
                        if (after.uncertain) "Still unconfirmed. Check with ${after.providerLabel()} before trying again." else null
                    } catch (e: kotlinx.coroutines.CancellationException) { throw e }
                    catch (_: Throwable) { "Couldn’t reach your server. Nothing was sent to a model." }
                    finally { busy = null }
                }
            }
            // Checking reads the server's receipt again; neither action sends anything to a model.
            val actions = ReceiptActions({ r -> act(r) { client.modelReceipt(r.id, reader) } },
                { r, notCharged -> act(r) { client.resolveReceipt(r.id, notCharged, reader) } }, busy)
            val (review, recent) = receipts.partition { it.needsPlanReview }
            if (receipts.any { it.destination == "openai" }) {
                Group(if (review.isEmpty()) "ChatGPT plan" else "ChatGPT plan · Unconfirmed",
                    if (review.isEmpty()) null else "WordPerch won’t retry automatically. The last 20 unconfirmed requests stay here for up to 30 days.") {
                    PlanActivity(review, actions) { model.platform.openUrl("https://chatgpt.com/settings/usage") }
                }
            }
            if (recent.isNotEmpty() || receipts.isEmpty()) {
                val local = recent.all { it.destination == "local" }
                Group(if (local) "On this server" else "Study requests",
                    "Up to 20 requests from the last 30 days. Book text and answers are omitted.") {
                    if (recent.isEmpty()) Option("No recent requests", Trailing.None)
                    else ActivityRows(recent, actions = actions)
                }
            }
            note?.let { Group(null) { Option(it, Trailing.None) } }
            if (recent.any { it.state == "unknown" && it.charge == "none" }) Group(null) {
                Option("Outcome unknown", Trailing.None,
                    "The model may have run. WordPerch won’t retry automatically.")
            }
        }
    }
}

/** Only the fixed fictional sample is available. The optional plan lab runs on a separate
 * personal connector and requires its own approval. Credentials never enter Settings. */
@Composable
private fun PersonalConnections(model: AppModel, client: WordPerchClient, ui: SettingsUi, trials: Boolean,
                                sample: AccountSample = AccountSample.NONE) {
    val scope = rememberCoroutineScope()
    var link by remember(client) { mutableStateOf<LinkCode?>(null) }
    var devices by remember(client) { mutableStateOf<List<LinkedDevice>>(emptyList()) }
    var checked by remember(client) { mutableStateOf(false) }
    var result by remember(client) { mutableStateOf<DemoResult?>(null) }
    var error by remember(client) { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val pending = result?.takeIf { it.status == "pending" || it.status == "claimed" }
    fun perform(work: suspend () -> Unit) {
        if (busy) return
        busy = true
        error = null
        scope.launch {
            try { work() }
            catch (e: kotlinx.coroutines.CancellationException) { throw e }
            catch (_: Throwable) { error = "Link unavailable. Check your computer and try again." }
            finally { busy = false }
        }
    }
    fun cancel(active: LinkCode) = perform {
        try { client.cancelLink(active.code) }
        finally { if (link?.code == active.code) link = null }
    }
    LaunchedEffect(client) {
        while (true) {
            val before = devices
            try {
                val updated = client.linkedDevices()
                if (!busy && devices == before) {
                    devices = updated
                    checked = true
                    if (error == "Couldn’t refresh linked computers. Check your connection.") error = null
                }
            } catch (e: kotlinx.coroutines.CancellationException) { throw e }
            catch (_: Throwable) {
                error = "Couldn’t refresh linked computers. Check your connection."
                devices = emptyList()
            }
            kotlinx.coroutines.delay(when {
                devices.any { it.kind != "demo" && !it.closed } -> 1800L
                trials || devices.any { !it.online } -> 3000L
                else -> 10000L
            })
        }
    }
    LaunchedEffect(link?.code) {
        val code = link?.code ?: return@LaunchedEffect
        while (link?.code == code) {
            kotlinx.coroutines.delay(2000)
            if (link?.code != code) break
            if (busy) continue
            try {
                val update = client.linkStatus()
                if (!busy && link?.code == code) link = update.takeIf { it.code == code }
            } catch (e: kotlinx.coroutines.CancellationException) { throw e }
            catch (_: Throwable) {
                if (busy || link?.code != code) continue
                link = null
                error = "The link expired or your computer disconnected. Start a new link."
            }
        }
    }
    LaunchedEffect(pending?.operation) {
        val id = pending?.operation ?: return@LaunchedEffect
        while (result?.operation == id) {
            kotlinx.coroutines.delay(1500)
            try {
                val update = client.demoStatus(id)
                if (result?.operation == id && result?.status in setOf("pending", "claimed")) result = update
                if (update.status !in setOf("pending", "claimed")) return@LaunchedEffect
            } catch (e: kotlinx.coroutines.CancellationException) { throw e }
            catch (_: Throwable) {
                error = "Couldn’t check the request. No new request was sent."
                return@LaunchedEffect
            }
        }
    }
    val managed = sample != AccountSample.NONE
    val personal = devices.filter { trials && when (sample) {
        AccountSample.NONE -> it.kind in setOf("chatgpt-lab", "chatgpt-fixture")
        AccountSample.PLAN -> it.kind == "chatgpt-lab"
        AccountSample.PRACTICE -> it.kind == "chatgpt-fixture"
        AccountSample.NOTES_PLAN, AccountSample.NOTES_PRACTICE -> false
    } }
    if (managed && !checked && error == null) wordperch.ui.kit.WpSkeleton(Modifier.fillMaxWidth().height(122.dp))
    if (managed && checked && personal.isEmpty() && error == null) WpText(
        "This device is no longer connected. Close the sample and open WordPerch Personal again.", 15f, wp.colors.text2)
    for (device in personal) key(device.id) {
        val active = device.trial
        val simulation = device.kind == "chatgpt-fixture"
        val offer = device.handoff?.takeIf { simulation && (active == null || it.operation == active.operation) }
        var selection by remember { mutableStateOf<TrialChoice?>(null) }
        val selected = selection?.takeIf { it in device.choices } ?: device.choices.firstOrNull()
        val progress = active?.status in setOf("pending", "claimed")
        val group = if (simulation) "Practice • No account or charges" else "ChatGPT • One-time connection"
        Group(group) {
            if (active == null && selected != null) {
                Option("Model", Trailing.Next(selected.label) {
                    ui.pick = Pick("Choose a model", device.choices.map { it.id to it.label }, selected.id) { chosen ->
                        selection = device.choices.firstOrNull { it.id == chosen }
                    }
                })
            }
            when {
                active == null && selected == null ->
                    Option(if (device.closed) "Trial ended" else "Waiting for your computer", Trailing.None,
                        if (device.closed) "Disconnect and link again for a new trial." else "Finish the connection on your computer. Keep the connector open.")
                else -> Option(when (active?.status) {
                    "completed" -> if (simulation && active.answer == null) "Practice finished" else "Explanation"
                    "pending" -> if (managed) "Review in WordPerch Personal" else "Approve on your computer"
                    "claimed" -> "Preparing your explanation…"
                    "declined" -> "Declined on your computer"
                    "cancelled" -> "Request cancelled"
                    "changed" -> "Account or model changed"
                    "limit" -> "Plan limit reached"
                    "failed" -> "No verified response"
                    "offline" -> "Computer offline"
                    null -> if (offer == null) "Explain a passage" else "Request from ${offer.target}"
                    else -> "Trial expired"
                }, Trailing.None) {
                    val colors = wp.colors
                    val waiting = active?.status == "pending"
                    val explanation = active?.answer
                    StudyMotion(model, active?.status ?: offer?.operation ?: "ready") {
                        Column(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
                            verticalArrangement = Arrangement.spacedBy(14.dp)) {
                            if (offer != null && (active == null || progress))
                                WpText("Match ${offer.target} ${offer.code}", 23f, colors.position, weight = FontWeight.SemiBold)
                            WpText("“$companionPassage”",
                                if (explanation == null) 23f else 17f,
                                if (explanation == null) colors.text1 else colors.text2, book = true, lineHeight = 1.3f)
                            if (explanation != null) WpText(explanation, 21f, colors.text1, book = true, lineHeight = 1.32f)
                            val caption = when {
                                offer != null && active == null -> "Check the code on the other screen. Only that screen will receive this free sample."
                                offer != null && active?.status == "completed" -> "Sent to the requesting screen."
                                active == null && simulation -> "Your computer will simulate the request. No book or note is included."
                                active == null && managed -> "Review this sample before sending it to OpenAI. Uses your ChatGPT plan or credits."
                                active == null -> "Only this fictional passage goes to OpenAI after you approve on your computer. Uses your ChatGPT plan or credits. The answer returns here through this server."
                                waiting -> "Check the model and passage on your computer. This request expires in 90 seconds."
                                active.status == "declined" -> "Nothing was sent to a model."
                                simulation && active.status == "cancelled" -> "No sample was shared."
                                simulation && active.status == "offline" -> "The connection ended. No sample was shared."
                                simulation -> "Simulated on your computer"
                                active.status == "completed" -> "Using ChatGPT plan • Check the answer against the passage."
                                active.status == "claimed" -> "Using ChatGPT plan • Cancelling may still use allowance."
                                else -> "No automatic retry. A sent request may have used plan allowance."
                            }
                            WpText(listOfNotNull(active?.model, caption).joinToString("  ·  "), 15f, colors.text2, lineHeight = 1.35f)
                            if (offer != null && active == null && selected != null) key(offer.operation) {
                                fun respond(choice: TrialChoice?) = perform {
                                    client.reviewCompanion(CompanionReview(offer.operation, offer.code, choice?.id))
                                    devices = client.linkedDevices()
                                }
                                WpButton("Review ${offer.target} request", { respond(selected) },
                                    Modifier.fillMaxWidth(), enabled = !busy, icon = WpIcons.shieldCheck)
                                WpButton("Decline", { respond(null) }, Modifier.fillMaxWidth(), enabled = !busy,
                                    kind = ButtonKind.SECONDARY)
                            } else if (active == null && selected != null) {
                                WpButton(if (managed) "Review request" else "Request explanation", {
                                    perform {
                                        val response = client.planTrial(TrialRequest(device.id, operationUuid(), selected.id, device.kind))
                                        if (response.status == "offline") error = "Reconnect your computer to continue."
                                        else devices = devices.map { if (it.id == device.id) it.copy(trial = response) else it }
                                    }
                                }, Modifier.fillMaxWidth(), enabled = !busy, icon = WpIcons.sparkles)
                            } else if (progress && active != null) {
                                WpButton("Cancel request", {
                                    perform {
                                        val update = client.cancelDemo(active.operation)
                                        devices = devices.map { if (it.id == device.id) it.copy(trial = update) else it }
                                    }
                                }, Modifier.fillMaxWidth(), enabled = !busy, kind = ButtonKind.SECONDARY)
                            }
                        }
                    }
                }
            }
            if (!simulation) Option("Manage usage", Trailing.Next {
                runCatching { model.platform.openUrl("https://chatgpt.com/settings/usage") }
                    .onFailure { ui.note = "Open ChatGPT settings to review usage." }
            })
            if (!managed) Option("Disconnect", Trailing.Next {
                val removal = "Removes this link and the trial result."
                ui.confirm = Confirm("Disconnect computer?", if (simulation) removal else "$removal A sent request can still use plan allowance.", "Disconnect") {
                    client.removeLink(device.id)
                    devices = devices.filterNot { it.id == device.id }
                }
            }, danger = true)
        }
    }
    val highlights = devices.filter { it.kind == "highlight-practice" }
    val practiceOnly = highlights.isNotEmpty() && devices.size == highlights.size && !trials
    if (!managed && (personal.isEmpty() || highlights.isNotEmpty() || devices.any { it.kind == "demo" } || link != null))
    Group("Personal computer", when {
        highlights.isNotEmpty() || link?.kind == "highlight-practice" ->
            "Notes practice sends one selected passage to the linked computer. The answer is simulated. Your note stays private."
        !trials -> "This trial uses a sample passage and a simulated answer. No account, book data or charges."
        else -> "Use the connector on this computer. Only the fictional sample is available. A ChatGPT trial requires separate approval before it uses your plan."
    }) {
        val active = link
        when {
            active == null && practiceOnly -> Unit
            active == null -> Option("Link a computer", Trailing.Next {
                perform { link = client.createLink() }
            }, "Open the WordPerch connector on your computer.")
            active.confirmation == null -> Option("Enter this code", Trailing.Action("Cancel") { cancel(active) },
                "Enter it in the connector within two minutes.") {
                WpText(active.code.chunked(4).joinToString("  "), 26f, wp.colors.text1, weight = FontWeight.SemiBold)
            }
            else -> Option("Check both screens", Trailing.None, when (active.kind) {
                "chatgpt-lab" -> "ChatGPT plan trial. Confirm only on your own computer if both codes match."
                "chatgpt-fixture" -> "Practice only. Confirm if both codes match."
                "highlight-practice" -> "Practice with a highlight on your computer. Confirm only if both codes match."
                else -> "Only confirm if the codes match."
            }) {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpText(active.confirmation.orEmpty(), 25f, wp.colors.text1, weight = FontWeight.SemiBold)
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        WpButton("Confirm", {
                            perform {
                                val device = client.confirmLink(LinkConfirmation(active.code, active.confirmation.orEmpty()))
                                devices = devices + device
                                link = null
                            }
                        }, enabled = !busy)
                        WpButton("Cancel", { cancel(active) }, enabled = !busy, kind = ButtonKind.SECONDARY)
                    }
                }
            }
        }
        for (device in devices.filter { it.kind == "demo" || it.kind == "highlight-practice" }) {
            val practice = device.kind == "highlight-practice"
            val name = (if (practice) "Practice reader " else "Computer ") + device.id.takeLast(4)
            Option(name, when {
                practice && device.closed -> Trailing.Value("Ended")
                !device.online -> Trailing.Value("Offline")
                practice -> Trailing.Value(if (device.trial?.status == "pending") "Waiting" else "Linked")
                busy || pending != null -> Trailing.None
                else -> Trailing.Action("Try sample") {
                    perform { result = client.demo(DemoRequest(device.id, operationUuid())) }
                }
            }, when {
                practice && device.closed -> "Open WordPerch Notes Practice again for another sample."
                practice && !device.online -> "Reopen WordPerch Notes Practice on your computer."
                practice -> "In Notes, choose Explain, then My computer. No account or charges."
                device.online -> "Approve once on the linked computer."
                else -> "Keep the connector open on your computer. If you closed it, link again."
            })
            Option("Disconnect $name", Trailing.Next {
                ui.confirm = Confirm("Disconnect computer?", "Pending requests will stop.", "Disconnect") {
                    client.removeLink(device.id)
                    devices = devices.filterNot { it.id == device.id }
                    result = null
                }
            }, danger = true)
        }
    }
    if (error != null) WpText(error.orEmpty(), 15f, wp.colors.error, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    val sample = result ?: return
    Group("Explain a sample") {
        val status = when (sample.status) {
            "completed" -> "Sample explanation"
            "declined" -> "Declined on your computer"
            "cancelled" -> "Request cancelled"
            "offline" -> "Open the connector and try again"
            "pending" -> "Approve on your computer"
            "claimed" -> "Preparing your sample…"
            else -> "The request expired"
        }
        Option(status, if (pending != null) Trailing.Action("Cancel") {
            perform { result = client.cancelDemo(sample.operation) }
        } else Trailing.None, sample.answer ?: "Mara left the old iron key with Jory by the river.")
    }
}

/** "phone", "tablet", "browser": what this device is called in a sentence. */
@Composable
private fun deviceWord() = when { wp.isPhone -> "phone"; wp.device == wordperch.ui.tokens.Device.WEB -> "browser"; wp.isTv -> "TV"; else -> "tablet" }

/** What this device keeps to read without the server (downloads per device). */
@Composable
private fun SavedHere(model: AppModel, ui: SettingsUi) {
    val saved = model.saved
    if (wp.isTv) {
        Group("On this TV") { Option("Saved books", Trailing.Value("None"), "A TV reads from your server and keeps no books of its own.") }
        return
    }
    val kept = saved.kept
    val current = saved.entries.firstOrNull { it.automatic }
    val here = deviceWord()
    Group("On this ${deviceWord()}", if (saved.entries.isEmpty()) "Turn on Keep on this device in a book's Details to read it without your server." else
        "The book you're reading keeps its current and next chapter here automatically.") {
        // The storage line: everything kept here, the reader's books and the one being read (#93).
        if (saved.entries.isEmpty()) Option("Downloads", Trailing.Value("None"))
        else Option("Downloads", Trailing.Action("Remove downloads", ButtonKind.DIMMED) {
            ui.confirm = Confirm("Remove downloads from this $here?",
                "Books stay on your server and in your library, with your places and notes. A place read here that hasn't reached your server yet stays until it's sent.",
                "Remove") {
                val stayed = saved.removeAll()
                ui.note = if (stayed == 0) "Removed. Books still open from your server." else
                    "Removed, apart from ${plural(stayed, "book")} with a place waiting to go to your server."
            }
        }, "${sizeLabel(saved.bytes)} used. " + if (kept.isEmpty()) "No books kept." else "${plural(kept.size, "book")} available offline.")
        // What was made here without the server and hasn't reached it yet.
        val queue = model.waitingNotes
        val legacy = model.unassignedNotes
        val reader = (model.session as? Session.Reader)?.profile
        if (reader != null && queue.owner != null && legacy.waiting.isNotEmpty()) {
            Option("Unassigned changes", Trailing.Action("Review", ButtonKind.SECONDARY) {
                ui.confirm = Confirm("Recover changes for ${reader.name}?",
                    "An older version saved notes on this device without recording who wrote them. Recover only your own changes. This will send new notes and removals to this account. Compare edits in each book.",
                    "Recover my changes") {
                    if (queue === model.waitingNotes && reader.id == model.client?.me()?.id) {
                        if (queue.recoverFrom(legacy)) model.sendWaitingNotes()
                        else ui.note = noteNotSaved
                    }
                }
            }, "These changes stay on this device until you choose to recover them.")
        }
        val notes = queue.waiting.size
        val places = saved.unsentPlaces().size
        if (notes + places > 0) Option("Waiting to go to your server", Trailing.Action("Send now", ButtonKind.SECONDARY) { model.sendWaitingNotes() },
            listOfNotNull(notes.takeIf { it > 0 }?.let { plural(it, "note") }, places.takeIf { it > 0 }?.let { plural(it, "reading place") }).joinToString(", "))
        for (e in kept.sortedByDescending { it.savedAt }) Option(e.title, Trailing.Action("Remove", ButtonKind.DIMMED) {
            ui.confirm = Confirm("Remove ${e.title} from this device?", "It stays on your server and in your library. Your place and notes are kept.", "Remove") {
                if (!saved.remove(e.bookId)) ui.note = wordperch.ui.screens.library.unsentPlace
            }
        }, listOfNotNull(e.author, sizeLabel(e.bytes)).joinToString(", "))
        current?.let { e -> Option(e.title, Trailing.Value(sizeLabel(e.bytes)), "Reading now. This chapter and the next are kept automatically.") }
    }
}

private fun speedLabel(rate: Float) = if (rate == 1.0f) "Normal" else "${rate}×"
private fun count(n: Int) = n.toString().reversed().chunked(3).joinToString(",").reversed()
private fun plural(n: Int, word: String) = "${count(n)} $word${if (n == 1) "" else "s"}"

@Composable
private fun ExportOption(model: AppModel, client: WordPerchClient?, ui: SettingsUi, scope: CoroutineScope) {
    if (wp.isTv) Option("Export everything", Trailing.Action("Export") { exportAll(model, client, ui, scope) },
        "Download your notes, reading and Ask history in one ZIP.")
    else Option("Export your data", Trailing.Next { model.open(Route.Export()) },
        "Download everything in one ZIP or choose a format and what to include.")
}

private fun exportAll(model: AppModel, client: WordPerchClient?, ui: SettingsUi, scope: CoroutineScope) {
    val c = client ?: return
    scope.launch {
        ui.note = runCatching { model.platform.openUrl(c.exportLink()) }
            .fold({ "Your export is downloading: notes, reading and Ask history in one ZIP." }, { failure(it).message })
    }
}

/** Puts back a WordPerch export: the reader picks `wordperch.json` or the whole ZIP. */
private fun importAll(model: AppModel, client: WordPerchClient?, ui: SettingsUi, scope: CoroutineScope) {
    val c = client ?: return
    scope.launch {
        val file = model.platform.pickFile(".json,.zip,application/json,application/zip") ?: return@launch
        ui.note = "Putting back your notes and places\u2026"
        ui.note = runCatching { c.importArchive(file) }.fold(::importSummary) { e ->
            if (e is wordperch.client.ApiException && e.code == "invalid_archive") "That isn't a WordPerch export. Choose wordperch.json or the ZIP you exported."
            else failure(e).message
        }
    }
}

/** One line for what an import did, in the reader's words. */
internal fun importSummary(r: wordperch.client.ImportReport): String {
    fun n(count: Int, one: String, many: String) = if (count == 1) "1 $one" else "$count $many"
    val put = listOfNotNull(
        r.notes.takeIf { it > 0 }?.let { n(it, "note", "notes") }, r.bookmarks.takeIf { it > 0 }?.let { n(it, "bookmark", "bookmarks") },
        r.places.takeIf { it > 0 }?.let { n(it, "place", "places") }, (r.marks + r.ratings).takeIf { it > 0 }?.let { n(it, "mark", "marks") },
        r.chapters.takeIf { it > 0 }?.let { n(it, "completed chapter", "completed chapters") },
        r.finishes.takeIf { it > 0 }?.let { n(it, "finish date", "finish dates") },
        "your reading time".takeIf { r.readingTime > 0 }, "your goals".takeIf { r.goals > 0 },
        r.shelves.takeIf { it > 0 }?.let { n(it, "shelf", "shelves") },
    )
    val lines = mutableListOf(if (put.isEmpty()) "Nothing new to put back." else "Put back " + put.joinToString(", ") + ".")
    if (r.alreadyHere > 0) lines += "${r.alreadyHere} already here, left as they were."
    if (r.unplaced.isNotEmpty()) lines += n(r.unplaced.size, "note's passage isn't", "notes' passages aren't") + " in the book as it is now."
    if (r.missingBooks.isNotEmpty()) lines += n(r.missingBooks.size, "book isn't", "books aren't") + " in your library here: " + r.missingBooks.take(3).joinToString(", ") + "."
    return lines.joinToString(" ")
}

/**
 * Linking the owner's identity provider to this reader, so it signs them in beside Kavita. Shown only when the
 * server offers one. Linking runs in the browser and comes back here; unlinking leaves open sessions alone.
 */
@Composable
private fun ProviderSignIn(model: AppModel, client: WordPerchClient?) {
    var refresh by remember { mutableStateOf(0) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val state by produceState<ReaderSignIn?>(null, client, refresh) { value = runCatching { client?.readerSignIn() }.getOrNull() }
    val current = state ?: return
    val provider = current.oidc?.name ?: return
    // Back from linking: the result shows here, once.
    LaunchedEffect(model.signInResult) {
        val result = model.signInResult ?: return@LaunchedEffect
        problem = signInResultMessage(result, provider)
        model.signInResult = null
        refresh++
    }
    Group("Sign-in", problem ?: "Use your $provider account to sign in to WordPerch on this server. Kavita sign-in keeps working.") {
        if (current.linked == null) Option("Sign in with $provider", Trailing.Action("Link") {
            client?.let { model.platform.navigate(it.oidcStartUrl(link = true)) }
        }, "Not linked yet. You'll confirm it on $provider's own page.")
        else Option("Sign in with $provider", Trailing.Action("Unlink") {
            scope.launch {
                problem = try { client?.unlinkOidc(); refresh++; null } catch (e: Throwable) { failure(e).message }
            }
        }, "Linked. Unlinking keeps you signed in here.")
    }
}

private fun deleteProfile(model: AppModel, client: WordPerchClient?, ui: SettingsUi) {
    ui.beforeLeaving(model, Departure.DELETE_PROFILE) {
        ui.confirm = Confirm(
            "Delete your profile?",
            "Your notes, reading history, private summaries, schedules and paired TVs are removed. You’re signed out everywhere. " +
                "Your Kavita account and every book stay as they are.",
            "Delete",
        ) { client?.deleteProfile(); model.signOut() }
    }
}

/* Your data: what the server keeps, taking it away, and clearing it. */

@Composable
private fun YourData(
    model: AppModel, client: WordPerchClient?, data: ReaderData?, askKeep: String, server: ServerSide, ui: SettingsUi, scope: CoroutineScope, own: Boolean,
) {
    val since = data?.since?.let { year -> val years = currentYear() - year + 1; if (years <= 1) "this year" else "$years years" }
    Group("On ${model.serverName}") {
        Option("Reading history", Trailing.Value(data?.let { listOfNotNull(plural(it.books, "book"), since).joinToString(", ") } ?: "…"))
        Option("Notes and highlights", Trailing.Value(data?.let { count(it.notes + it.highlights) } ?: "…"))
        Option("Ask history", Trailing.Value(data?.let { plural(it.asks, "question") } ?: "…"))
    }
    if (own) Group("Take it with you") {
        ExportOption(model, client, ui, scope)
        if (model.platform.canPickFiles) Option("Import a WordPerch export", Trailing.Action("Import") { importAll(model, client, ui, scope) },
            "Puts back notes, bookmarks, places and marks. Nothing already here changes.")
        else Option("Import a WordPerch export", Trailing.Value("In the web app"), "Choose the file in a browser signed in to ${model.serverName}.")
    }
    Group("Clear", "Everything lives on your server. WordPerch keeps no copy anywhere else.") {
        Option("Keep Ask history for", Trailing.Next(askKeep) {
            ui.pick = Pick("Keep Ask history for", keepDays, server["ask.keepDays", "90"]) { server.set("ask.keepDays", it) }
        })
        if (own) {
            Option("Forget a book", Trailing.Next { ui.page = Page("Forget a book") { ForgetABook(client, server, ui) } }, "Its position, notes and history.")
            Option("Delete my profile", Trailing.Next { deleteProfile(model, client, ui) }, "Review what will be deleted.", danger = true)
        } else {
            Option("Export or delete", Trailing.Value("On your phone"), "A shared TV can't take your data away or remove it.")
        }
    }
    Group("Your server's AI") {
        Option("What your server's AI read", Trailing.Next { ui.page = Page("What your server's AI read") { AiLog(model, client, !own) } })
    }
}

@Composable
private fun ForgetABook(client: WordPerchClient?, server: ServerSide, ui: SettingsUi) {
    var books by remember { mutableStateOf<List<ShelfBook>?>(null) }
    LaunchedEffect(client) { books = runCatching { client?.shelf(status = "reading")?.books }.getOrNull() ?: emptyList() }
    val search = rememberTextFieldState()
    val term = search.text.toString().trim()
    val list = books?.filter { it.title.contains(term, ignoreCase = true) || it.author.orEmpty().contains(term, ignoreCase = true) }
    WpText("Forgetting a book removes your place, highlights, notes and questions. Kavita keeps its own progress.", 16f, wp.colors.text2)
    WpField(search, "Find a started book", Modifier.fillMaxWidth())
    Group("In progress") {
        when {
            list == null -> Option("Finding the books you've started…", Trailing.None)
            list.isEmpty() -> Option(if (term.isEmpty()) "No books started yet" else "No matching books", Trailing.None)
            else -> list.forEach { book ->
                Option(book.title, Trailing.Next {
                    ui.confirm = Confirm("Forget ${book.title}?", "This clears your place, highlights, notes, questions and private summaries. It stops scheduled work for this book. The book stays in your library.", "Forget") {
                        client?.forgetBook(book.id)
                        books = books?.filterNot { it.id == book.id }
                        server.refresh()
                    }
                }, book.author)
            }
        }
    }
}

@Composable
private fun AiLog(model: AppModel, client: WordPerchClient?, display: Boolean) {
    var entries by remember { mutableStateOf<List<AiReadEntry>?>(null) }
    LaunchedEffect(client) { entries = runCatching { client?.aiLog(display)?.entries }.getOrNull() ?: emptyList() }
    val list = entries
    Group(null, "Your server's AI runs on your server. Nothing it reads leaves it.") {
        when {
            list == null -> Option("Reading the log…", Trailing.None)
            list.isEmpty() -> Option("Nothing yet", Trailing.None, "When you Ask about a book or your admin builds an X-Ray guide, it shows here.")
            else -> list.take(100).forEach { e ->
                val name = e.feature.replace('_', ' ').replaceFirstChar { it.uppercase() }
                val book = e.bookId
                val link = if (book == null) Trailing.Value(e.read) else Trailing.Next(e.read) { model.open(Route.Book(book, e.title)) }
                Option("$name  ·  ${e.title}", link, e.why)
            }
        }
    }
}

@Composable
private fun FeatureGuide() {
    Group("Reading and study") {
        for ((title, body) in featureNotes) Option(title, Trailing.None, body)
    }
}

private val featureNotes = listOf(
    "Ask" to "Ask about a book by voice or text. Answers stop at your chapter.",
    "Define and translate" to "Hold a word to see what it means, translate it, or find it elsewhere in the book.",
    "X-Ray" to "People and places on this page, in this chapter or the book so far, each with their own page. Never past where you are.",
    "Search in book" to "On your phone, tablet and the web: find any words in the book you're reading, and go straight there.",
    "Did you mean" to "Search offers the nearest spelling when nothing matches.",
    "Reading lists" to "Your Kavita reading lists, on every device. Add a book from its More menu.",
    "Up next and Finished" to "Queue what you'll read next and put it in order, and mark a book finished with a rating only you see.",
    "Keep on this device" to "In a book's Details, keep it on your phone, tablet or browser and read it without your server.",
    "Alerts on each device" to "Choose which devices alert you to new books, X-Ray guides and replies, with quiet hours.",
    "Before you begin" to "How long a book takes at your pace, before you start it.",
    "Listen" to "Hear any book in this device's voice, word by word, from your place.",
    "Notebook" to "Every highlight and note, by book, on every device.",
    "Your TV" to "Pair a TV to read, listen and ask from the couch.",
    "Your data" to "See what your server keeps, export it, or clear it.",
    "Reading on your own server" to "Your Kavita library in the browser and on a paired TV, with your place kept on your server.",
    "Focus" to "Read a word or a few at a time at the pace you set.",
)

/** The first things to know, in order. */
@Composable
private fun NewFeatures(model: AppModel) {
    Group("Things to try") {
        if (model.canAsk) Option("Ask about your book", Trailing.Next { model.voice() }, "Answers stay within your chapter.")
        Option("Study a passage", Trailing.Next { model.tab("notebook") }, "Review saved passages and make flashcards from explanations.")
        Option("Pick up a book", Trailing.Next { model.tab("library") }, "Change between Page, Focus and Listen without losing your place.")
    }
}

@Composable
private fun GettingStarted(model: AppModel) {
    Group(null) {
        for ((title, body) in listOf(
            "1. Pick a book" to "Open Library to find any book on your server.",
            "2. Read your way" to "Turn pages or scroll. Open Display to adjust the theme, size, typeface and spacing.",
            "3. Keep what matters" to "Hold a passage to highlight it or add a note. Notebook gathers them by book.",
            if (model.canAsk) "4. Ask, listen, look up" to "Ask about the book, hear it read aloud, or open X-Ray. None of it goes past your place."
            else "4. Listen" to "Hear the book read aloud from your place.",
            "5. Pick up anywhere" to "Your place follows you to your phone, tablet, TV and the web.",
        )) Option(title, when (title.first()) {
            '1' -> Trailing.Next { model.tab("library") }
            '2' -> model.lastBook?.let { (id, name) -> Trailing.Next { model.open(Route.Reader(id, name)) } } ?: Trailing.None
            '3' -> Trailing.Next { model.tab("notebook") }
            '4' -> if (model.canAsk) Trailing.Next { model.voice() } else Trailing.Next { model.lastBook?.let { (id, name) -> model.open(Route.Reader(id, name)) } ?: model.tab("library") }
            else -> Trailing.Next { model.tab("home") }
        }, body)
    }
}

private val touchHelp = listOf(
    "Tap the page" to "Show or hide the reader's controls.",
    "Hold a passage" to "Highlight it or write a note.",
    "Drag the bar at the bottom" to "Jump through the book.",
    "Swipe down on a panel" to "Close Display, Contents or a menu. Scroll to the top first.",
    "Tap Display" to "Change the theme, size, typeface and spacing.",
)
private val keyHelp = listOf(
    "Ctrl+F or Cmd+F" to "Search in the book you're reading.",
    "Escape" to "Close what's open, then go back a screen.",
    "Space, Page Down" to "Move down the page; Shift+Space or Page Up moves back.",
    "Tab" to "Move between controls; Enter chooses.",
    "Hold a paragraph" to "Highlight it or write a note. Drag across words to select and copy them.",
)
private val remoteHelp = listOf(
    "Select" to "Choose, or show the reader's controls.",
    "Left and right" to "Turn the page.",
    "Back or Menu" to "Close what's open, then go back a screen.",
    "Play/Pause" to "In Focus, pause or carry on.",
)

/** A short list of how to do things on this device. */
@Composable
private fun HowTo(items: List<Pair<String, String>>) {
    Group(null) { for ((title, body) in items) Option(title, Trailing.None, body) }
}

@Composable
private fun Preview(look: ReaderLook, scale: Float) {
    val c = wp.colors
    val tv = wp.isTv
    Column(Modifier.fillMaxWidth().padding(bottom = 6.dp).clip(RoundedCornerShape(if (tv) 24.dp else 18.dp)).background(Color.White.copy(alpha = 0.06f))
        .padding(horizontal = if (tv) 28.dp else 18.dp, vertical = if (tv) 24.dp else 16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText("Preview", if (tv) 20f else 12f, c.text3, weight = FontWeight.SemiBold)
        val setting = look.setting()
        WpText("The harbour lamps came on one by one, and the boats rocked at their ropes.", (if (tv) 30f else 19f) * scale, c.reading,
            book = look.serif, lineHeight = 1.4f * setting.lineFactor, family = look.ownFont?.let { ReaderTypefaces.family(it) },
            letterSpacing = setting.letterEm * (if (tv) 30f else 19f) * scale, wordSpacing = setting.wordEm * (if (tv) 30f else 19f) * scale,
            indent = setting.indentEm)
    }
}

/* Options, sized per device. */

private class RowCount { var n = 0 }
private val LocalRows = compositionLocalOf { RowCount() }

/** A titled group of options: a card of rows on phone and tablet, a plain list on TV. */
@Composable
private fun Group(title: String?, footer: String? = null, content: @Composable ColumnScope.() -> Unit) {
    val tv = wp.isTv
    val phone = wp.isPhone
    val c = wp.colors
    Column(Modifier.fillMaxWidth().padding(bottom = if (tv) 18.dp else 6.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (title != null) WpText(title, if (tv) 24f else 13f, c.text3, Modifier.padding(start = if (tv) 22.dp else 4.dp).semantics { heading() },
            weight = if (tv) FontWeight.Bold else FontWeight.SemiBold)
        val rows = remember { RowCount() }
        rows.n = 0
        CompositionLocalProvider(LocalRows provides rows) {
            Column(
                Modifier.fillMaxWidth().then(if (tv) Modifier else Modifier.clip(RoundedCornerShape(if (phone) 18.dp else 14.dp)).background(Color.White.copy(alpha = 0.06f))),
                verticalArrangement = Arrangement.spacedBy(if (tv) 4.dp else 0.dp),
                content = content,
            )
        }
        if (footer != null) WpText(footer, if (tv) 20f else 13f, c.text3, Modifier.padding(horizontal = if (tv) 22.dp else 4.dp), lineHeight = if (tv) 28f / 20f else 18f / 13f)
    }
}

@Composable
private fun Option(label: String, trailing: Trailing, description: String? = null, danger: Boolean = false, below: (@Composable () -> Unit)? = null) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val rows = LocalRows.current
    val first = remember(rows) { rows.n++ == 0 }
    val action: (() -> Unit)? = when (trailing) {
        is Trailing.Action -> trailing.run
        is Trailing.Next -> trailing.run
        is Trailing.Toggle -> ({ trailing.set(!trailing.on) })
        else -> null
    }
    // On TV every row takes focus and turns white; elsewhere rows that open or switch something are tapped whole.
    val whole = below == null && (tv || trailing is Trailing.Next || trailing is Trailing.Toggle)
    val lit = tv && whole && i.focused
    val rule = Color.White.copy(alpha = 0.08f)
    Column(
        // The corners are clipped after the focus grows the row, so its words and value stay whole.
        Modifier.fillMaxWidth()
            .then(if (whole) Modifier.wpTap(i, action ?: {},
                role = if (trailing is Trailing.Toggle) Role.Switch else Role.Button) else Modifier)
            .clip(RoundedCornerShape(if (tv) 18.dp else 0.dp))
            // A switch row is one switch to VoiceOver and TalkBack: named by its label, saying whether it's on.
            .then(if (trailing is Trailing.Toggle) Modifier.semantics(mergeDescendants = true) {
                toggleableState = androidx.compose.ui.state.ToggleableState(trailing.on)
            } else Modifier)
            .background(if (lit) Color(0xFFF5F5F7) else Color.Transparent)
            .drawBehind { if (!tv && !first) drawLine(rule, Offset(16.dp.toPx(), 0f), Offset(size.width, 0f), 1f) }
            .padding(horizontal = if (tv) 22.dp else 16.dp, vertical = if (tv) 0.dp else if (description != null || below != null) 11.dp else 0.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 3.dp),
    ) {
        Row(Modifier.fillMaxWidth().height(if (tv) 72.dp else if (description != null || below != null) 26.dp else 48.dp),
            horizontalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp), verticalAlignment = Alignment.CenterVertically) {
            if (danger) Box(Modifier.size(if (tv) 10.dp else 7.dp).clip(CircleShape).background(c.error))
            WpText(label, if (tv) 26f else 16f, if (lit) Color(0xFF0B0B0C) else c.text1, Modifier.weight(1f),
                weight = if (lit) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
            val dim = if (lit) Color(0x990B0B0C) else c.text3
            when (trailing) {
                is Trailing.Value -> WpText(trailing.text, if (tv) 24f else 15f, dim, maxLines = 1)
                is Trailing.Action -> if (tv) WpText(trailing.label, 24f, dim)
                    else WpButton(trailing.label, trailing.run, kind = trailing.kind, compact = true)
                is Trailing.Next -> {
                    trailing.value?.let { WpText(it, if (tv) 24f else 15f, dim, maxLines = 1) }
                    WpIconView(WpIcons.chevronRight, if (tv) 22f else 16f, if (lit) dim else c.text4)
                }
                is Trailing.Toggle -> if (tv) WpText(if (trailing.on) "On" else "Off", 24f, dim) else WpSwitch(trailing.on)
                Trailing.None -> Unit
            }
        }
        if (description != null) {
            WpText(description, if (tv) 22f else 13f, if (lit) Color(0x990B0B0C) else c.text3,
                Modifier.padding(bottom = if (tv) 16.dp else 0.dp, end = if (trailing is Trailing.Toggle && !tv) 60.dp else 0.dp),
                lineHeight = if (tv) 30f / 22f else 17f / 13f)
        }
        below?.let { Box(Modifier.padding(top = if (tv) 0.dp else 6.dp, bottom = if (tv) 16.dp else 0.dp)) { it() } }
    }
}

/* Sheets over Settings: a choice, a question, a message to the admin. */

@Composable
private fun BoxScope.Overlays(ui: SettingsUi, model: AppModel, client: WordPerchClient?, display: Boolean) {
    val c = wp.colors
    val tv = wp.isTv
    val scope = rememberCoroutineScope()
    ui.note?.let { note ->
        LaunchedEffect(note) { kotlinx.coroutines.delay(maxOf(5000L, note.length * 70L)); if (ui.note == note) ui.note = null }
        Box(Modifier.align(Alignment.BottomCenter).padding(bottom = if (wp.isPhone) 30.dp else 48.dp, start = 20.dp, end = 20.dp)
            .clip(RoundedCornerShape(16.dp)).background(c.popover).padding(horizontal = 18.dp, vertical = 12.dp)
            .semantics { liveRegion = LiveRegionMode.Polite }) {
            WpText(note, if (tv) 22f else 14f, c.text1)
        }
    }
    val review = ui.review
    if (ui.pick == null && ui.confirm == null && ui.feedback == null && ui.secretFor == null && ui.consentFor == null && !ui.planInfo &&
        review == null && ui.ai == null && ui.libraryLink == null && !ui.freeTerms) return
    val close = { ui.pick = null; ui.confirm = null; ui.feedback = null; ui.secretFor = null; ui.consentFor = null; ui.planInfo = false
        ui.review = null; ui.ai = null; ui.libraryLink = null; ui.freeTerms = false }
    val checking = review != null && !review.opened && review.items == null
    if (review != null && review.selected == null) {
        LaunchedEffect(review) {
            val items = review.accounts.reviewBeforeLeaving()
            if (ui.review !== review) return@LaunchedEffect
            // Once a reader opens account controls, never leave on their behalf.
            if (!review.opened && items.isEmpty()) review.proceed()
            else {
                review.opened = true
                review.items = items
            }
        }
    }
    val waiting = checking && !afterAMoment()
    // While a confirmed action is under way, nothing closes its sheet.
    var busy by remember { mutableStateOf(false) }
    val frame = when { wp.isPhone -> Modifier.fillMaxWidth(); tv -> Modifier.width(720.dp).fillMaxHeight(); else -> Modifier.width(460.dp) }
    val sheet = Modifier.fillMaxWidth().then(if (tv) Modifier.fillMaxHeight() else Modifier)
    WpModal(close, hold = busy, dim = if (waiting) 0f else null) {
        if (waiting) return@WpModal
        Box(frame) {
        if (review != null) DepartureSheet(model, review, sheet, close)
        ui.ai?.let { request ->
            val clipboard = androidx.compose.ui.platform.LocalClipboardManager.current
            if (client != null) key(request) {
                var linked by remember { mutableStateOf(false) }
                val provider = request.connection.provider
                AiConnectSheet(request, client, model.server.orEmpty(), aiSurface(wp.isPhone, wp.device == wordperch.ui.tokens.Device.TABLET),
                    scope, { model.platform.openSignIn(it) }, { clipboard.setText(androidx.compose.ui.text.AnnotatedString(it)) },
                    sheet, {
                        if (ui.ai === request) {
                            ui.ai = null
                            // A new key sends nothing until the reader allows it, once (#17).
                            if (linked && provider in CONSENT_PROVIDERS) scope.launch {
                                if (needsKeyApproval(client, provider, (model.session as? Session.Reader)?.profile?.id)) ui.consentFor = provider
                            }
                        }
                    }, { ui.aiReload++; linked = request.connection.method == "api_key" })
            }
        }
        if (ui.planInfo) WpSheet("ChatGPT connected", sheet) {
            WpText(if (ui.planSample) "The sample uses your ChatGPT plan or credits only after you choose Allow once in WordPerch Personal. You can manage usage in ChatGPT settings."
                else "Eligible requests use your ChatGPT plan or credits. You can manage usage in ChatGPT settings. This preview only connects your account.",
                15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
            WpButton("Got it", close, Modifier.fillMaxWidth())
        }
        ui.pick?.let { pick ->
            WpSheet(pick.title, sheet) {
                Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(if (tv) 6.dp else 2.dp)) {
                    pick.guide?.let { (state, task) ->
                        ModelGuide(state, task, enabled = true) { id -> pick.choose(id); ui.pick = null }
                    }
                    pick.options.forEach { (value, label) ->
                        val i = rememberInteraction()
                        val on = value == pick.selected
                        val lit = tv && i.focused
                        Row(Modifier.fillMaxWidth().height(if (tv) 68.dp else 50.dp).clip(RoundedCornerShape(if (tv) 16.dp else 12.dp)).semantics { selected = on }
                            .wpTap(i, { pick.choose(value); ui.pick = null }).background(if (lit) Color(0xFFF5F5F7) else Color.Transparent)
                            .padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                            WpText(label, if (tv) 26f else 17f, if (lit) Color(0xFF0B0B0C) else c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
                            if (on) WpIconView(WpIcons.check, if (tv) 24f else 18f, if (lit) Color(0xFF0B0B0C) else c.text1)
                        }
                    }
                }
                if (!tv) WpButton("Cancel", { ui.pick = null }, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
            }
        }
        ui.confirm?.let { q ->
            DisposableEffect(q) { onDispose { busy = false } }
            var error by remember(q) { mutableStateOf<String?>(null) }
            WpSheet(q.title, sheet) {
                Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                    WpText(q.body, if (tv) 24f else 15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
                    error?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth()) }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Cancel", { ui.confirm = null }, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                    WpButton(if (busy) "Working…" else q.action, {
                        busy = true
                        scope.launch {
                            runCatching { q.run() }.onSuccess { ui.confirm = null }.onFailure { error = failure(it).message }
                            busy = false
                        }
                    }, Modifier.weight(1f), enabled = !busy)
                }
            }
        }
        ui.consentFor?.let { provider -> if (client != null) ConsentOverlay(model, client, ui, provider, sheet) }
        if (ui.freeTerms && client != null) FreeTermsSheet(model, client, ui, sheet)
        ui.secretFor?.let { slot ->
            val text = rememberTextFieldState()
            var busy by remember(slot) { mutableStateOf(false) }
            var error by remember(slot) { mutableStateOf<String?>(null) }
            fun done() { text.edit { replace(0, length, "") }; ui.secretFor = null }
            WpSheet(slot.title, sheet, onDismiss = { if (!busy) done() }, editing = shortTyping()) {
                Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpText(slot.purpose(), if (tv) 24f else 15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
                    WpField(text, if (slot.provider == "kavita") "Kavita Auth Key" else "API key", Modifier.fillMaxWidth(), icon = null,
                        secret = true, autoFocus = true)
                    WpText("Your server keeps it encrypted. WordPerch won't show it again.", if (tv) 20f else 13f, c.text3, Modifier.fillMaxWidth())
                    error?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth()) }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Cancel", { done() }, Modifier.weight(1f), kind = ButtonKind.SECONDARY, enabled = !busy)
                    WpButton(if (busy) "Checking…" else "Save", {
                        busy = true
                        scope.launch {
                            runCatching { client?.linkCredential(slot.kind, slot.provider, text.text.toString().trim()) }
                                .onSuccess {
                                    done(); ui.page = null; ui.vault++
                                    // A new key sends nothing until the reader allows it, once (#17).
                                    val ask = client != null &&
                                        needsKeyApproval(client, slot.provider, (model.session as? Session.Reader)?.profile?.id)
                                    if (ask) ui.consentFor = slot.provider else ui.note = "Saved. WordPerch won't show it again."
                                }
                                .onFailure { e ->
                                    error = when ((e as? ApiException)?.code) {
                                        "invalid_credential" -> "That wasn't accepted. Check it and try again."
                                        "upstream_identity_changed" -> "That key belongs to another Kavita account. Use the one for the account you signed in with."
                                        else -> failure(e).message
                                    }
                                }
                            busy = false
                        }
                    }, Modifier.weight(1f), enabled = !busy && text.text.isNotBlank())
                }
            }
        }
        ui.libraryLink?.let { library ->
            val text = rememberTextFieldState()
            var busy by remember(library) { mutableStateOf(false) }
            var error by remember(library) { mutableStateOf<String?>(null) }
            fun done() { text.edit { replace(0, length, "") }; ui.libraryLink = null }
            WpSheet("Link ${library.name}", sheet, onDismiss = { if (!busy) done() }, editing = shortTyping()) {
                Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpText("Your account on ${library.name} decides which of its books you see. Only you see them.",
                        if (tv) 24f else 15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
                    WpField(text, library.credential, Modifier.fillMaxWidth(), icon = null, secret = true, autoFocus = true)
                    WpText("Your server keeps it encrypted. WordPerch won't show it again.", if (tv) 20f else 13f, c.text3, Modifier.fillMaxWidth())
                    error?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth()) }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Cancel", { done() }, Modifier.weight(1f), kind = ButtonKind.SECONDARY, enabled = !busy)
                    WpButton(if (busy) "Checking…" else "Link", {
                        busy = true
                        scope.launch {
                            runCatching { client?.linkLibraryAccount(library.id, text.text.toString().trim()) }
                                .onSuccess {
                                    done(); ui.page = null; ui.libraries++
                                    ui.note = "Linked. Books from ${library.name} will appear in your library shortly."
                                }
                                .onFailure { e ->
                                    error = when ((e as? ApiException)?.code) {
                                        "invalid_credential" -> "${library.name} didn't accept that. Check it and try again."
                                        "library_unreachable" -> "${library.name} didn't answer. Try again later."
                                        "library_not_found" -> "Your server's owner no longer lets readers link ${library.name}."
                                        else -> failure(e).message
                                    }
                                }
                            busy = false
                        }
                    }, Modifier.weight(1f), enabled = !busy && text.text.isNotBlank())
                }
            }
        }
        ui.feedback?.let { kind ->
            val text = rememberTextFieldState()
            var share by remember { mutableStateOf(true) }
            var error by remember { mutableStateOf<String?>(null) }
            // A written message is never lost to a stray tap or swipe.
            val draft = rememberDraftGuard(text.text.isNotBlank())
            WpSheet("Tell your server's admin", sheet, editing = shortTyping() && !draft.asking) {
                DraftPrompt(draft, "Discard your message?", "Keep writing") { ui.feedback = null }
                Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    if (!shortTyping()) WpSegmented(listOf("An idea", "A problem"), if (kind == "problem") 1 else 0, { ui.feedback = if (it == 1) "problem" else "idea" }, Modifier.fillMaxWidth())
                    WpField(text, if (kind == "problem") "What happened?" else "What would make WordPerch better?", Modifier.fillMaxWidth(), icon = null, lines = 5)
                    val i = rememberInteraction()
                    Row(Modifier.fillMaxWidth().wpTap(i, { share = !share }).padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Column(Modifier.weight(1f)) {
                            WpText("Include device details", if (tv) 24f else 16f, c.text1, weight = FontWeight.Medium)
                            WpText("The app version and the kind of device. Never your books or notes.", if (tv) 20f else 13f, c.text3)
                        }
                        WpSwitch(share)
                    }
                    error?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth()) }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Cancel", { ui.feedback = null }, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                    WpButton("Send", {
                        scope.launch {
                            val details = if (share) "WordPerch $AppVersion, ${model.platform.device.name.lowercase()}, ${model.platform.deviceName}" else null
                            runCatching { client?.sendFeedback(FeedbackInput(kind, text.text.toString().trim(), diagnostics = details), display) }
                                .onSuccess { ui.feedback = null; ui.note = "Sent. Your server's admin will see it." }
                                .onFailure { error = failure(it).message }
                        }
                    }, Modifier.weight(1f), enabled = text.text.isNotBlank())
                }
            }
        }
        }
    }
}

/* Phone: the categories as grouped rows; one opens as its own page. */

@Composable
private fun PhoneSettings(categories: List<Category>, chosen: Int?, choose: (Int?) -> Unit, name: String,
                          ui: SettingsUi, explanation: (() -> Unit)?, home: () -> Unit) {
    val c = wp.colors
    val listScroll = rememberScrollState()
    val detailScroll = key(chosen) { rememberScrollState() }
    val scroll = when {
        ui.page != null -> key(ui.page?.title) { rememberScrollState() }
        chosen != null -> detailScroll
        else -> listScroll
    }
    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(start = 20.dp, end = 20.dp, top = 2.dp, bottom = 32.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        val open = chosen?.let(categories::getOrNull)
        if (open != null) {
            val page = ui.page
            when {
                page != null -> BackLink(page.parent?.title ?: open.name) { ui.page = page.parent }
                explanation != null -> BackLink("Back to explanation", explanation)
                else -> BackLink("Settings") { choose(null) }
            }
            WpText(page?.title ?: open.heading, 34f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold, letterSpacing = -0.5f, lineHeight = 1.15f)
            if (page != null) page.content(this) else open.content(this)
            return@Column
        }
        Column {
            BackLink("Home", home)
            WpText("Settings", 34f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold, letterSpacing = -0.5f)
        }
        val account = categories.indexOfFirst { it.name == "Account" }
        if (name.isNotBlank()) {
            val i = rememberInteraction()
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Color.White.copy(alpha = 0.06f))
                    .wpTap(i, { if (account >= 0) choose(account) }).padding(horizontal = 16.dp, vertical = 14.dp),
                horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                Initials(name, 52f, 20f)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    WpText(name.substringBefore(" "), 22f, c.text1, weight = FontWeight.Medium, book = true)
                    WpText("Account, sign out, delete profile", 13f, c.text3)
                }
                WpIconView(WpIcons.chevronRight, 18f, c.text4)
            }
        }
        val yours = categories.indexOfFirst { it.name == YOUR_READING }
        if (yours >= 0) Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Color.White.copy(alpha = 0.06f))) {
            CategoryRow(categories[yours], last = true) { choose(yours) }
        }
        val rest = categories.withIndex().filter { it.value.name != "Account" && it.value.name != YOUR_READING }
        listOf(rest.take(4), rest.drop(4)).filter { it.isNotEmpty() }.forEach { group ->
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Color.White.copy(alpha = 0.06f))) {
                group.forEachIndexed { n, (index, category) ->
                    CategoryRow(category, last = n == group.lastIndex) { choose(index) }
                }
            }
        }
    }
}

@Composable
private fun CategoryRow(category: Category, last: Boolean, open: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val rule = Color.White.copy(alpha = 0.08f)
    Row(
        Modifier.fillMaxWidth().height(52.dp).wpTap(i, open)
            .drawBehind { if (!last) drawLine(rule, Offset(58.dp.toPx(), size.height - 0.5f), Offset(size.width, size.height - 0.5f), 1f) }
            .padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(30.dp).clip(RoundedCornerShape(8.dp)).background(Color.White.copy(alpha = 0.12f)), contentAlignment = Alignment.Center) {
            WpIconView(category.icon, 17f, c.text1)
        }
        WpText(category.name, 16f, c.text1, weight = FontWeight.Medium, maxLines = 1)
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) { category.summary?.let { WpText(it, 15f, c.text3, maxLines = 1) } }
        WpIconView(WpIcons.chevronRight, 16f, c.text4)
    }
}

@Composable
private fun BackLink(label: String, onClick: () -> Unit) {
    val i = rememberInteraction()
    val tv = wp.isTv
    val tint = if (tv && i.focused) Color(0xFF0B0B0C) else wp.colors.text1
    Row(Modifier.height(if (tv) 56.dp else 44.dp).clip(RoundedCornerShape(if (tv) 16.dp else 8.dp)).wpTap(i, onClick)
        .background(if (tv && i.focused) Color(0xFFF5F5F7) else Color.Transparent).padding(horizontal = if (tv) 14.dp else 0.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        WpIconView(WpIcons.chevronLeft, if (tv) 26f else 20f, tint)
        WpText(label, if (tv) 24f else 17f, tint)
    }
}

@Composable
private fun Initials(name: String, size: Float, text: Float) {
    val initials = name.split(' ', '-', '.').filter { it.isNotBlank() }.take(2).joinToString("") { it.take(1).uppercase() }.ifEmpty { "?" }
    Box(Modifier.size(size.dp).clip(CircleShape).background(Color(0xFF3A3A3C)), contentAlignment = Alignment.Center) {
        WpText(initials, text, Color.White, weight = FontWeight.SemiBold)
    }
}

/* Tablet: a sidebar of categories beside the chosen one's options. */

private const val YOUR_READING = "Your reading"

/** The sidebar's order: Your reading first, under the reader's name, then the rest as listed. */
private fun sidebarOrder(categories: List<Category>): List<IndexedValue<Category>> =
    categories.withIndex().sortedBy { if (it.value.name == YOUR_READING) -1 else it.index }

@Composable
private fun TabletSettings(categories: List<Category>, chosen: Int, choose: (Int) -> Unit, name: String,
                           ui: SettingsUi, explanation: (() -> Unit)?) {
    val c = wp.colors
    Row(Modifier.fillMaxSize().padding(start = 40.dp, end = 40.dp, top = 80.dp)) {
        Column(Modifier.width(250.dp).fillMaxHeight().verticalScroll(rememberScrollState()).padding(bottom = 40.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            if (name.isNotBlank()) {
                Row(Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 18.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Initials(name, 44f, 17f)
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        WpText(name.substringBefore(' '), 17f, c.text1, weight = FontWeight.SemiBold)
                        WpText("Your Kavita account", 12f, c.text3)
                    }
                }
            }
            sidebarOrder(categories).forEach { (n, category) ->
                val i = rememberInteraction()
                val on = n == chosen
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 44.dp).clip(RoundedCornerShape(10.dp)).semantics { selected = on }
                    .wpTap(i, { choose(n) }).background(if (on) Color.White.copy(alpha = 0.18f) else Color.Transparent)
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
                ) {
                    WpIconView(category.icon, 18f, if (on) c.text1 else c.text2)
                    WpText(category.name, 16f, if (on) c.text1 else c.text2, weight = if (on) FontWeight.SemiBold else FontWeight.Medium)
                }
            }
        }
        Column(Modifier.padding(start = 28.dp, top = 4.dp).width(720.dp).fillMaxHeight()
            .verticalScroll(key(chosen, ui.page?.title) { rememberScrollState() }).padding(bottom = 60.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)) {
            val open = categories[chosen.coerceIn(categories.indices)]
            val page = ui.page
            if (page != null) BackLink(page.parent?.title ?: open.name) { ui.page = page.parent }
            else if (explanation != null) BackLink("Back to explanation", explanation)
            WpText(page?.title ?: open.heading, 30f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
            if (page != null) page.content(this) else open.content(this)
        }
    }
}

/* TV: the same split at ten feet, with the remote's focus as the one white row. */

@Composable
private fun TvSettings(categories: List<Category>, chosen: Int, choose: (Int) -> Unit, ui: SettingsUi, serverName: String) {
    val c = wp.colors
    // The remote starts on the chosen section, so the first press moves rather than only landing somewhere.
    val start = ui.tvSection
    LaunchedEffect(Unit) { runCatching { kotlinx.coroutines.delay(60); start.requestFocus() } }
    Box(Modifier.fillMaxSize()) {
        WpText("Settings", 56f, c.text1, Modifier.padding(start = 90.dp, top = 70.dp).semantics { heading() }, weight = FontWeight.Bold, letterSpacing = -1f)
        Column(Modifier.padding(start = 90.dp, top = 170.dp).width(560.dp).height(800.dp).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(2.dp)) {
            sidebarOrder(categories).forEach { (n, category) ->
                val i = rememberInteraction()
                val on = n == chosen
                val lit = i.focused
                // Moving onto a category shows its options, as the remote passes over it.
                LaunchedEffect(lit) { if (lit && n != chosen) choose(n) }
                Row(
                    Modifier.fillMaxWidth().height(60.dp).then(if (n == chosen) Modifier.focusRequester(start) else Modifier)
                        .semantics { selected = on }.wpTap(i, { choose(n) }).clip(RoundedCornerShape(18.dp))
                        .background(if (lit) Color(0xFFF5F5F7) else if (on) Color.White.copy(alpha = 0.12f) else Color.Transparent).padding(horizontal = 22.dp),
                    horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically,
                ) {
                    val tint = if (lit) Color(0xFF0B0B0C) else if (on) c.text1 else c.text3
                    WpIconView(category.icon, 26f, tint)
                    WpText(category.name, 26f, tint, weight = if (on || lit) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
                }
            }
        }
        WpText("WordPerch $AppVersion, connected to $serverName", 24f, c.text3, Modifier.padding(start = 90.dp, top = 1000.dp))
        Box(Modifier.padding(start = 720.dp, top = 170.dp).width(1.dp).height(830.dp).background(Color.White.copy(alpha = 0.08f)))
        Column(Modifier.padding(start = 790.dp, top = 170.dp).width(1040.dp).fillMaxHeight()
            .verticalScroll(key(chosen, ui.page?.title) { rememberScrollState() }).padding(bottom = 60.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val page = ui.page
            if (page != null) {
                BackLink(page.parent?.title ?: categories[chosen.coerceIn(categories.indices)].name) { ui.page = page.parent }
                WpText(page.title, 34f, c.text1, Modifier.padding(start = 22.dp, bottom = 8.dp).semantics { heading() }, weight = FontWeight.SemiBold)
                page.content(this)
            } else categories[chosen.coerceIn(categories.indices)].content(this)
        }
    }
}

/**
 * Settings → Reading apps (#129): the OPDS catalog address and a password for each other e-reader app. A password is
 * shown once, opens only the catalog, and can be revoked; each one lists what it downloaded.
 */
@Composable
private fun ReadingApps(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var apps by remember(client) { mutableStateOf<List<ReadingAppPassword>?>(null) }
    var made by remember(client) { mutableStateOf<ReadingAppCreated?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    val label = rememberTextFieldState()
    suspend fun reload() {
        try { apps = client.readingApps().passwords } catch (e: Throwable) { message = failure(e).message }
    }
    LaunchedEffect(client) { reload() }
    fun copy(what: String, text: String) {
        ui.note = when (model.platform.share(text)) {
            wordperch.ui.screens.Shared.COPIED -> "$what copied."
            wordperch.ui.screens.Shared.SHARED -> null
            wordperch.ui.screens.Shared.NONE -> "Select the $what to copy it."
        }
    }
    val catalog = client.opdsCatalog
    Group("Catalog address", "Add this as an OPDS catalog in your reading app, then sign in with a username and password made below.") {
        Option("OPDS catalog", Trailing.Action("Copy", ButtonKind.SECONDARY) { copy("address", catalog) }, catalog)
    }
    made?.let { created ->
        Group("Password for ${created.password.label}", "Shown this once. Enter it in your reading app now: WordPerch keeps only a fingerprint of it.") {
            Option("Username", Trailing.Action("Copy", ButtonKind.SECONDARY) { copy("username", created.password.login) }, created.password.login)
            Option("Password", Trailing.Action("Copy", ButtonKind.SECONDARY) { copy("password", created.secret) }, created.secret)
            Option("I've entered it", Trailing.Action("Done", ButtonKind.DIMMED) { made = null })
        }
    }
    Group("Add a reading app") {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            fun add() {
                // A name is only for telling apps apart later; without one the password is still made.
                val name = label.text.toString().trim().ifEmpty { "Reading app" }.take(60)
                scope.launch {
                    message = try {
                        made = client.createReadingApp(name)
                        label.edit { replace(0, length, "") }
                        reload()
                        null
                    } catch (e: ApiException) {
                        if (e.code == "reading_app_limit") "You have 20 reading apps. Revoke one you no longer use first." else failure(e).message
                    } catch (e: Throwable) {
                        failure(e).message
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpField(label, "Name, such as Kitchen tablet", Modifier.weight(1f), icon = null, onDone = { add() })
                WpButton("Make password", { add() }, kind = ButtonKind.SECONDARY)
            }
            message?.let { WpText(it, 13f, wp.colors.text3, lineHeight = 18f / 13f) }
        }
    }
    val list = apps
    Group("Your reading apps", "Revoking a password stops that app at its next request. Its downloads stay listed here.") {
        when {
            list == null -> Option("Loading", Trailing.None)
            list.isEmpty() -> Option("None yet", Trailing.None, "Each app you add appears here with what it downloaded.")
            else -> for (app in list) {
                val now = readingAppNow()
                val used = app.lastUsedAt?.let { "Last used ${readingAppAgo(it, now).lowercase()}" } ?: "Not used yet"
                val books = when (app.downloads) { 0 -> "no downloads"; 1 -> "1 download"; else -> "${app.downloads} downloads" }
                val latest = app.recent.firstOrNull()?.let { ", latest: ${it.title}" }.orEmpty()
                val about = "${app.login} · $used · $books$latest"
                if (app.revokedAt != null) Option(app.label, Trailing.Value("Revoked"), about)
                else Option(app.label, Trailing.Action("Revoke", ButtonKind.DIMMED) {
                    ui.confirm = Confirm("Revoke ${app.label}?", "That app can't browse or download your books after this. You can make a new password any time.", "Revoke") {
                        client.revokeReadingApp(app.id)
                        reload()
                    }
                }, about)
            }
        }
    }
}

/**
 * Settings → Plugins (#95): the registry plugins the owner approved, each with its publisher and what it may do. A
 * plugin serves this reader only while they have it on.
 */
@Composable
private fun ReaderPlugins(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var plugins by remember(client) { mutableStateOf<List<ReaderPlugin>?>(null) }
    var problem by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(client) {
        try { plugins = client.readerPlugins().plugins } catch (e: Throwable) { problem = failure(e).message }
    }
    val list = plugins
    Group("Plugins your server allows", "A plugin runs for you only while it's on. Turning one off stops it at once; what it stored stays on your server.") {
        when {
            list == null -> Option(problem ?: "Loading", Trailing.None)
            list.isEmpty() -> Option("None yet", Trailing.None, "When your server's owner allows a plugin, it appears here for you to turn on.")
            else -> for (plugin in list) {
                val may = plugin.permissions.map(::pluginAccess)
                val about = listOfNotNull(plugin.description.takeIf { it.isNotBlank() }, "From ${plugin.publisher}.",
                    may.takeIf { it.isNotEmpty() }?.joinToString("; ", "It may: ", "."))
                Option(plugin.name, Trailing.Toggle(plugin.on) { on ->
                    scope.launch {
                        try {
                            val changed = client.choosePlugin(plugin.id, on)
                            plugins = plugins?.map { if (it.id == changed.id) changed else it }
                        } catch (e: Throwable) {
                            ui.note = failure(e).message
                        }
                    }
                }, about.joinToString(" "))
            }
        }
    }
}

/** What a plugin's permission lets it do, in a reader's words. */
private fun pluginAccess(permission: String): String = when {
    permission == "library:read" -> "read book titles and details in the library"
    permission == "storage" -> "keep its own data on your server"
    permission == "text:read" -> "read passages, only as far as you've read"
    permission.startsWith("network:") -> "send requests to ${permission.removePrefix("network:")}"
    else -> permission
}

/**
 * Settings → AI agents (#109): the MCP address and a token for each of the reader's own AI agents. A token is shown
 * once and opens only /mcp. It reads what the reader can; Allow changes lets it add notes and bookmarks. Each quote and
 * change is listed under the token, and a token can be revoked.
 */
@Composable
private fun AgentTokens(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var tokens by remember(client) { mutableStateOf<List<AgentToken>?>(null) }
    var made by remember(client) { mutableStateOf<AgentTokenCreated?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    var allowNew by remember { mutableStateOf(false) }
    val label = rememberTextFieldState()
    suspend fun reload() {
        try { tokens = client.agentTokens().tokens } catch (e: Throwable) { message = failure(e).message }
    }
    LaunchedEffect(client) { reload() }
    fun copy(what: String, text: String) {
        ui.note = when (model.platform.share(text)) {
            wordperch.ui.screens.Shared.COPIED -> "$what copied."
            wordperch.ui.screens.Shared.SHARED -> null
            wordperch.ui.screens.Shared.NONE -> "Select the $what to copy it."
        }
    }
    val endpoint = client.mcpEndpoint
    Group("Server address", "Add this as a remote MCP server in your AI app, and send the token made below as a Bearer token.") {
        Option("MCP address", Trailing.Action("Copy", ButtonKind.SECONDARY) { copy("address", endpoint) }, endpoint)
    }
    made?.let { created ->
        Group("Token for ${created.token.label}", "Shown this once. Add it to your AI app now: WordPerch keeps only a fingerprint of it.") {
            Option("Token", Trailing.Action("Copy", ButtonKind.SECONDARY) { copy("token", created.secret) }, created.secret)
            Option("I've added it", Trailing.Action("Done", ButtonKind.DIMMED) { made = null })
        }
    }
    Group("Add an agent") {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            fun add() {
                // A name is only for telling agents apart later; without one the token is still made.
                val name = label.text.toString().trim().ifEmpty { "AI agent" }.take(60)
                scope.launch {
                    message = try {
                        made = client.createAgentToken(name, allowNew)
                        label.edit { replace(0, length, "") }
                        allowNew = false
                        reload()
                        null
                    } catch (e: ApiException) {
                        if (e.code == "agent_token_limit") "You have 10 agent tokens. Revoke one you no longer use first." else failure(e).message
                    } catch (e: Throwable) {
                        failure(e).message
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpField(label, "Name, such as Desk assistant", Modifier.weight(1f), icon = null, onDone = { add() })
                WpButton("Make token", { add() }, kind = ButtonKind.SECONDARY)
            }
            message?.let { WpText(it, 13f, wp.colors.text3, lineHeight = 18f / 13f) }
        }
        Option("Allow changes", Trailing.Toggle(allowNew) { allowNew = it }, "Lets the new agent add notes and bookmarks. Off, it can only read.")
    }
    val list = tokens
    when {
        list == null -> Group("Your agents") { Option("Loading", Trailing.None) }
        list.isEmpty() -> Group("Your agents") { Option("None yet", Trailing.None, "Each agent you add appears here with what it quoted and changed.") }
        else -> {
            val now = readingAppNow()
            for (token in list.filter { it.revokedAt == null }) {
                val used = token.lastUsedAt?.let { "last used ${readingAppAgo(it, now).lowercase()}" } ?: "not used yet"
                val changes = when (token.changes) { 0 -> "no changes"; 1 -> "1 change"; else -> "${token.changes} changes" }
                Group(token.label, "Token ending ${token.hint} · $used · $changes") {
                    Option("Allow changes", Trailing.Toggle(token.allowChanges) { allow ->
                        scope.launch {
                            try {
                                val changed = client.allowAgentChanges(token.id, allow)
                                tokens = tokens?.map { if (it.id == changed.id) changed else it }
                            } catch (e: Throwable) {
                                ui.note = failure(e).message
                            }
                        }
                    }, "Adds notes and bookmarks to your books. Off, it can only read.")
                    for (activity in token.recent.take(3)) Option(activity.summary, Trailing.Value(readingAppAgo(activity.at, now)))
                    Option("Revoke token", Trailing.Action("Revoke", ButtonKind.DIMMED) {
                        ui.confirm = Confirm("Revoke ${token.label}?", "That agent can't reach your library after this. You can make a new token any time.", "Revoke") {
                            client.revokeAgentToken(token.id)
                            reload()
                        }
                    })
                }
            }
            val revoked = list.filter { it.revokedAt != null }
            if (revoked.isNotEmpty()) Group("Revoked", "What these agents did stays listed.") {
                for (token in revoked) {
                    val changes = when (token.changes) { 0 -> "no changes"; 1 -> "1 change"; else -> "${token.changes} changes" }
                    Option(token.label, Trailing.Value("Revoked"), "Token ending ${token.hint} · $changes")
                }
            }
        }
    }
}

/** How long a reader's new key lasts, in days; "never" for none. */
private val apiKeyLifetimes = listOf("30" to "30 days", "90" to "90 days", "365" to "1 year", "never" to "No expiry")

/**
 * Settings → API keys (#149): keys for the reader's own scripts. Each holds chosen scopes and, if the reader likes, only
 * some of their libraries, and lasts a chosen time. The secret shows once; every request a key makes is listed under it,
 * and a key can be revoked. AI agents keep their own tokens over MCP, one tap away.
 */
@Composable
private fun ApiKeys(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var list by remember(client) { mutableStateOf<wordperch.client.ApiKeyList?>(null) }
    var made by remember(client) { mutableStateOf<wordperch.client.ApiKeyCreated?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    var scopes by remember { mutableStateOf(setOf("library:read")) }
    var allLibraries by remember { mutableStateOf(true) }
    var libraries by remember { mutableStateOf(emptySet<String>()) }
    var lifetime by remember { mutableStateOf("90") }
    val label = rememberTextFieldState()
    suspend fun reload() {
        try { list = client.apiKeys() } catch (e: Throwable) { message = failure(e).message }
    }
    LaunchedEffect(client) { reload() }
    fun copy(what: String, text: String) {
        ui.note = when (model.platform.share(text)) {
            wordperch.ui.screens.Shared.COPIED -> "$what copied."
            wordperch.ui.screens.Shared.SHARED -> null
            wordperch.ui.screens.Shared.NONE -> "Select the $what to copy it."
        }
    }
    val endpoint = client.apiEndpoint
    Group("API address", "Send requests here with the key made below as a Bearer token.") {
        Option("Address", Trailing.Action("Copy", ButtonKind.SECONDARY) { copy("address", endpoint) }, endpoint)
    }
    made?.let { created ->
        Group("Key for ${created.key.label}", "Shown this once. Add it to your script now: WordPerch keeps only a fingerprint of it.") {
            Option("Key", Trailing.Action("Copy", ButtonKind.SECONDARY) { copy("key", created.secret) }, created.secret)
            Option("I've added it", Trailing.Action("Done", ButtonKind.DIMMED) { made = null })
        }
    }
    val choices = list?.libraries.orEmpty()
    Group("Make a key") {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            fun add() {
                val name = label.text.toString().trim().ifEmpty { "Script" }.take(60)
                val chosen = if (allLibraries) null else libraries.toList()
                if (scopes.isEmpty()) { message = "Choose at least one thing the key may do."; return }
                if (chosen != null && chosen.isEmpty()) { message = "Choose at least one library, or turn on All libraries."; return }
                scope.launch {
                    message = try {
                        made = client.createApiKey(wordperch.client.ApiKeyInput(name, wordperch.ui.screens.setup.apiKeyScopes.map { it.first }.filter { it in scopes },
                            chosen, lifetime.toIntOrNull()))
                        label.edit { replace(0, length, "") }
                        reload()
                        null
                    } catch (e: ApiException) {
                        if (e.code == "api_key_limit") "You have 20 live keys. Revoke one you no longer use first." else failure(e).message
                    } catch (e: Throwable) {
                        failure(e).message
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpField(label, "Name, such as Journal sync", Modifier.weight(1f), icon = null, onDone = { add() })
                WpButton("Make key", { add() }, kind = ButtonKind.SECONDARY)
            }
            message?.let { WpText(it, 13f, wp.colors.text3, lineHeight = 18f / 13f) }
        }
        for ((id, words) in wordperch.ui.screens.setup.apiKeyScopes) Option(words, Trailing.Toggle(id in scopes) { on ->
            scopes = if (on) scopes + id else scopes - id
        })
        Option("Expires", Trailing.Next(apiKeyLifetimes.first { it.first == lifetime }.second) {
            ui.pick = Pick("Expires", apiKeyLifetimes, lifetime) { lifetime = it }
        })
    }
    if (choices.size > 1) Group("Libraries", "A key limited to some libraries sees nothing in the others.") {
        Option("All libraries", Trailing.Toggle(allLibraries) { allLibraries = it }, "Includes libraries you're given later.")
        if (!allLibraries) for (library in choices) Option(library.name, Trailing.Toggle(library.id in libraries) { on ->
            libraries = if (on) libraries + library.id else libraries - library.id
        })
    }
    val keys = list?.keys
    val date: (Long) -> String = { wordperch.ui.screens.setup.dateOf(it) }
    when {
        keys == null -> Group("Your keys") { Option("Loading", Trailing.None) }
        keys.none { it.revokedAt == null && !it.expired } -> Group("Your keys") {
            Option("None yet", Trailing.None, "Each key you make appears here with its latest requests.")
        }
        else -> for (key in keys.filter { it.revokedAt == null && !it.expired }) {
            Group(key.label, wordperch.ui.screens.setup.apiKeyLine(key, date)) {
                Option("Can", Trailing.Value(""), wordperch.ui.screens.setup.apiKeyScopeWords(key.scopes))
                key.libraries?.let { ids ->
                    Option("Libraries", Trailing.Value(""), ids.joinToString(", ") { id -> choices.firstOrNull { it.id == id }?.name ?: "A library you no longer see" })
                }
                for (use in key.recent.take(3)) Option("${use.method} ${use.path}", Trailing.Value("${use.status} · ${date(use.at)}"))
                Option("Revoke key", Trailing.Action("Revoke", ButtonKind.DIMMED) {
                    ui.confirm = Confirm("Revoke ${key.label}?", "Scripts using this key are refused from their next request. You can make a new key any time.", "Revoke") {
                        client.revokeApiKey(key.id)
                        reload()
                    }
                })
            }
        }
    }
    val ended = keys.orEmpty().filter { it.revokedAt != null || it.expired }
    if (ended.isNotEmpty()) Group("Revoked and expired", "Their requests stay listed for 90 days.") {
        for (key in ended) Option(key.label, Trailing.Value(if (key.revokedAt != null) "Revoked" else "Expired"), wordperch.ui.screens.setup.apiKeyLine(key, date))
    }
    if (model.permissions.intelligence) Group("AI agents", "AI apps connect over MCP with their own tokens.") {
        Option("AI agents", Trailing.Next { ui.page = Page("AI agents") { AgentTokens(model, ui) } })
    }
}

/**
 * Settings → a plugin's page (#107): one row for each plugin that adds a settings view, opening its page. The page is
 * the plugin's view, drawn with the kit; its switches, choices and buttons run on the server.
 */
@Composable
private fun PluginPages(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val views = wordperch.ui.screens.rememberLoad("settings", client) { client.pluginViews("settings") }
    val ready = (views.state as? wordperch.ui.screens.Load.Ready)?.value
    if (ready.isNullOrEmpty()) return
    Group("Plugin settings", "Each page comes from a plugin your server runs. What you change there is kept on your server.") {
        for (view in ready) {
            val title = (view.node as? wordperch.client.ViewNode.Section)?.title ?: view.pluginName
            Option(title, Trailing.Next { ui.page = Page(title) { PluginView(model, view, "settings", Modifier.fillMaxWidth(), card = false) } },
                if (title != view.pluginName) "From ${view.pluginName}" else null)
        }
    }
}

/** What each event is called in Settings → Automations (#108). */
private val automationEvents = linkedMapOf(
    "highlight.created" to "Highlights", "note.created" to "Notes", "book.finished" to "Finished books",
    "chapter.completed" to "Completed chapters", "quiz.completed" to "Finished quizzes", "book.added" to "New books in your library",
)

private fun automationTarget(target: String) = when (target) {
    "markdown" -> "Markdown folder"
    "webhook" -> "Webhook"
    "readwise" -> "Readwise"
    else -> "Plugin"
}

private fun automationState(result: AutomationResult?, now: Long): String = when (result?.state) {
    null -> "Nothing sent yet"
    "delivered" -> "Sent ${readingAppAgo(result.at, now).lowercase()}"
    "skipped" -> "Skipped ${readingAppAgo(result.at, now).lowercase()}"
    "retrying" -> "Trying again soon"
    else -> "Stopped ${readingAppAgo(result.at, now).lowercase()}"
}

/**
 * Settings → Automations (#108): each automation sends the events the reader chose to one place, at least once and in
 * order, retrying when that place is down. A webhook's signing secret is shown once. Each automation can be paused,
 * tested, retried and deleted, and lists its recent sends.
 */
@Composable
private fun Automations(model: AppModel, ui: SettingsUi) {
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var list by remember(client) { mutableStateOf<AutomationList?>(null) }
    var made by remember(client) { mutableStateOf<AutomationCreated?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    var chosen by remember { mutableStateOf<AutomationTarget?>(null) }
    var events by remember { mutableStateOf(setOf("highlight.created", "note.created")) }
    var open by remember { mutableStateOf<String?>(null) }
    var sends by remember { mutableStateOf<List<AutomationDelivery>?>(null) }
    val name = rememberTextFieldState()
    val detail = rememberTextFieldState()
    suspend fun reload() {
        try { list = client.automations() } catch (e: Throwable) { message = failure(e).message }
    }
    LaunchedEffect(client) { reload() }
    made?.let { created ->
        val secret = created.secret
        if (secret != null) Group("Signing secret for ${created.automation.label}", "Shown this once. Your receiver checks each request's X-WordPerch-Signature with it.") {
            Option("Secret", Trailing.Action("Copy", ButtonKind.SECONDARY) {
                ui.note = when (model.platform.share(secret)) {
                    wordperch.ui.screens.Shared.COPIED -> "Secret copied."
                    wordperch.ui.screens.Shared.SHARED -> null
                    wordperch.ui.screens.Shared.NONE -> "Select the secret to copy it."
                }
            }, secret)
            Option("I've saved it", Trailing.Action("Done", ButtonKind.DIMMED) { made = null })
        }
    }
    val current = list
    if (current == null) { Group("Automations") { Option(message ?: "Loading", Trailing.None) }; return }
    Group("Add an automation", "Choose where to send, then what.") {
        for (target in current.targets) {
            val key = target.target + (target.hook?.let { ":${target.plugin}:$it" } ?: "")
            val selected = chosen?.let { it.target + (it.hook?.let { h -> ":${it.plugin}:$h" } ?: "") } == key
            Option(target.label, when {
                !target.available -> Trailing.Value("Off")
                selected -> Trailing.Action("Cancel", ButtonKind.DIMMED) { chosen = null }
                else -> Trailing.Action("Set up", ButtonKind.SECONDARY) {
                    chosen = target
                    events = events.filter { it in target.events }.toSet().ifEmpty { setOf(target.events.first()) }
                    detail.edit { replace(0, length, "") }
                }
            }, target.reason ?: when (target.target) {
                "markdown" -> "A file for each book, with its highlights and notes, in a folder on this server."
                "webhook" -> "Each event as signed JSON to an address you choose."
                "readwise" -> "Each highlight and note to your Readwise library."
                else -> "From the plugin ${target.plugin}."
            })
        }
    }
    chosen?.let { target ->
        Group("What to send") {
            for (kind in target.events) Option(automationEvents[kind] ?: kind, Trailing.Toggle(kind in events) { on ->
                events = if (on) events + kind else (events - kind).ifEmpty { events }
            })
        }
        Group("Details") {
            Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                WpField(name, "Name, such as Book club", icon = null)
                when (target.target) {
                    "webhook" -> WpField(detail, "https:// address", icon = null, keyboard = androidx.compose.ui.text.input.KeyboardType.Uri)
                    "markdown" -> WpField(detail, "Folder, such as Reading", icon = null)
                    "readwise" -> WpField(detail, "Readwise access token", icon = null, secret = true)
                }
                WpButton("Add automation", {
                    scope.launch {
                        val text = detail.text.toString().trim()
                        val input = AutomationInput(target.target, name.text.toString().trim().ifEmpty { target.label }.take(60), events.toList(),
                            url = text.takeIf { target.target == "webhook" }, folder = text.takeIf { target.target == "markdown" },
                            token = text.takeIf { target.target == "readwise" }, plugin = target.plugin, hook = target.hook)
                        message = try {
                            made = client.createAutomation(input)
                            name.edit { replace(0, length, "") }
                            detail.edit { replace(0, length, "") }
                            chosen = null
                            reload()
                            null
                        } catch (e: ApiException) {
                            when (e.code) {
                                "invalid_automation" -> when (target.target) {
                                    "webhook" -> "Use an https:// address."
                                    "markdown" -> "Use a folder name of letters, numbers, spaces and dashes."
                                    else -> "Check the details and try again."
                                }
                                "automation_limit" -> "You have 20 automations. Delete one you no longer use first."
                                else -> failure(e).message
                            }
                        } catch (e: Throwable) {
                            failure(e).message
                        }
                    }
                }, kind = ButtonKind.SECONDARY)
                message?.let { WpText(it, 13f, wp.colors.text3, lineHeight = 18f / 13f) }
            }
        }
    }
    if (current.automations.isEmpty()) {
        Group("Your automations") { Option("None yet", Trailing.None, "Each automation you add appears here with what it last sent.") }
        return
    }
    val now = readingAppNow()
    for (automation in current.automations) {
        val what = automation.events.joinToString(", ") { (automationEvents[it] ?: it).lowercase() }.replaceFirstChar(Char::uppercase)
        val waiting = if (automation.waiting > 0) " · ${automation.waiting} waiting" else ""
        Group(automation.label, "${automationTarget(automation.target)} · $what · ${automationState(automation.last, now)}$waiting") {
            automation.last?.detail?.let { Option(it, Trailing.None) }
            Option("Paused", Trailing.Toggle(automation.paused) { paused ->
                scope.launch {
                    try { client.changeAutomation(automation.id, AutomationChange(paused = paused)); reload() }
                    catch (e: Throwable) { ui.note = failure(e).message }
                }
            }, "While paused, nothing is sent; what happens is kept and sent in order when you resume.")
            Option("Send a test", Trailing.Action("Test", ButtonKind.SECONDARY) {
                scope.launch {
                    ui.note = try {
                        val result = client.testAutomation(automation.id)
                        if (result.state == "delivered") "It worked. ${result.detail.orEmpty()}".trim() else result.detail ?: "It didn't work."
                    } catch (e: Throwable) { failure(e).message }
                }
            }, "Checks it can reach where it sends, without sending your reading.")
            if (automation.last?.state == "failed") Option("Try failed sends again", Trailing.Action("Retry", ButtonKind.SECONDARY) {
                scope.launch {
                    try { client.retryAutomation(automation.id); reload() } catch (e: Throwable) { ui.note = failure(e).message }
                }
            })
            Option("Recent sends", Trailing.Action(if (open == automation.id) "Hide" else "Show", ButtonKind.SECONDARY) {
                if (open == automation.id) { open = null; sends = null } else {
                    open = automation.id; sends = null
                    scope.launch { sends = try { client.automationDeliveries(automation.id).deliveries } catch (e: Throwable) { ui.note = failure(e).message; emptyList() } }
                }
            })
            if (open == automation.id) {
                val recent = sends
                when {
                    recent == null -> Option("Loading", Trailing.None)
                    recent.isEmpty() -> Option("Nothing sent yet", Trailing.None)
                    else -> for (send in recent.take(10)) Option(automationEvents[send.kind] ?: send.kind,
                        Trailing.Value(when (send.state) { "delivered" -> "Sent"; "skipped" -> "Skipped"; "pending" -> "Waiting"; else -> "Stopped" }),
                        listOfNotNull(readingAppAgo(send.happenedAt, now), send.detail).joinToString(" · "))
                }
            }
            Option("Delete automation", Trailing.Action("Delete", ButtonKind.DIMMED) {
                ui.confirm = Confirm("Delete ${automation.label}?", "Nothing more is sent, and what was waiting is dropped. What was already sent stays where it went.", "Delete") {
                    client.deleteAutomation(automation.id)
                    reload()
                }
            })
        }
    }
}

@OptIn(kotlin.time.ExperimentalTime::class)
private fun readingAppNow(): Long = kotlin.time.Clock.System.now().epochSeconds

private fun readingAppAgo(at: Long, now: Long): String {
    val s = (now - at).coerceAtLeast(0)
    return when {
        s < 60 -> "Just now"
        s < 3600 -> "${s / 60} min ago"
        s < 86_400 -> "${s / 3600} h ago"
        s < 2 * 86_400 -> "Yesterday"
        else -> "${s / 86_400} days ago"
    }
}

/** Lets a signed-in reader approve the code a TV shows, after checking which TV asked. */
@Composable
private fun ApprovePairing(model: AppModel, paired: suspend () -> Unit) {
    val code = rememberTextFieldState()
    var candidate by remember { mutableStateOf<PairingCandidate?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val client = model.client ?: return
    fun find() {
        if (code.text.length < 4) return
        scope.launch {
            message = try {
                candidate = client.reviewPairing(code.text.toString())
                null
            } catch (e: ApiException) {
                "No TV is waiting with that code. Check it, or scan the code the TV shows now: a TV drops its old code when it makes a new one."
            } catch (e: Throwable) {
                failure(e).message
            }
        }
    }
    // The code from a TV's scanned QR code, after signing in if need be (#138): look the TV up at once, so the
    // reader only has to check its name and approve.
    val scanned = model.pendingPair
    LaunchedEffect(scanned) {
        scanned ?: return@LaunchedEffect
        model.pairTaken()
        code.edit { replace(0, length, scanned) }
        find()
    }
    Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpText("Open WordPerch on your TV and enter the code it shows, or scan it with your camera.", 13f, wp.colors.text3, lineHeight = 18f / 13f)
        val pending = candidate
        if (pending == null) {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpField(code, "Code from the TV", Modifier.weight(1f), icon = WpIcons.tv, onDone = { find() })
                WpButton("Find TV", { find() }, kind = ButtonKind.SECONDARY, enabled = code.text.length >= 4)
            }
        } else {
            WpText("Pair “${pending.name}”? It will be able to show your library and reading position.", 15f, wp.colors.text1)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpButton("Pair", {
                    scope.launch {
                        message = try {
                            client.approvePairing(pending, code.text.toString())
                            code.edit { replace(0, length, "") }
                            paired()
                            "Paired. ${pending.name} can now show your library."
                        } catch (e: Throwable) {
                            failure(e).message
                        }
                        candidate = null
                    }
                })
                WpButton("Cancel", { candidate = null }, kind = ButtonKind.DIMMED)
            }
        }
        message?.let { WpText(it, 13f, wp.colors.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }) }
    }
}

/** This year by the device's clock (UTC), from the days since 1970 by the civil-calendar rule. */
@OptIn(kotlin.time.ExperimentalTime::class)
internal fun currentYear(): Int {
    val days = kotlin.time.Clock.System.now().toEpochMilliseconds().floorDiv(86_400_000L) + 719_468
    val era = days.floorDiv(146_097)
    val doe = days - era * 146_097
    val yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365
    val doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
    val mp = (5 * doy + 2) / 153
    val month = if (mp < 10) mp + 3 else mp - 9
    return (yoe + era * 400 + if (month <= 2) 1 else 0).toInt()
}

@Composable
private fun TabPreview(style: Appearance, chats: Boolean, move: ((Int, Int) -> Unit)? = null) {
    val c = wp.colors
    val phone = wp.isPhone
    val tv = wp.isTv
    val tabs = style.destinations(phone, chats)
    val bar = RoundedCornerShape(36.dp)
    val onMove by rememberUpdatedState(move)
    var dragging by remember { mutableStateOf<Int?>(null) }
    var shift by remember { mutableFloatStateOf(0f) }
    val drag = if (move == null || tv) Modifier else Modifier.pointerInput(tabs.map { it.id }) {
        try {
            detectHorizontalDragGestures(
                onDragStart = { point ->
                    dragging = (point.x / size.width * tabs.size).toInt().coerceIn(tabs.indices)
                    shift = 0f
                },
                onDragCancel = { dragging = null },
                onDragEnd = {
                    dragging?.let { from -> onMove?.invoke(from, (shift * tabs.size / size.width).roundToInt()) }
                    dragging = null
                },
            ) { _, dx ->
                val step = size.width.toFloat() / tabs.size
                dragging?.let { shift = (shift + dx).coerceIn(-it * step, (tabs.lastIndex - it) * step) }
            }
        } finally {
            dragging = null
        }
    }
    Row(Modifier.fillMaxWidth().clip(bar).background(c.raised).padding(5.dp).then(drag)) {
        tabs.forEachIndexed { index, tab ->
            val active = style.start == tab.id
            val held = index == dragging
            Column(Modifier.weight(1f).zIndex(if (held) 1f else 0f).graphicsLayer {
                translationX = if (held) shift else 0f
            }.clip(bar).background(if (held || active) c.selected else Color.Transparent)
                .padding(vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpIconView(tab.icon, if (tv) 26f else 20f, if (active) c.text1 else c.text2)
                if (style.labels) WpText(tab.label, if (tv) 18f else 12f, c.text1, maxLines = 1)
            }
        }
    }
}

@Composable
private fun PlayerPreview(style: Appearance) {
    val c = wp.colors
    val size = if (style.compactPlayer) 18f else if (wp.isTv) 34f else 24f
    Column(Modifier.fillMaxWidth().padding(16.dp), horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (style.sentence) WpText("The quiet hour before anyone else was awake…", 16f, c.text2, book = true)
        Row(horizontalArrangement = Arrangement.spacedBy(24.dp), verticalAlignment = Alignment.CenterVertically) {
            if (!style.compactPlayer && style.playerArt) WpIconView(WpIcons.bookOpen, size, c.text2)
            WpIconView(WpIcons.rotateCcw, size, c.text2)
            WpIconView(WpIcons.play, size * 1.35f, c.text1)
            WpIconView(WpIcons.rotateCw, size, c.text2)
        }
    }
}

@Composable
private fun ArrangeTabs(model: AppModel) {
    val style = model.style.value
    val phone = wp.isPhone
    val tv = wp.isTv
    val c = wp.colors
    val chats = model.hasChats
    val tabs = style.destinations(phone, chats)
    TabPreview(style, chats) { from, delta ->
        if (delta != 0) model.style.apply(style.moveTab(phone, from, delta, chats))
    }
    Group(if (tv) "Tab order" else "Drag a tab above or use the arrows", "The bar updates as you go.") {
        tabs.forEachIndexed { index, tab ->
            Row(Modifier.fillMaxWidth().padding(horizontal = if (tv) 24.dp else 14.dp, vertical = 9.dp),
                horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 10.dp),
                verticalAlignment = Alignment.CenterVertically) {
                WpIconView(tab.icon, if (tv) 29f else 21f, c.text2)
                WpText(tab.label, if (tv) 28f else 16f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
                if (index == 0) Spacer(Modifier.size(if (tv) 72.dp else 46.dp))
                else ToolbarButton(WpIcons.arrowLeft, "Move ${tab.label} left") { model.style.apply(style.moveTab(phone, index, -1, chats)) }
                if (index == tabs.lastIndex) Spacer(Modifier.size(if (tv) 72.dp else 46.dp))
                else ToolbarButton(WpIcons.arrowRight, "Move ${tab.label} right") { model.style.apply(style.moveTab(phone, index, 1, chats)) }
            }
        }
    }
    WpButton("Restore tab order", { model.style.apply(style.copy(order = emptyList())) }, kind = ButtonKind.SECONDARY)
}

/* Your reading (#140): statistics, goals and history, from what the reader's devices already send while reading. */

/** The reader's statistics, loaded when Settings opens so the section's summary can show the streak. */
private class StatsHolder(private val client: WordPerchClient?, private val zone: String, private val display: Boolean,
                          private val scope: CoroutineScope) {
    var stats by mutableStateOf<wordperch.reader.ReadingStats?>(null)
    var failed by mutableStateOf(false)
    fun load() {
        val c = client ?: return
        scope.launch {
            runCatching { c.readingStats(zone, display) }
                .onSuccess { stats = it; failed = false }.onFailure { if (stats == null) failed = true }
        }
    }
    fun summary(): String? = stats?.let { s ->
        if (s.streak.days > 1) "${s.streak.days}-day streak" else "${readingTimeText(s.week.minutes)} this week"
    }
}

private val bookGoals = listOf("0" to "No goal") + listOf(6, 12, 20, 26, 52, 100).map { "$it" to "$it books" }
private val minuteGoals = listOf("0" to "No goal") + listOf(10, 15, 20, 30, 45, 60, 90).map { "$it" to "$it minutes" }

@Composable
private fun YourReading(model: AppModel, client: WordPerchClient?, holder: StatsHolder, ui: SettingsUi) {
    val c = wp.colors
    val tv = wp.isTv
    val scope = rememberCoroutineScope()
    val s = holder.stats
    if (s == null) {
        if (holder.failed) Group(null, "Your reading statistics didn't load. Check your connection and open this again.") {}
        else Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            repeat(3) { wordperch.ui.kit.WpSkeleton(Modifier.fillMaxWidth().height(if (tv) 90.dp else 64.dp)) }
        }
        return
    }
    var period by remember { mutableStateOf(0) }
    val periods = listOf("This week" to s.week, "This month" to s.month, "This year" to s.year)
    if (tv) {
        // The TV reads the reader's statistics and changes none of them.
        WpText("This week", 24f, c.text3, Modifier.padding(start = 22.dp).semantics { heading() }, weight = FontWeight.Bold)
        StatTiles(s.week, Modifier.padding(horizontal = 22.dp))
        WpText("This year", 24f, c.text3, Modifier.padding(start = 22.dp, top = 12.dp).semantics { heading() }, weight = FontWeight.Bold)
        StatTiles(s.year, Modifier.padding(horizontal = 22.dp))
    } else {
        WpSegmented(periods.map { it.first }, period, { period = it })
        StatTiles(periods[period].second)
    }

    fun setGoals(books: Int?, minutes: Int?) {
        val c2 = client ?: return
        scope.launch {
            runCatching { c2.setReadingGoals(wordperch.reader.GoalsChange(books, minutes, s.goals.revision)) }
                .onSuccess { holder.load() }
                .onFailure { e ->
                    holder.load()
                    ui.note = if ((e as? ApiException)?.code == "reading_goals_changed") "Your goals changed on another device. Here they are now."
                        else "Your goal wasn't saved. Try again in a moment."
                }
        }
    }
    val goals = s.goals
    val anyGoal = goals.booksPerYear != null || goals.minutesPerDay != null
    if (anyGoal || !tv) Group("Goals", if (tv) "Change goals on your phone or the web." else
        "Optional, and only for you. WordPerch never reminds you about them.") {
        if (anyGoal) Row(Modifier.fillMaxWidth().padding(vertical = if (tv) 12.dp else 18.dp), horizontalArrangement = Arrangement.SpaceEvenly) {
            goals.booksPerYear?.let { GoalRing(s.year.booksFinished, it, "books", "Books this year") }
            goals.minutesPerDay?.let { GoalRing(s.minutesToday, it, "minutes", "Minutes today") }
        }
        if (!tv) {
            Option("Books a year", Trailing.Next(goals.booksPerYear?.let { "$it books" } ?: "No goal") {
                ui.pick = Pick("Books a year", bookGoals, "${goals.booksPerYear ?: 0}") { setGoals(it.toInt().takeIf { n -> n > 0 }, goals.minutesPerDay) }
            })
            Option("Minutes a day", Trailing.Next(goals.minutesPerDay?.let { "$it minutes" } ?: "No goal") {
                ui.pick = Pick("Minutes a day", minuteGoals, "${goals.minutesPerDay ?: 0}") { setGoals(goals.booksPerYear, it.toInt().takeIf { n -> n > 0 }) }
            })
        }
    }
    Group("Streak") {
        Option(streakText(s.streak), Trailing.None, streakNote(s.streak))
    }
    Group("Pace") {
        Option(s.wordsPerMinute?.let { "$it words a minute" } ?: "Not measured yet", Trailing.None, speedText(s.wordsPerMinute, model.readingSpeed))
    }
    Group("Calendar") {
        Box(Modifier.padding(horizontal = if (tv) 22.dp else 16.dp, vertical = if (tv) 12.dp else 14.dp)) { HeatStrip(s) }
    }
    if (s.books.isNotEmpty()) Group("Books", if (tv) null else "Choose a book to correct its dates or add a reread.") {
        for (book in s.books.take(if (tv) 12 else 200)) {
            val line = bookLine(book, s.today) + (ratingText(book.rating)?.let { " · $it" } ?: "")
            if (tv) Option(book.title, Trailing.None, line)
            else Option(book.title, Trailing.Next {
                ui.page = Page(book.title) { BookFinishes(book.bookId, client, holder, ui) }
            }, line)
        }
    }
    val since = s.countingSinceDay?.let { "WordPerch has counted your reading time since ${statsDate(it, s.today)}. " }
        ?: "WordPerch starts counting your reading time the next time you read. "
    WpText(since + "It counts only time you spend reading in WordPerch. Only you see it, and it's in your export.",
        if (tv) 20f else 13f, c.text3, Modifier.padding(horizontal = if (tv) 22.dp else 4.dp), lineHeight = if (tv) 28f / 20f else 18f / 13f)
}

/** One book's history: each finish, which the reader can move or remove, and a way to add one. */
@Composable
private fun BookFinishes(bookId: String, client: WordPerchClient?, holder: StatsHolder, ui: SettingsUi) {
    val c = wp.colors
    val scope = rememberCoroutineScope()
    val s = holder.stats ?: return
    val book = s.books.firstOrNull { it.bookId == bookId } ?: return
    var editing by remember { mutableStateOf<Long?>(null) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val field = rememberTextFieldState()
    fun start(at: Long, day: Long) { editing = at; error = null; field.edit { replace(0, length, isoDate(day)) } }
    fun send(change: wordperch.reader.FinishChange) {
        val c2 = client ?: return
        busy = true
        scope.launch {
            runCatching { c2.changeFinish(change) }
                .onSuccess { editing = null; holder.load() }
                .onFailure { e ->
                    error = when ((e as? ApiException)?.code) {
                        "finish_exists" -> "There's already a finish on that date."
                        "invalid_finish" -> "Choose a date from 1900 to today."
                        "book_not_found" -> "This book isn't in your library any more, so a finish can't be added."
                        else -> "That didn't save. Try again in a moment."
                    }
                }
            busy = false
        }
    }
    Group(null) {
        Option("Started", Trailing.Value(book.startedDay?.let { statsDate(it, s.today) } ?: "Before statistics were kept"))
        Option("Time reading", Trailing.Value(readingTimeText(book.minutes)))
        ratingText(book.rating)?.let { Option("Your rating", Trailing.Value(it)) }
    }
    Group("Finished", "Correct a date, remove one, or add a reread or a read from before WordPerch. The book's Finished mark in your library stays as it is.") {
        book.finishes.zip(book.finishDays).forEach { (at, day) ->
            Option(statsDate(day, s.today), Trailing.Action("Change") { start(at, day) })
        }
        Option("Add a finish", Trailing.Action("Add") { start(-1L, s.today) })
    }
    val at = editing ?: return
    val adding = at == -1L
    Group(if (adding) "Add a finish" else "Change this finish") {
        Option("Date", Trailing.None, "Year, month and day, such as ${isoDate(s.today)}.", below = {
            WpField(field, isoDate(s.today), Modifier.fillMaxWidth(), icon = null, keyboard = androidx.compose.ui.text.input.KeyboardType.Number)
        })
        Row(Modifier.fillMaxWidth().padding(16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpButton("Save", {
                val day = parseStatsDate(field.text.toString())
                if (day == null || day > s.today) error = "Choose a date from 1900 to today, as year-month-day."
                else send(wordperch.reader.FinishChange(bookId, at.takeIf { !adding }, wordperch.reader.finishAtNoon(day)))
            }, enabled = !busy, compact = true)
            if (!adding) WpButton("Remove", { send(wordperch.reader.FinishChange(bookId, at, null)) }, kind = ButtonKind.SECONDARY, enabled = !busy, compact = true)
            WpButton("Cancel", { editing = null; error = null }, kind = ButtonKind.SECONDARY, compact = true)
        }
        error?.let {
            WpText(it, 13f, c.error, Modifier.padding(start = 16.dp, end = 16.dp, bottom = 14.dp).semantics { liveRegion = LiveRegionMode.Polite })
        }
    }
}

/* Your fonts (#144). */

/** "3 fonts" and how much room they take, for the row that opens them. */
internal fun fontCount(f: wordperch.reader.ReaderFonts): String {
    val n = f.families.size
    return when (n) { 0 -> "None yet"; 1 -> "1 typeface"; else -> "$n typefaces" }
}

/** A size in bytes as a reader reads it: "840 KB", "12.4 MB". */
internal fun fontSize(bytes: Long): String = when {
    bytes < 1024 * 1024 -> "${((bytes + 1023) / 1024).coerceAtLeast(1)} KB"
    else -> ((bytes * 10 / (1024 * 1024)) / 10.0).toString().removeSuffix(".0") + " MB"
}

/** What went wrong with a font, in words that say what to do. */
internal fun fontProblem(code: String?): String = when (code) {
    "font_too_large" -> "That file is over 10 MB. For a large font, such as one for Chinese, Japanese or Korean, upload it as WOFF2 or a subset."
    "font_unreadable" -> "That file isn't a font WordPerch can read. It may be damaged, or another kind of file."
    "font_collection" -> "That's a font collection (.ttc). Upload one font from it as TTF or OTF."
    "font_limit" -> "You've reached 40 fonts or 200 MB. Remove one to add another."
    "font_not_found" -> "That font is gone. It may have been removed on another device."
    "invalid_font_name" -> "Give the typeface a name of up to 80 characters."
    else -> "That didn't work. Try again in a moment."
}

@Composable
private fun TypefaceOption(look: ReaderLook, ui: SettingsUi, label: String = "Typeface") {
    val own = ReaderTypefaces.fonts?.families?.keys.orEmpty()
    val faces = listOf("newsreader" to "Newsreader", "inter" to "Inter") + own.map { "font:$it" to it }
    Option(label, Trailing.Next(faces.firstOrNull { it.first == look.font }?.second ?: "Newsreader") {
        ui.pick = Pick(label, faces, look.font) { look.typeface(it) }
    })
}

@Composable
private fun LayoutOption(look: ReaderLook, control: LayoutControl, ui: SettingsUi) {
    val stored = look.stored(control)
    Option(control.title, Trailing.Next(control.label(stored)) {
        ui.pick = Pick(control.title, control.presets.map { it.first to it.second }, control.choice(stored)) { look.set(control, it) }
    })
}

/** The reader's fonts: add, rename and remove them. On a TV, only a list, since a TV can't pick a file. */
@Composable
private fun ColumnScope.YourFonts(model: AppModel, ui: SettingsUi, look: ReaderLook) {
    val c = wp.colors
    val scope = rememberCoroutineScope()
    val client = model.client
    val display = model.session is Session.Display
    val fonts = ReaderTypefaces.fonts
    var busy by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { ReaderTypefaces.refresh(model, display) }
    fun add() {
        val api = client ?: return
        scope.launch {
            val file = model.platform.pickFile(".ttf,.otf,.woff,.woff2,font/ttf,font/otf,font/woff,font/woff2") ?: return@launch
            if (file.size > wordperch.reader.ReaderFonts.MAX_FILE_BYTES) { ui.note = fontProblem("font_too_large"); return@launch }
            busy = true
            ui.note = "Checking the font\u2026"
            ui.note = runCatching { api.addFont("", file) }.fold({ f ->
                ReaderTypefaces.refresh(model, display)
                "Added ${f.family} ${f.style}. Choose it in Typeface, here or in a book's Display."
            }) { e -> fontProblem((e as? ApiException)?.code) }
            busy = false
        }
    }
    val canAdd = !wp.isTv && !display && model.platform.canPickFiles && client != null
    Group(null, if (canAdd) "TTF, OTF, WOFF or WOFF2, up to 10 MB each. Only add fonts you have the right to use. They're kept on your server for you alone: no other reader, nor the owner, sees them, and they're never shared or exported."
        else "Add fonts on your phone, tablet or the web. This ${if (wp.isTv) "TV" else "device"} reads in them.") {
        if (canAdd) Option("Add a font", Trailing.Action(if (busy) "Adding\u2026" else "Add") { if (!busy) add() })
        fonts?.let { f ->
            val used = f.fonts.sumOf { it.size }
            Option("Room", Trailing.Value("${f.fonts.size} of ${f.maxFonts} files, ${fontSize(used)} of ${fontSize(f.maxTotalBytes)}"))
        }
    }
    val families = fonts?.families.orEmpty()
    if (fonts != null && families.isEmpty()) {
        WpText("No fonts yet.", 15f, c.text3, Modifier.padding(16.dp))
        return
    }
    if (families.isNotEmpty()) Group("Typefaces") {
        for ((name, files) in families) {
            val scripts = files.flatMap { it.scripts }.distinct()
            val detail = listOf(if (files.size == 1) files[0].style else "${files.size} styles") + scripts.take(2)
            Option(name, Trailing.Next(detail.joinToString(", ")) { ui.page = Page(name) { FontFamilyPage(model, ui, look, name) } })
        }
    }
}

/** One typeface: a sample in it, its files, and renaming or removing it. */
@Composable
private fun ColumnScope.FontFamilyPage(model: AppModel, ui: SettingsUi, look: ReaderLook, start: String) {
    val c = wp.colors
    val scope = rememberCoroutineScope()
    val client = model.client
    val display = model.session is Session.Display
    var name by remember { mutableStateOf(start) }
    val files = ReaderTypefaces.fonts?.families?.get(name)
    LaunchedEffect(name) { ReaderTypefaces.load(model, display, name) }
    if (files == null) {
        WpText("This typeface was removed.", 15f, c.text3, Modifier.padding(16.dp))
        return
    }
    val family = ReaderTypefaces.family(name)
    Column(Modifier.fillMaxWidth().padding(bottom = 6.dp).clip(RoundedCornerShape(18.dp)).background(Color.White.copy(alpha = 0.06f)).padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText("Sample", 12f, c.text3, weight = FontWeight.SemiBold)
        WpText(if (files.any { "Han" in it.scripts }) "文漢 The harbour lamps came on one by one." else "The harbour lamps came on one by one, and the boats rocked at their ropes.",
            19f, c.reading, lineHeight = 1.4f, family = family ?: wp.book)
        if (family == null) WpText("Loading the typeface\u2026", 12f, c.text3)
    }
    val editable = !wp.isTv && !display && client != null
    Group(null) {
        val chosen = look.font == "font:$name"
        Option(if (chosen) "Your reading typeface" else "Read in $name", if (chosen) Trailing.Value("On this device") else Trailing.Action("Use") { look.typeface("font:$name") },
            "Sets the default for books on this ${if (wp.isTv) "TV" else "device"}. A book's Display can choose another.")
    }
    Group("Files") {
        for (f in files) {
            val about = listOf(f.format.uppercase(), fontSize(f.size)) + listOfNotNull("variable".takeIf { f.variable })
            Option("${f.style}${if (f.italic && "italic" !in f.style.lowercase()) " italic" else ""}",
                if (editable) Trailing.Action("Remove") {
                    ui.confirm = Confirm("Remove ${f.style}?", "${name}'s ${f.style} file goes from your server and every device you read on. Books set in it fall back to Newsreader.", "Remove") {
                        runCatching { client!!.removeFont(f.id) }.onFailure { ui.note = fontProblem((it as? ApiException)?.code) }
                        ReaderTypefaces.refresh(model, display)
                    }
                } else Trailing.Value(about.joinToString(", ")),
                about.joinToString(", ").takeIf { editable })
        }
    }
    if (!editable) return
    val field = rememberTextFieldState(name)
    var error by remember { mutableStateOf<String?>(null) }
    Group("Name", "Renaming changes what the typeface is called in every list. The files stay as they are.") {
        Option("Typeface name", Trailing.None, below = {
            WpField(field, name, Modifier.fillMaxWidth(), icon = null)
        })
        Row(Modifier.fillMaxWidth().padding(16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpButton("Rename", {
                val to = field.text.toString().trim()
                if (to == name) return@WpButton
                scope.launch {
                    runCatching { client!!.renameFont(files.first().id, to) }
                        .onSuccess {
                            val wasChosen = look.font == "font:$name"
                            ReaderTypefaces.refresh(model, display)
                            if (wasChosen) look.typeface("font:$to")
                            name = to; error = null
                        }
                        .onFailure { error = fontProblem((it as? ApiException)?.code) }
                }
            }, compact = true)
        }
        error?.let { WpText(it, 13f, c.error, Modifier.padding(start = 16.dp, end = 16.dp, bottom = 14.dp).semantics { liveRegion = LiveRegionMode.Polite }) }
    }
}

/** This reader's jobs on the server and the server's own, as they run; a TV reads them for its reader (#150). */
@Composable
private fun ServerWork(model: AppModel) {
    val client = model.client
    val display = model.session is Session.Display
    var jobs by remember(client) { mutableStateOf<List<wordperch.client.ServerJob>?>(null) }
    LaunchedEffect(client, display) {
        while (client != null) {
            try {
                jobs = client.serverJobs(display)
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Throwable) {
                // The last list stays until the server answers again.
            }
            kotlinx.coroutines.delay(5_000)
        }
    }
    val shown = jobs.orEmpty()
    if (shown.isEmpty()) {
        Option("Server work", Trailing.Value(if (jobs == null) "…" else "Nothing running"), "Library syncs, PDF pages and backups show here while they run.")
        return
    }
    shown.forEach { job ->
        val detail = if (job.state == "failed") "Your server's admin can see why and try it again." else wordperch.ui.screens.setup.jobProgress(job)
        Option(job.title, Trailing.Value(wordperch.ui.screens.setup.jobState(job)), detail)
    }
}
