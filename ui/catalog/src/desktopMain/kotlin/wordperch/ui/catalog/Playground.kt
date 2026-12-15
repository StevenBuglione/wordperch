package wordperch.ui.catalog

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import io.ktor.client.HttpClient
import io.ktor.client.plugins.HttpSend
import io.ktor.client.plugins.plugin
import io.ktor.http.HttpMethod
import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.client.MemoryStore
import wordperch.client.StoredCookies
import wordperch.client.WordPerchClient
import wordperch.ui.screens.AppModel
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.screens.Platform
import wordperch.ui.catalog.preview.Place as ReviewPlace
import wordperch.ui.catalog.preview.Shelf as ReviewShelf
import wordperch.ui.catalog.preview.sampleAt
import wordperch.ui.catalog.preview.Companion
import wordperch.ui.catalog.preview.PhoneLink
import wordperch.ui.catalog.preview.Conversation
import wordperch.ui.catalog.preview.Review
import wordperch.ui.catalog.preview.ReviewTour
import wordperch.ui.catalog.preview.TourClock
import wordperch.ui.catalog.preview.TourMode
import wordperch.ui.catalog.preview.pauseTour
import wordperch.ui.catalog.preview.Scene
import wordperch.ui.catalog.preview.Viewport
import wordperch.ui.screens.WordPerchApp
import wordperch.ui.tokens.Device

/** A device frame the Playground shows a screen in, at the prototype's point sizes. */
private class Frame(val label: String, val device: Device, val width: Int, val height: Int, val insets: WindowInsets)

private val frames = listOf(
    Frame("Phone", Device.PHONE, 402, 874, WindowInsets(top = 54.dp, bottom = 34.dp)),
    Frame("Phone, landscape", Device.PHONE, 874, 402, WindowInsets(left = 54.dp, right = 54.dp, bottom = 21.dp)),
    Frame("Tablet", Device.TABLET, 1194, 834, WindowInsets(top = 32.dp, bottom = 20.dp)),
    Frame("TV", Device.TV, 1920, 1080, WindowInsets(0, 0, 0, 0)),
    Frame("Web", Device.WEB, 1440, 900, WindowInsets(0, 0, 0, 0)),
)

/** A screen to open, as the developer tour the apps take (`wp.tour`), against the sample library's Dune (id 75). */
private class Place(val label: String, val go: (AppModel) -> Unit)

// Only available in the desktop Playground. The stable reading services never receive requests.
private const val previewOrigin = "http://127.0.0.1:18792"
/** Time the highlight locally. A preview never hands private prose to a speech service. */
internal class PreviewSpeaker : wordperch.ui.screens.Speaker {
    override val voices = listOf(wordperch.ui.screens.SpeechVoice("preview", "Silent preview", "en"))
    private var timer: javax.swing.Timer? = null
    private var finish: ((Boolean) -> Unit)? = null
    override fun speak(text: String, rate: Float, voice: String?, deviceOnly: Boolean, onWord: (Int, Int) -> Unit, onDone: (Boolean) -> Unit) {
        stop()
        val words = Regex("\\S+").findAll(text).iterator()
        finish = onDone
        timer = javax.swing.Timer((60_000 / (170 * rate)).toInt()) {
            if (words.hasNext()) {
                val range = words.next().range
                onWord(range.first, range.last + 1)
            } else complete(true)
        }.apply { initialDelay = 0; start() }
    }
    override fun stop() = complete(false)
    private fun complete(done: Boolean) {
        timer?.stop()
        timer = null
        val callback = finish
        finish = null
        callback?.invoke(done)
    }
}

