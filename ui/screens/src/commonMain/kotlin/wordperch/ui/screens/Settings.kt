package wordperch.ui.screens

import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.semantics.role
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import wordperch.client.AiReadEntry
import wordperch.client.ApiException
import wordperch.client.DisplayDevice
import wordperch.client.FeedbackInput
import wordperch.client.PairingCandidate
import wordperch.client.ReaderData
import wordperch.client.ShelfBook
import wordperch.client.WordPerchClient
import wordperch.ui.kit.ButtonKind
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
import wordperch.ui.tokens.Mode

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
private class Page(val title: String, val content: @Composable ColumnScope.() -> Unit)

/** A choice among a few values, shown as a sheet. */
private class Pick(val title: String, val options: List<Pair<String, String>>, val selected: String, val choose: (String) -> Unit)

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
    var page by mutableStateOf<Page?>(null)
    var pick by mutableStateOf<Pick?>(null)
    var confirm by mutableStateOf<Confirm?>(null)
    var feedback by mutableStateOf<String?>(null)
    var note by mutableStateOf<String?>(null)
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
    val ui = remember { SettingsUi() }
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
    // Back (or Escape) closes what's open first: a sheet, then a phone's section page.
    val onPhone = wp.isPhone
    DisposableEffect(ui, onPhone) {
        model.backStep = {
            when {
                ui.pick != null -> { ui.pick = null; true }
                ui.confirm != null -> { ui.confirm = null; true }
                ui.feedback != null -> { ui.feedback = null; true }
                onPhone && ui.page != null -> { ui.page = null; true }
                else -> false
            }
        }
        onDispose { model.backStep = null }
    }
    val host = model.server?.substringAfter("://")?.substringBefore('/').orEmpty()
    val look = remember { ReaderLook(store) }
    fun setScale(v: Float) { scale = v; store.put(SCALE_KEY, v.toString()); look.scale(v) }
    val data = server.data
    val askKeep = keepDays.firstOrNull { it.first == server["ask.keepDays", "90"] }?.second ?: "90 days"

    val categories = buildList {
        add(Category("Reading", WpIcons.bookOpen, "${look.pace} words a minute") {
            Group("Display") {
                Option("App theme", Trailing.None) { WpSegmented(modes.map { it.second }, modes.indexOfFirst { it.first == model.mode }, { model.setTheme(modes[it].first) }) }
                Option("Text size", Trailing.None, "How large book text is in the reader.") {
                    WpSegmented(textSizes.map { it.first }, textSizes.indexOf(size), { setScale(textSizes[it].second) })
                }
                if (!wp.isTv) {
                    var way by remember { mutableStateOf(ReadingWay.of(model)) }
                    Option("How you like to read", Trailing.None, "What Home's button does when you open your book.") {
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
                Option("Typeface", Trailing.None) { WpSegmented(listOf("Newsreader", "Inter"), if (look.serif) 0 else 1, { look.serif(it == 0) }) }
                Option("Line spacing", Trailing.None) {
                    val ids = listOf("compact", "normal", "relaxed")
                    WpSegmented(listOf("Compact", "Normal", "Relaxed"), ids.indexOf(look.spacing).coerceAtLeast(0), { look.spacing(ids[it]) })
                }
                Option("Margins", Trailing.None) {
                    val ids = listOf("narrow", "normal", "wide")
                    WpSegmented(listOf("Narrow", "Normal", "Wide"), ids.indexOf(look.margins).coerceAtLeast(0), { look.margins(ids[it]) })
                }
                Option("Alignment", Trailing.None) { WpSegmented(listOf("Left", "Justified"), if (look.justify) 1 else 0, { look.justify(it == 1) }) }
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
        add(Category("Voice and Ask", WpIcons.mic, null) {
            var rate by remember { mutableStateOf(store.get("listen.rate")?.toFloatOrNull()?.takeIf { it in listenRates } ?: 1.0f) }
            Group("Listen", "Listen reads with this device's own voices. Choose one in Listen's Voice sheet.") {
                Option("Speed", Trailing.Next(speedLabel(rate)) {
                    ui.pick = Pick("Speed", listenRates.map { "$it" to speedLabel(it) }, "$rate") { store.put("listen.rate", it); rate = it.toFloat() }
                })
            }
            Group("Ask", "Answers use only the chapters you have read. The answers themselves are never kept.") {
                Option("Speak a question", Trailing.Value(if (model.platform.canListen) "Mic ready" else "Type instead"),
                    if (model.platform.canListen) "Tap the mic anywhere to ask out loud." else "This device has no speech input.")
                Option("Keep Ask history for", Trailing.Next(askKeep) {
                    ui.pick = Pick("Keep Ask history for", keepDays, server["ask.keepDays", "90"]) { server.set("ask.keepDays", it) }
                })
                if (reader != null) Option("Clear Ask history", Trailing.Next(data?.let { plural(it.asks, "question") }) {
                    ui.confirm = Confirm("Clear Ask history?", "The questions you asked are removed from your server. Your notes stay.", "Clear") {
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
                Option("Export everything", Trailing.Action("Export") { exportAll(model, client, ui, scope) },
                    "Notes as Markdown, reading as CSV, Ask as JSON, a Goodreads file, and wordperch.json to put it all back.")
                if (!wp.isTv) Option("Choose what to export", Trailing.Next { model.open(Route.Export()) },
                    "Pick the format, the folder for Markdown files, what goes in, and one book or all.")
                if (model.platform.canPickFiles) Option("Import a WordPerch export", Trailing.Action("Import") { importAll(model, client, ui, scope) },
                    "Puts back notes, bookmarks, places and marks. Nothing already here changes.")
            }
        })
        add(Category("X-Ray and spoilers", WpIcons.scanText, null) {
            Group("Spoilers", "WordPerch never shows what comes after your place in a book.") {
                Option("X-Ray", Trailing.Value("Up to your chapter"), "People, places and recaps appear once you reach them.")
                Option("Ask", Trailing.Value("Up to your chapter"), "Answers draw only on the pages you have read.")
            }
            Group("Your server's AI") {
                Option("What your server's AI read", Trailing.Next { ui.page = Page("What your server's AI read") { AiLog(client, tvSession != null) } })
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
                            Option("Remote for ${device.name}", Trailing.Next { model.open(Route.Remote(device.id, device.name)) },
                                "See what it shows, pause it, turn its page, or save a note there.")
                            Option(device.name, Trailing.Action("Unpair") {
                                scope.launch {
                                    if (runCatching { client?.removeDevice(device.id) }.isSuccess) devices = devices?.filterNot { it.id == device.id }
                                }
                            }, "Can show your library and reading position.")
                        }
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
            Group("Inbox") {
                Option("Open your Inbox", Trailing.Next(model.inboxUnread.takeIf { it > 0 }?.let { "$it new" }) { model.tab("inbox") })
            }
            val alerts = model.alerts
            val here = deviceWord()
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
                Option("Reading font", Trailing.None) { WpSegmented(listOf("Newsreader", "Inter"), if (look.serif) 0 else 1, { look.serif(it == 0) }) }
                Option("Line spacing", Trailing.None) {
                    val ids = listOf("compact", "normal", "relaxed")
                    WpSegmented(listOf("Compact", "Normal", "Relaxed"), ids.indexOf(look.spacing).coerceAtLeast(0), { look.spacing(ids[it]) })
                }
            }
            Group("Seeing and motion") {
                Option("Increase contrast", Trailing.Toggle(model.mode == Mode.CONTRAST) { model.setTheme(if (it) Mode.CONTRAST else Mode.DARK) },
                    "Pure black and white, with stronger outlines.")
                Option("Reduce transparency", Trailing.Toggle(model.access.solid) { model.access(model.access.copy(solid = it)) },
                    "Bars, menus and the dimming behind sheets are solid.")
                Option("Focus ring", Trailing.None, "The outline around what the keyboard or remote is on.") {
                    WpSegmented(listOf("Standard", "Bold"), if (model.access.boldRing) 1 else 0, { model.access(model.access.copy(boldRing = it == 1)) })
                }
                Option("Reduce motion", Trailing.Toggle(model.reduceMotion) { model.reduceMotion(it) }, "Buttons and loading rows stay still.")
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
                Option("Use a different server", Trailing.Action("Change", ButtonKind.DIMMED) { model.forgetServer() }, "Signs this device out of the current server.")
                // Server admin lives in the browser; its owner signs in there with the server's recovery code.
                if (model.platform.canAdminister) Option("Server admin", Trailing.Next { model.open(Route.Admin()) },
                    "For your server's owner: readers, libraries, plugins and AI.")
            }
            SavedHere(model, ui)
            PluginSlot(model, "settings")
        })
        add(Category("Privacy", WpIcons.shieldCheck, "What the AI read") {
            YourData(model, client, data, askKeep, server, ui, scope, reader != null)
        })
        add(Category("Connected accounts", WpIcons.link, "Kavita") {
            Group("Your library", "WordPerch adds nothing to Kavita and never changes its files.") {
                Option("Kavita", Trailing.Value("Connected"), reader?.let { "Signed in as ${it.profile.name}. Your books and Kavita reading progress come from here." }
                    ?: "This TV shows the library of the reader who paired it.")
            }
        })
        if (reader != null) add(Category("Account", WpIcons.user, null) {
            Group("Account") {
                Option(reader.profile.name, Trailing.Action("Sign out", ButtonKind.SECONDARY) { model.signOut() }, "Signed in with your Kavita account.")
                Option("Delete my profile", Trailing.Next { deleteProfile(model, client, ui) }, "Books stay on the server. Your notes go.", danger = true)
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
        add(Category("About", WpIcons.circleQuestionMark, "2.0", heading = if (wp.isPhone) "Help" else "Help and what's new") {
            Group("New in 2.0") {
                Option("Ask about your book", Trailing.Next { ui.page = Page("New in 2.0") { WhatsNew() } }, "Answers stop at your chapter.")
                // Search in book is on phone, tablet and web; a remote has no good way to type a search.
                if (!wp.isTv) Option("Search in book", Trailing.Next { ui.page = Page("New in 2.0") { WhatsNew() } }, "Find any words in the book you're reading.")
                Option("Release notes", Trailing.Next { ui.page = Page("Release notes") { WhatsNew() } }, "What changed in each version.")
            }
            Group("Help") {
                Option("Getting started", Trailing.Next { ui.page = Page("Getting started") { GettingStarted() } }, "About 5 minutes.")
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
                Option("Version", Trailing.Value("2.0"))
                Option("Connected to", Trailing.Value(host))
            }
        })
    }
    val phone = wp.isPhone
    var chosen by remember { mutableStateOf<Int?>(if (phone) null else 0) }
    val name = reader?.profile?.name ?: model.readerName.orEmpty()
    val choose: (Int?) -> Unit = { chosen = it; ui.page = null }
    LaunchedEffect(chosen) { model.settingsSection = chosen?.let { categories.getOrNull(it)?.name } }
    DisposableEffect(Unit) { onDispose { model.settingsSection = null } }
    LaunchedEffect(Unit) {
        val asked = model.tourPanel ?: return@LaunchedEffect
        model.tourPanel = null
        // A section by its name or the start of it ("voice", "Privacy", "xray"), as web addresses and tours give it.
        fun norm(s: String) = s.lowercase().filter { it.isLetter() }
        val want = norm(if (asked.equals("accounts", true)) "connected accounts" else asked)
        (categories.indexOfFirst { norm(it.name) == want }.takeIf { it >= 0 }
            ?: categories.indexOfFirst { norm(it.name).startsWith(want) }.takeIf { it >= 0 })?.let(choose)
    }
    Box(Modifier.fillMaxSize()) {
        when {
            wp.isTv -> TvSettings(categories, chosen ?: 0, { choose(it) }, ui, model.serverName)
            phone -> PhoneSettings(categories, chosen, choose, name, ui) { model.tab("home") }
            else -> TabletSettings(categories, chosen ?: 0, { choose(it) }, name, ui)
        }
        Overlays(ui, model, client, tvSession != null)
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
    Group("On this ${deviceWord()}", if (saved.entries.isEmpty()) "Save a book from its More menu to read it without your server." else
        "${plural(saved.entries.size, "book")}, ${sizeLabel(saved.bytes)}. Readable here without your server.") {
        if (saved.entries.isEmpty()) Option("Saved books", Trailing.Value("None"))
        // What was made here without the server and hasn't reached it yet.
        val notes = model.waitingNotes.waiting.size
        val places = saved.unsentPlaces().size
        if (notes + places > 0) Option("Waiting to go to your server", Trailing.Action("Send now", ButtonKind.SECONDARY) { model.sendWaitingNotes() },
            listOfNotNull(notes.takeIf { it > 0 }?.let { plural(it, "note") }, places.takeIf { it > 0 }?.let { plural(it, "reading place") }).joinToString(", "))
        for (e in saved.entries.sortedByDescending { it.savedAt }) Option(e.title, Trailing.Action("Remove", ButtonKind.DIMMED) {
            ui.confirm = Confirm("Remove ${e.title} from this device?", "It stays on your server and in your library. Your place and notes are kept.", "Remove") {
                saved.remove(e.bookId)
            }
        }, listOfNotNull(e.author, sizeLabel(e.bytes)).joinToString(", "))
    }
}

private fun speedLabel(rate: Float) = if (rate == 1.0f) "Normal" else "${rate}×"
private fun count(n: Int) = n.toString().reversed().chunked(3).joinToString(",").reversed()
private fun plural(n: Int, word: String) = "${count(n)} $word${if (n == 1) "" else "s"}"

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
    )
    val lines = mutableListOf(if (put.isEmpty()) "Nothing new to put back." else "Put back " + put.joinToString(", ") + ".")
    if (r.alreadyHere > 0) lines += "${r.alreadyHere} already here, left as they were."
    if (r.unplaced.isNotEmpty()) lines += n(r.unplaced.size, "note's passage isn't", "notes' passages aren't") + " in the book as it is now."
    if (r.missingBooks.isNotEmpty()) lines += n(r.missingBooks.size, "book isn't", "books aren't") + " in your library here: " + r.missingBooks.take(3).joinToString(", ") + "."
    return lines.joinToString(" ")
}

private fun deleteProfile(model: AppModel, client: WordPerchClient?, ui: SettingsUi) {
    ui.confirm = Confirm(
        "Delete your profile?",
        "Your notes, highlights, places, Ask history and paired TVs are removed from your server, and you are signed out everywhere. " +
            "Your Kavita account and every book stay as they are.",
        "Delete",
    ) { client?.deleteProfile(); model.signOut() }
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
        Option("Export everything", Trailing.Action("Export") { exportAll(model, client, ui, scope) },
            "Notes as Markdown, reading as CSV, Ask as JSON, a Goodreads file, and wordperch.json to put it all back.")
        if (!wp.isTv) Option("Choose what to export", Trailing.Next { model.open(Route.Export()) },
            "Pick the format, the folder for Markdown files, what goes in, and one book or all.")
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
            Option("Delete my profile", Trailing.Next { deleteProfile(model, client, ui) }, "Books stay on the server. Your notes go.", danger = true)
        } else {
            Option("Export or delete", Trailing.Value("On your phone"), "A shared TV can't take your data away or remove it.")
        }
    }
    Group("Your server's AI") {
        Option("What your server's AI read", Trailing.Next { ui.page = Page("What your server's AI read") { AiLog(client, !own) } })
    }
}

@Composable
private fun ForgetABook(client: WordPerchClient?, server: ServerSide, ui: SettingsUi) {
    var books by remember { mutableStateOf<List<ShelfBook>?>(null) }
    LaunchedEffect(client) { books = runCatching { client?.shelf(status = "reading")?.books }.getOrNull() ?: emptyList() }
    val list = books
    Group(null, "Forgetting a book removes your place, highlights, notes and questions in it from WordPerch. Kavita keeps its own progress.") {
        when {
            list == null -> Option("Finding the books you've started…", Trailing.None)
            list.isEmpty() -> Option("No books started yet", Trailing.None)
            else -> list.forEach { book ->
                Option(book.title, Trailing.Next {
                    ui.confirm = Confirm("Forget ${book.title}?", "Your place, highlights, notes and questions in this book are removed. The book stays in your library.", "Forget") {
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
private fun AiLog(client: WordPerchClient?, display: Boolean) {
    var entries by remember { mutableStateOf<List<AiReadEntry>?>(null) }
    LaunchedEffect(client) { entries = runCatching { client?.aiLog(display)?.entries }.getOrNull() ?: emptyList() }
    val list = entries
    Group(null, "Your server's AI runs on your server. Nothing it reads leaves it.") {
        when {
            list == null -> Option("Reading the log…", Trailing.None)
            list.isEmpty() -> Option("Nothing yet", Trailing.None, "When you Ask about a book or your admin builds an X-Ray guide, it shows here.")
            else -> list.take(100).forEach { e -> Option("${e.feature}: ${e.title}", Trailing.Value(e.read), e.why) }
        }
    }
}

@Composable
private fun WhatsNew() {
    // Release notes, newest version first.
    for (release in releases) Group("Version ${release.version}", release.date) {
        for ((title, body) in release.notes) Option(title, Trailing.None, body)
    }
}

private class Release(val version: String, val date: String, val notes: List<Pair<String, String>>)

private val releases = listOf(
    Release("2.0", "December 2026", listOf(
        "Ask" to "Ask about a book by voice or text. Answers stop at your chapter.",
        "Define and translate" to "Hold a word to see what it means, translate it, or find it elsewhere in the book.",
        "X-Ray" to "People and places on this page, in this chapter or the book so far, each with their own page. Never past where you are.",
        "Search in book" to "On your phone, tablet and the web: find any words in the book you're reading, and go straight there.",
        "Did you mean" to "Search offers the nearest spelling when nothing matches.",
        "Reading lists" to "Your Kavita reading lists, on every device. Add a book from its More menu.",
        "Up next and Finished" to "Queue what you'll read next and put it in order, and mark a book finished with a rating only you see.",
        "Save to this device" to "Keep a book on your phone, tablet or browser and read it without your server.",
        "Alerts on each device" to "Choose which devices alert you to new books, X-Ray guides and replies, with quiet hours.",
        "Before you begin" to "How long a book takes at your pace, before you start it.",
        "Listen" to "Hear any book in this device's voice, word by word, from your place.",
        "Notebook" to "Every highlight and note, by book, on every device.",
        "Your TV" to "Pair a TV to read, listen and ask from the couch.",
        "Your data" to "See what your server keeps, export it, or clear it.",
    )),
    Release("1.0", "Before 2.0", listOf(
        "Reading on your own server" to "Your Kavita library in the browser and on a paired TV, with your place kept on your server.",
        "Focus" to "Read a word or a few at a time at the pace you set.",
    )),
)

/** The first things to know, in order. */
@Composable
private fun GettingStarted() {
    Group(null) {
        for ((title, body) in listOf(
            "1. Pick a book" to "Home shows what you're reading and what's next; Library has everything on your server.",
            "2. Read your way" to "Turn pages or scroll. The Aa button sets the theme, size, typeface and spacing.",
            "3. Keep what matters" to "Hold a passage to highlight it or add a note. Notebook gathers them by book.",
            "4. Ask, listen, look up" to "Ask about the book, hear it read aloud, or open X-Ray. None of it goes past your place.",
            "5. Pick up anywhere" to "Your place follows you to your phone, tablet, TV and the web.",
        )) Option(title, Trailing.None, body)
    }
}

private val touchHelp = listOf(
    "Tap the page" to "Show or hide the reader's controls.",
    "Hold a passage" to "Highlight it or write a note.",
    "Drag the bar at the bottom" to "Jump through the book.",
    "Tap Aa" to "Change the theme, size, typeface and spacing.",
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
        WpText("The harbour lamps came on one by one, and the boats rocked at their ropes.", (if (tv) 30f else 19f) * scale, c.reading,
            book = look.serif, lineHeight = 1.4f)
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
    val phone = wp.isPhone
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
            .then(if (whole) Modifier.wpTap(i, action ?: {}) else Modifier)
            .clip(RoundedCornerShape(if (tv) 18.dp else 0.dp))
            // A switch row is one switch to VoiceOver and TalkBack: named by its label, saying whether it's on.
            .then(if (trailing is Trailing.Toggle) Modifier.semantics(mergeDescendants = true) {
                role = androidx.compose.ui.semantics.Role.Switch
                toggleableState = androidx.compose.ui.state.ToggleableState(trailing.on)
            } else Modifier)
            .background(if (lit) Color(0xFFF5F5F7) else Color.Transparent)
            .drawBehind { if (!tv && !first) drawLine(rule, Offset(16.dp.toPx(), 0f), Offset(size.width, 0f), 1f) }
            .padding(horizontal = if (tv) 22.dp else 16.dp, vertical = if (tv) 0.dp else if (description != null || below != null) 11.dp else 0.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 3.dp),
    ) {
        Row(Modifier.fillMaxWidth().height(if (tv) 72.dp else if (description != null || below != null) 26.dp else if (phone) 46.dp else 44.dp),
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
        Box(Modifier.align(Alignment.BottomCenter).padding(bottom = if (wp.isPhone) 120.dp else 48.dp, start = 20.dp, end = 20.dp)
            .clip(RoundedCornerShape(16.dp)).background(c.popover).padding(horizontal = 18.dp, vertical = 12.dp)
            .semantics { liveRegion = LiveRegionMode.Polite }) {
            WpText(note, if (tv) 22f else 14f, c.text1)
        }
    }
    if (ui.pick == null && ui.confirm == null && ui.feedback == null) return
    val close = { ui.pick = null; ui.confirm = null; ui.feedback = null }
    Box(Modifier.fillMaxSize().background(c.scrim).wpTap(rememberInteraction(), close.takeUnless { tv }))
    val place = when { wp.isPhone -> Alignment.BottomCenter; tv -> Alignment.CenterEnd; else -> Alignment.Center }
    val frame = when { wp.isPhone -> Modifier.fillMaxWidth(); tv -> Modifier.width(720.dp).fillMaxHeight(); else -> Modifier.width(460.dp) }
    val sheet = Modifier.fillMaxWidth().then(if (tv) Modifier.fillMaxHeight() else Modifier)
    Box(Modifier.align(place).then(frame)) {
        ui.pick?.let { pick ->
            WpSheet(pick.title, sheet) {
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (tv) 6.dp else 2.dp)) {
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
            var busy by remember(q) { mutableStateOf(false) }
            var error by remember(q) { mutableStateOf<String?>(null) }
            WpSheet(q.title, sheet) {
                WpText(q.body, if (tv) 24f else 15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.45f)
                error?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.fillMaxWidth()) }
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
        ui.feedback?.let { kind ->
            val text = rememberTextFieldState()
            var share by remember { mutableStateOf(true) }
            var error by remember { mutableStateOf<String?>(null) }
            WpSheet("Tell your server's admin", sheet) {
                WpSegmented(listOf("An idea", "A problem"), if (kind == "problem") 1 else 0, { ui.feedback = if (it == 1) "problem" else "idea" }, Modifier.fillMaxWidth())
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
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Cancel", { ui.feedback = null }, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                    WpButton("Send", {
                        scope.launch {
                            val details = if (share) "WordPerch 2.0, ${model.platform.device.name.lowercase()}, ${model.platform.deviceName}" else null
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

/* Phone: the categories as grouped rows; one opens as its own page. */

@Composable
private fun PhoneSettings(categories: List<Category>, chosen: Int?, choose: (Int?) -> Unit, name: String, ui: SettingsUi, home: () -> Unit) {
    val c = wp.colors
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 20.dp, end = 20.dp, top = 2.dp, bottom = 140.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        val open = chosen?.let(categories::getOrNull)
        if (open != null) {
            val page = ui.page
            BackLink(if (page != null) open.name else "Settings") { if (page != null) ui.page = null else choose(null) }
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
        val rest = categories.withIndex().filter { it.value.name != "Account" }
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

@Composable
private fun TabletSettings(categories: List<Category>, chosen: Int, choose: (Int) -> Unit, name: String, ui: SettingsUi) {
    val c = wp.colors
    Row(Modifier.fillMaxSize().padding(start = 40.dp, top = 80.dp)) {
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
            categories.forEachIndexed { n, category ->
                val i = rememberInteraction()
                val on = n == chosen
                Row(
                    Modifier.fillMaxWidth().height(40.dp).clip(RoundedCornerShape(10.dp)).semantics { selected = on }
                        .wpTap(i, { choose(n) }).background(if (on) Color.White.copy(alpha = 0.18f) else Color.Transparent).padding(horizontal = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
                ) {
                    WpIconView(category.icon, 18f, if (on) c.text1 else c.text2)
                    WpText(category.name, 16f, if (on) c.text1 else c.text2, weight = if (on) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
                }
            }
        }
        Column(Modifier.padding(start = 28.dp, top = 4.dp).width(720.dp).fillMaxHeight().verticalScroll(rememberScrollState()).padding(bottom = 60.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)) {
            val open = categories[chosen.coerceIn(categories.indices)]
            val page = ui.page
            if (page != null) BackLink(open.name) { ui.page = null }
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
    val start = remember { androidx.compose.ui.focus.FocusRequester() }
    LaunchedEffect(Unit) { runCatching { kotlinx.coroutines.delay(60); start.requestFocus() } }
    Box(Modifier.fillMaxSize()) {
        WpText("Settings", 56f, c.text1, Modifier.padding(start = 90.dp, top = 70.dp).semantics { heading() }, weight = FontWeight.Bold, letterSpacing = -1f)
        Column(Modifier.padding(start = 90.dp, top = 170.dp).width(560.dp).height(800.dp).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(2.dp)) {
            categories.forEachIndexed { n, category ->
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
        WpText("WordPerch 2.0, connected to $serverName", 24f, c.text3, Modifier.padding(start = 90.dp, top = 1000.dp))
        Box(Modifier.padding(start = 720.dp, top = 170.dp).width(1.dp).height(830.dp).background(Color.White.copy(alpha = 0.08f)))
        Column(Modifier.padding(start = 790.dp, top = 170.dp).width(1040.dp).fillMaxHeight().verticalScroll(rememberScrollState()).padding(bottom = 60.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val page = ui.page
            if (page != null) {
                BackLink(categories[chosen.coerceIn(categories.indices)].name) { ui.page = null }
                WpText(page.title, 34f, c.text1, Modifier.padding(start = 22.dp, bottom = 8.dp).semantics { heading() }, weight = FontWeight.SemiBold)
                page.content(this)
            } else categories[chosen.coerceIn(categories.indices)].content(this)
        }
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
    Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpText("Open WordPerch on your TV and enter the code it shows, or scan it with your camera.", 13f, wp.colors.text3, lineHeight = 18f / 13f)
        val pending = candidate
        if (pending == null) {
            fun find() {
                if (code.text.length < 4) return
                scope.launch {
                    message = try {
                        candidate = client.reviewPairing(code.text.toString())
                        null
                    } catch (e: ApiException) {
                        "No TV is waiting with that code. Check it and try again."
                    } catch (e: Throwable) {
                        failure(e).message
                    }
                }
            }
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