private class LibraryPlatform(override val device: Device, private val session: String, memory: MemoryStore) : Platform {
    override fun font(id: String, data: ByteArray, weight: Int, italic: Boolean): androidx.compose.ui.text.font.Font =
        androidx.compose.ui.text.platform.Font(id, data, androidx.compose.ui.text.font.FontWeight(weight),
            if (italic) androidx.compose.ui.text.font.FontStyle.Italic else androidx.compose.ui.text.font.FontStyle.Normal)
    override val swipesBack get() = device == Device.PHONE || device == Device.TABLET
    override val speaker = PreviewSpeaker()
    override val store = memory.also {
        it.put("server", previewOrigin)
        it.put("welcomed", "1")
        val cookie = buildJsonObject {
            put("name", session.substringBefore('='))
            put("value", session.substringAfter('='))
            put("domain", "127.0.0.1")
            put("path", "/")
            put("expires", kotlinx.serialization.json.JsonNull)
            put("secure", false)
        }
        it.put("session.cookies", "[$cookie]")
    }
    override val deviceName = "Playground"
    override val canExport = false
    override fun openUrl(url: String) = Unit
    override fun client(server: String, cookies: StoredCookies): WordPerchClient {
        require(server == previewOrigin)
        val client = WordPerchClient(server, cookies, HttpClient { followRedirects = false })
        client.http.plugin(HttpSend).intercept { request ->
            val url = request.url.build()
            val path = url.encodedPath
            // Only this private server receives reading, notebook and Ask activity. No Kavita writes,
            // administrative operations, profile changes or catalog edits are exposed to the Playground.
            require(url.toString().startsWith("$previewOrigin/api/v2/"))
            require(request.method == HttpMethod.Get ||
                path.matches(Regex("/api/v2/(display/)?books/[-A-Za-z0-9]+/(prepare|open)")) ||
                path.matches(Regex("/api/v2/(display/)?editions/[-A-Za-z0-9]+/(progress|read-ranges(/writer(/[-A-Za-z0-9]+)?)?)")) ||
                (request.method == HttpMethod.Post && path.matches(Regex("/api/v2/(display/)?books/[-A-Za-z0-9]+/(notes|ask|study|read-to-place|intelligence/(prepare|run))"))) ||
                (request.method == HttpMethod.Post && path.matches(Regex("/api/v2/(display/)?intelligence/operations/[a-f0-9-]{36}/cancel"))) ||
                (request.method == HttpMethod.Patch && path == "/api/v2/me/intelligence") ||
                (request.method == HttpMethod.Put && path.matches(Regex("/api/v2/me/books/[-A-Za-z0-9]+/intelligence"))) ||
                (request.method == HttpMethod.Patch && path.matches(Regex("/api/v2/notes/[a-f0-9-]{36}"))) ||
                (request.method == HttpMethod.Post && path.matches(Regex("/api/v2/notes/([a-f0-9-]{36}/restore|suggestions/(accept|[-_a-zA-Z0-9]+/skip))"))) ||
                path == "/api/v2/display/now") { "This action is unavailable in library preview." }
            execute(request)
        }
        return client
    }
}

private val places = listOf(
    Place("Focus") { it.tour = "reader:75:focus" },
    Place("Listen") { it.tour = "reader:75:listen" },
    Place("Page") { it.tour = "reader:75" },
    Place("Page, controls") { it.tour = "reader:75:controls" },
    Place("Page, display") { it.tour = "reader:75:type" },
    Place("Page, contents") { it.tour = "reader:75:contents" },
    Place("Next chapter") { it.tour = "reader:75:next" },
    Place("Chapter end") { it.tour = "debrief:75:4" },
    Place("Book finished") { it.tour = "finished:75" },
    Place("Home") { it.tour = "home" },
    Place("Series") { it.tour = "series" },
    Place("Authors") { it.tour = "authors" },
    Place("Library") { it.tour = "library" },
    Place("Book") { it.tour = "book:75" },
    Place("Search") { it.tour = "search:dune" },
    Place("Notebook") { it.tour = "notebook" },
    Place("Recap") { it.tour = "ask:75:Recap" },
    Place("Quiz") { it.tour = "ask:75:Quiz me" },
    Place("Ask") { it.tour = "ask:75" },
    Place("Personalize") { it.tour = "settings:Personalize" },
    Place("Inbox") { it.tour = "inbox" },
    Place("Intelligence") { it.tour = "settings:Intelligence" },
    Place("Settings") { it.tour = "settings" },
)

/**
 * The Playground: one window, a device frame and a screen picked on the left, the real app inside against the
 * sample library. Run with live reload, so every saved edit to the kit or the screens shows within a second:
 *   ./gradlew :ui:catalog:hotRunDesktop --auto
 */
fun main() = application {
    if (System.getenv("WP_CHAT_PREVIEW") == "1") {
        Window(onCloseRequest = ::exitApplication, title = "Playground · Design review",
            state = rememberWindowState(size = DpSize(1440.dp, 960.dp))) {
            IntelligencePlayground()
        }
        return@application
    }
    val fixture = remember {
        // Run from the repository or from this module's folder (as Gradle's run tasks do).
        val file = System.getProperty("wp.fixture")?.let(::File)
            ?: listOf("design/fixtures/sample.json", "../../design/fixtures/sample.json").map(::File).first { it.exists() }
        Fixture.load(file)
    }
    // The optional local artwork never leaves this desktop or enters a production build.
    val artwork = remember {
        (System.getProperty("wp.covers") ?: System.getenv("WORDPERCH_PREVIEW_COVERS"))
            ?.takeIf { it.isNotBlank() }?.let(::File)?.takeIf { it.isDirectory }
    }
    var showArt by remember { mutableStateOf(artwork != null) }
    val covers = artwork.takeIf { showArt }
    val sessionFile = remember {
        val root = if (File("design/fixtures/sample.json").isFile) File(".") else File("../..")
        root.resolve(".dev-stack-playground/sessions.json")
    }
    var sessions by remember { mutableStateOf<Map<String, String>?>(null) }
    var live by remember { mutableStateOf(true) }
    androidx.compose.runtime.LaunchedEffect(sessionFile) {
        while (true) {
            sessions = runCatching { Json.decodeFromString<Map<String, String>>(sessionFile.readText()) }.getOrNull()
            kotlinx.coroutines.delay(2000)
        }
    }
    val library = sessions.takeIf { live }
    Window(onCloseRequest = ::exitApplication, title = "WordPerch Playground",
        state = rememberWindowState(size = DpSize(1500.dp, 940.dp))) {
        var frame by remember { mutableStateOf(frames[0]) }
        var place by remember { mutableStateOf(places[0]) }
        // Switching scenes should retain the device's personalization without writing account data to disk.
        val devices = remember(library) { mutableMapOf<Device, MemoryStore>() }
        var restarts by remember { mutableStateOf(0) }
        // The picks can also come from a file, so a session driving the Playground can switch it: lines of
        // "device=TV" and "screen=Focus" in ui/catalog/build/playground.go (or -Dwp.go). Each change applies once.
        androidx.compose.runtime.LaunchedEffect(Unit) {
            val go = File(System.getProperty("wp.go") ?: listOf("ui/catalog/build/playground.go", "build/playground.go").first { File(it).parentFile?.isDirectory == true })
            var seen = 0L
            while (true) {
                if (go.exists() && go.lastModified() != seen) {
                    seen = go.lastModified()
                    val want = go.readLines().mapNotNull { l -> l.split('=', limit = 2).takeIf { it.size == 2 }?.let { it[0].trim() to it[1].trim() } }.toMap()
                    want["device"]?.let { d -> frames.firstOrNull { it.label.equals(d, true) }?.let { frame = it } }
                    want["screen"]?.replace("Focus, paused", "Focus", ignoreCase = true)?.let { d -> places.firstOrNull { it.label.equals(d, true) }?.let { place = it } }
                    restarts++
                }
                kotlinx.coroutines.delay(400)
            }
        }
        Row(Modifier.fillMaxSize().background(Brush.radialGradient(listOf(Color(0xFF24252B), Color(0xFF0C0D10))))) {
            Column(Modifier.width(210.dp).fillMaxHeight().background(Color(0xFF141417)).verticalScroll(rememberScrollState()).padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp)) {
                BasicText("WordPerch", Modifier.padding(start = 10.dp, top = 6.dp),
                    style = TextStyle(Color.White, 21.sp, FontWeight.SemiBold, letterSpacing = (-0.6).sp))
                Label("Playground")
                if (sessions != null) Pick(if (live) "Kavita · Live" else "Use Kavita", live) { live = !live }
                Spacer(Modifier.height(10.dp))
                Label("Device")
                frames.forEach { f -> Pick(f.label, f == frame) { frame = f } }
                Label("Preview")
                places.forEach { p -> Pick(p.label, p == place) { place = p } }
                if (place.label == "Listen") Label("Silent preview")
                Label("Tools")
                if (artwork != null && library == null) Pick("Local artwork", showArt) { showArt = !showArt }
                Pick("Restart screen", false) { restarts++ }
            }
            BoxWithConstraints(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
                val scale = minOf(maxWidth.value / frame.width, maxHeight.value / frame.height, 1.35f)
                val bezel = RoundedCornerShape((if (frame.device == Device.PHONE) 36 else 12).dp * scale)
                Box(Modifier.size((frame.width * scale).dp, (frame.height * scale).dp).shadow(32.dp, bezel).border(1.dp, Color.White.copy(alpha = 0.16f), bezel).clip(bezel)) {
                    val outer = LocalDensity.current
                    CompositionLocalProvider(LocalDensity provides Density(outer.density * scale, outer.fontScale)) {
                        Box(Modifier.size(frame.width.dp, frame.height.dp)) {
                            key(frame, place, restarts, covers, library) { Screen(fixture, covers, frame, place, library, devices.getOrPut(frame.device) { MemoryStore() }) }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Screen(fixture: Fixture, covers: File?, frame: Frame, place: Place, library: Map<String, String>?, memory: MemoryStore) {
    val scope = rememberCoroutineScope()
    val model = remember {
        val platform = if (library == null) FakePlatform(frame.device, FakeServer(fixture, covers, curatedHome = true))
        else LibraryPlatform(frame.device, library.getValue(if (frame.device == Device.TV) "tv" else "reader"), memory)
        AppModel(platform, scope).also { app ->
            place.go(app)
            val id = library?.get("book")
            if (!id.isNullOrBlank()) app.tour = app.tour?.replace(":75", ":$id")
        }
    }
    DisposableEffect(model) { onDispose { model.client?.close() } }
    CompositionLocalProvider(LocalSafeInsets provides frame.insets) { PreviewApp(model) }
}

/** Let the reader handle its own shortcuts first. Desktop previews have no Android D-pad host. */
@Composable
internal fun PreviewApp(model: AppModel) {
    val focus = LocalFocusManager.current
    Box(Modifier.onKeyEvent { event ->
        if (!model.isTv || event.type != KeyEventType.KeyDown) return@onKeyEvent false
        when (event.key) {
            Key.DirectionRight -> focus.moveFocus(FocusDirection.Right)
            Key.DirectionLeft -> focus.moveFocus(FocusDirection.Left)
            Key.DirectionDown -> focus.moveFocus(FocusDirection.Down)
            Key.DirectionUp -> focus.moveFocus(FocusDirection.Up)
            else -> false
        }
    }) { WordPerchApp(model) }
}

@Composable
private fun Label(text: String) =
    BasicText(text, Modifier.padding(start = 10.dp, top = 12.dp, bottom = 5.dp), style = TextStyle(Color(0xFFA1A1A9), 13.sp, FontWeight.Medium))

@Composable
private fun Pick(text: String, on: Boolean, onClick: () -> Unit) =
    BasicText(text, Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(if (on) Color(0xFFE9E9ED) else Color.Transparent)
        .clickable(onClick = onClick).padding(horizontal = 10.dp, vertical = 7.dp),
        style = TextStyle(if (on) Color(0xFF131418) else Color(0xFFC8C8CE), 14.sp, if (on) FontWeight.SemiBold else FontWeight.Normal))

/** Switch device without losing the selected model, live draft or spot in the conversation. */
@Composable
private fun IntelligencePlayground() {
    var previewReady by remember { mutableStateOf(false) }
    var manualFrame by remember { mutableStateOf(Viewport.PHONE) }
    var scene by remember { mutableStateOf(Scene.HANDOFF) }
    var group by remember { mutableStateOf("Chat & voice") }
    var manual by remember { mutableStateOf(sampleAt(ReviewPlace.HOME)) }
    val tour = remember { ReviewTour().apply { start(TourMode.NOTEBOOK, Viewport.WEB, play = false) } }
    TourClock(tour)
    val conversation = tour.current ?: manual
    val frame = tour.step?.frame ?: manualFrame
    fun takeOver() {
        manual = conversation
        manualFrame = frame
        tour.stop()
    }
    fun open(next: Conversation) {
        takeOver()
        manual = next
    }
    var paper by remember { mutableStateOf(false) }
    var still by remember { mutableStateOf(false) }
    val walk = conversation.walk
    val lab = conversation.lab
    androidx.compose.runtime.LaunchedEffect(walk, walk.step, walk.playing) {
        if (walk.playing) {
            kotlinx.coroutines.delay(if (walk.step == 0 || walk.step == 3) 2200L else 4200L)
            walk.next(conversation)
        }
    }
    androidx.compose.runtime.LaunchedEffect(lab,lab.touring,lab.tourIndex,lab.tray) {
        if (lab.touring && lab.tray == null) {
            kotlinx.coroutines.delay(5400)
            if (lab.input.text.isBlank()) lab.playTurn(lab.tourIndex+1) else lab.touring=false
        }
    }
    val phone = frame == Viewport.TV && (if (conversation.lab.visible) conversation.lab.paired else conversation.link != PhoneLink.OFF)
    Row(Modifier.fillMaxSize().background(Color(0xFF232328))) {
        Column(Modifier.width(220.dp).fillMaxHeight().background(Color(0xFF141417))
            .verticalScroll(rememberScrollState()).padding(12.dp)) {
            BasicText("Design review", Modifier.padding(10.dp), style = TextStyle(Color.White, 21.sp, FontWeight.SemiBold))
            Label("Preview · Simulated only")
            val current = tour.step
            Pick(when {
                tour.finished -> "Replay tour"
                tour.playing -> "Ⅱ   Pause tour"
                tour.active && tour.index == 0 -> "▶   Play tour"
                tour.active -> "▶   Resume tour"
                else -> "▶   Play all displays"
            }, true) {
                if (!tour.active) tour.start(TourMode.SHOWCASE, frame) else tour.toggle(frame)
            }
            if (current != null) {
                Label("${tour.index + 1} / ${tour.steps.size}  ·  ${current.frame.label}")
                Label(current.chapter)
                BasicText(current.caption, Modifier.padding(10.dp), style = TextStyle(Color.White, 16.sp))
                Row {
                    Box(Modifier.weight(1f)) { Pick("Previous", false) { tour.seek(tour.index - 1) } }
                    Box(Modifier.weight(1f)) { Pick("Next", false) { tour.seek(tour.index + 1) } }
                }
                Pick("Next chapter", false) { tour.seek(tour.chapterStart(1),tour.playing) }
                Pick("Speed  ·  ${tour.speed}×", false) {
                    tour.speed = when (tour.speed) { 1f -> 1.5f; 1.5f -> 2f; 2f -> .75f; else -> 1f }
                }
                Pick("Stop and explore", false) { takeOver() }
            }
            Pick("Play Notebook · 5 stories", tour.active && tour.mode == TourMode.NOTEBOOK) { tour.start(TourMode.NOTEBOOK, frame) }
            Pick("Play Ask · 5 stories", tour.active && tour.mode == TourMode.ASK) { tour.start(TourMode.ASK, frame) }
            Pick("Search & return", tour.active && tour.mode == TourMode.SEARCH) { tour.start(TourMode.SEARCH, frame) }
            Pick("Play this display", false) { tour.start(TourMode.SINGLE, frame) }
            Pick("Play every example", false) { tour.start(TourMode.CATALOG, frame) }
            Label("Change device")
            Viewport.entries.chunked(2).forEach { pair ->
                Row {
                    pair.forEach { v ->
                        Box(Modifier.weight(1f)) {
                            val label = when (v) {
                                Viewport.SMALL -> "Android"
                                Viewport.PAD -> "iPad"
                                Viewport.TABLET -> "iPad wide"
                                Viewport.ANDROID -> "Tablet"
                                Viewport.SLATE -> "Tab wide"
                                Viewport.MINI -> "1024×600"
                                Viewport.LARGE -> "1366×1024"
                                Viewport.LANDSCAPE -> "Sideways"
                                Viewport.COMPACT -> "Narrow"
                                else -> v.label
                            }
                            Pick(label, frame == v) {
                                if (tour.active && tour.mode in listOf(TourMode.ASK, TourMode.NOTEBOOK)) {
                                    tour.start(tour.mode, v, tour.index, play = false)
                                } else {
                                    takeOver()
                                    manualFrame = v
                                    if (v == Viewport.TV) conversation.forDisplay() else conversation.typing = false
                                }
                            }
                        }
                    }
                }
            }
            Label("Review shortcuts")
            Pick("Focus reader", conversation.journey.current == ReviewPlace.FOCUS) { open(sampleAt(ReviewPlace.FOCUS)) }
            Pick("X-Ray", conversation.journey.current == ReviewPlace.XRAY) { open(sampleAt(ReviewPlace.FOCUS).also { it.journey.show(ReviewPlace.XRAY) }) }
            Pick("Ask", conversation.journey.current == ReviewPlace.CHATS && conversation.panel == null) {
                open(sampleAt(ReviewPlace.CHATS))
            }
            Pick("Chat drawer", conversation.panel == wordperch.ui.catalog.preview.Panel.HISTORY) {
                scene = Scene.HISTORY
                open(Conversation(scene).startScene(frame, scene))
            }
            Pick("Open conversation", conversation.surface == wordperch.ui.catalog.preview.Surface.CHAT &&
                !conversation.journey.visible && !conversation.study.active && conversation.panel == null) {
                scene = Scene.CHAT
                open(Conversation(scene).startScene(frame, scene))
            }
            Pick("Settings", conversation.journey.current == ReviewPlace.SETTINGS) { open(sampleAt(ReviewPlace.SETTINGS)) }
            Pick("Administration", conversation.journey.current == ReviewPlace.ADMIN) { open(sampleAt(ReviewPlace.ADMIN)) }
            Pick("Relationships", conversation.study.current?.page == wordperch.ui.catalog.preview.StudyPage.BOND) {
                scene = Scene.BOND
                open(Conversation(scene).startScene(frame, scene))
            }
            Pick("Start at Home", conversation.journey.current == ReviewPlace.HOME) { open(sampleAt(ReviewPlace.HOME)) }
            Label("Book → Chat → Book")
            val started = !tour.active && walk.step in 0 until walk.labels.lastIndex
            Pick(if (walk.playing) "Pause reading demo" else if (started) "Continue reading demo" else "Play reading demo",walk.playing) {
                if (walk.playing) walk.playing = false
                else {
                    if (!started) {
                        open(sampleAt(ReviewPlace.PAGE))
                        manual.walk.next(manual)
                    }
                    manual.walk.playing = true
                }
            }
            if (started) {
                Label(walk.labels[walk.step])
                Pick("Next · " + walk.labels[walk.step+1], false) {
                    walk.playing = false
                    walk.next(conversation)
                }
            }
            Pick("Start from the page", false) { open(sampleAt(ReviewPlace.PAGE)) }
            Pick("Start from regular chat", false) {
                scene = Scene.CHAT
                open(Conversation(scene).startScene(frame, scene))
            }
            Label("Other examples")
            val midway = !tour.active && lab.visible && lab.tourIndex in 0 until wordperch.ui.catalog.preview.demoTurns.lastIndex
            Pick(if (lab.touring) "Pause walkthrough" else if (midway) "Continue walkthrough" else "Play walkthrough",lab.touring) {
                if (lab.touring) lab.touring=false
                else if (midway) lab.playTurn(lab.tourIndex+1)
                else {
                    open(sampleAt(ReviewPlace.IDEAS))
                    manual.lab.playTurn(0)
                }
            }
            if (midway) {
                Label(lab.tourLabel)
                Pick("Next step",false) { lab.playTurn(lab.tourIndex+1); lab.touring=false }
            }
            Label("Restart an example")
            val groups = ReviewShelf.entries.map { it.label }.toMutableList()
            groups.add(4, "Story & characters")
            groups.add("Chat & voice")
            groups.forEach { name ->
                val expanded = group == name
                Pick((if (expanded) "⌄  " else "›  ") + name, expanded) { group = if (expanded) "" else name }
                if (expanded) Column(Modifier.padding(start = 12.dp)) {
                    ReviewPlace.entries.filter { it.shelf.label == name }.forEach { p ->
                        Pick(p.label, if (conversation.lab.visible) conversation.lab.page == p else (if (conversation.journey.profileOpen) p == ReviewPlace.PROFILE else conversation.journey.current == p) && !conversation.study.active) {
                            open(sampleAt(p))
                        }
                    }
                    if (name == "Story & characters" || name == "Chat & voice") {
                        Scene.entries.filter { it.supports(frame) && (it.ordinal < Scene.ASK.ordinal) == (name == "Story & characters") }.forEach { s ->
                            Pick(s.title, !conversation.journey.visible && scene == s) {
                                scene = s
                                open(Conversation(s).startScene(frame, s))
                            }
                        }
                    }
                }
            }
            Label("Appearance")
            Pick("Paper", paper) { paper = !paper }
            Pick("Reduce motion", still) { still = !still }
        }
        key(conversation) {
            ReviewFrame(frame, Modifier.weight(1f), phone) {
                Box(Modifier.fillMaxSize().pauseTour(tour).onGloballyPositioned {
                    if (!previewReady && it.size.width > 0 && it.size.height > 0) {
                        previewReady = true
                        println("Design review ready (synthetic data only) " + it.size)
                    }
                }) { Review(conversation, frame, paper, still) }
            }
            if (phone) {
                ReviewFrame(Viewport.PHONE, Modifier.fillMaxWidth(.245f).pauseTour(tour), true) { Companion(conversation, still) }
            }
        }
    }
}

@Composable
internal fun ReviewFrame(frame: Viewport, modifier: Modifier, paired: Boolean, content: @Composable () -> Unit) {
    BoxWithConstraints(modifier.fillMaxHeight().padding(if (paired) 10.dp else 16.dp), contentAlignment = Alignment.Center) {
        // Desktop may temporarily give the preview no room at startup or during a resize.
        // Do not construct a zero-density text layout before the window has settled.
        if (constraints.maxWidth == 0 || constraints.maxHeight == 0) return@BoxWithConstraints
        val scale = minOf(maxWidth.value / frame.w, maxHeight.value / frame.h, 1.35f)
        val bezel = RoundedCornerShape((if (frame.device == Device.PHONE) 36 else 12).dp * scale)
        Box(Modifier.size((frame.w * scale).dp, (frame.h * scale).dp).shadow(32.dp, bezel)
            .border(1.dp, Color.White.copy(alpha = .16f), bezel).clip(bezel)) {
            val outer = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(outer.density * scale, outer.fontScale)) { content() }
        }
    }
}
