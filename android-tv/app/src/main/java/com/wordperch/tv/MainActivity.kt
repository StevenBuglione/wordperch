package com.wordperch.tv

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

private data class BoardPosition(val scene: Scene, val step: Int, val source: Boolean, val tab: String)
private data class Destination(val route: String, val board: BoardPosition?)

private data class ImageActivity(val id: String, val stage: String, val title: String, val detail: String)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val prefs = getSharedPreferences("connection", MODE_PRIVATE)
        val displayId = prefs.getString("display", null) ?: java.util.UUID.randomUUID().toString().also {
            prefs.edit().putString("display", it).apply()
        }
        val address = if (BuildConfig.DEBUG) intent.getStringExtra("testGateway") else null
        val review = if (BuildConfig.DEBUG) getSharedPreferences("emulator-review", MODE_PRIVATE) else null
        if (address == "http://127.0.0.1:8253") review?.edit()?.putString("address", address)?.apply()
        val reviewAddress = address ?: review?.getString("address", null)
        val access = if (BuildConfig.DEBUG) intent.getStringExtra("testAccess") else null
        setContent {
            var displayAddress by remember { mutableStateOf(
                (if (BuildConfig.DEBUG) intent.getStringExtra("testDisplay") else null)
                    ?: prefs.getString("v2-display-address", null)
            ) }
            var autoConnect by remember { mutableStateOf(true) }
            var useLegacyWorkspace by remember { mutableStateOf(reviewAddress != null) }
            val activeDisplay = displayAddress?.takeIf { displayUrl(it) != null }
            when {
                activeDisplay != null -> DisplayWeb(activeDisplay) {
                    autoConnect = false
                    displayAddress = null
                    prefs.edit().remove("v2-display-address").apply()
                }
                useLegacyWorkspace -> Workspace(
                    reviewAddress ?: prefs.getString("gateway", BuildConfig.PILOT_GATEWAY).orEmpty(),
                    access.orEmpty(),
                    displayId,
                    rememberAddress = {
                        review?.edit()?.remove("address")?.apply()
                        prefs.edit().putString("gateway", it).apply()
                    },
                    openDisplay = {
                        prefs.edit().putString("v2-display-address", it).apply()
                        displayAddress = it
                    },
                )
                else -> TailnetOnboarding(
                    autoConnect = autoConnect,
                    onSelect = { selected ->
                        prefs.edit().putString("v2-display-address", selected).apply()
                        displayAddress = selected
                    },
                    onOpenLegacy = { useLegacyWorkspace = true },
                )
            }
        }
    }
}

@Composable
private fun Workspace(
    initialAddress: String, initialToken: String, displayId: String,
    rememberAddress: (String) -> Unit, openDisplay: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var gateway by remember { mutableStateOf(runCatching { Gateway(initialAddress, initialToken) }.getOrNull()) }
    var address by remember { mutableStateOf(initialAddress) }
    var tab by remember { mutableStateOf("Library") }
    var books by remember { mutableStateOf(if (gateway == null) sampleBooks else emptyList()) }
    var resume by remember { mutableStateOf<Resume?>(null) }
    var notes by remember { mutableStateOf(if (gateway == null) sampleNotes else emptyList()) }
    var boards by remember { mutableStateOf<List<Scene>>(if (gateway == null) listOf(sampleTree, sampleGuide) else emptyList()) }
    var board by remember { mutableStateOf<Scene?>(null) }
    var boardSource by remember { mutableStateOf(false) }
    var node by remember { mutableIntStateOf(0) }
    var focus by remember { mutableStateOf("") }
    var reply by remember { mutableStateOf("") }
    var imageActivity by remember { mutableStateOf<ImageActivity?>(null) }
    var liveVisual by remember { mutableStateOf<Pair<String, JSONObject>?>(null) }
    var hiddenImageActivity by remember { mutableStateOf("") }
    var live by remember(gateway) { mutableStateOf<JSONObject?>(null) }
    var connected by remember { mutableStateOf(false) }
    var loading by remember { mutableStateOf(gateway != null) }
    var saving by remember { mutableStateOf(false) }
    var justSaved by remember(gateway) { mutableStateOf(setOf<String>()) }
    var generation by remember { mutableIntStateOf(0) }
    var dataError by remember { mutableStateOf("") }

    var reading by remember { mutableStateOf<TvSection?>(null) }
    var resumeWord by remember { mutableStateOf(false) }
    val continued = books.firstOrNull { it.id == resume?.id } ?: books.firstOrNull()
    var webRoute by remember { mutableStateOf("Home") }
    var webQueryVersion by remember { mutableIntStateOf(0) }
    val webHistory = remember { mutableStateListOf<Destination>() }
    var webQuery by remember { mutableStateOf<String?>(null) }
    var chapterPickerIndex by remember { mutableStateOf<Int?>(null) }
    var pendingRead by remember { mutableStateOf<Pair<String, Int>?>(null) }
    var readerEdition by remember { mutableStateOf<TvEdition?>(null) }
    val webId = webRoute.let { Regex("^(?:Edition|Cast|TV contents|All sections|Book notes|Book boards) ([0-9]+).*").matchEntire(it)?.groupValues?.get(1) }
    val noteEditionTitle = webRoute.takeIf { it.startsWith("Note ") }?.let { route ->
        notes.firstOrNull { route.substringAfter("Note ").substringBefore(" ") == it.id }?.title
    }
    val requestedBook = pendingRead?.first?.let { id -> books.find { it.id == id } } ?:
        webId?.let { id -> books.find { it.id == id } } ?: noteEditionTitle?.let { title -> books.find { it.title.equals(title, true) } } ?: if (tab == "Library") continued else null
    var readerFrame by remember { mutableStateOf<String?>(null) }
    var readerAction by remember { mutableStateOf(0 to "") }
    fun changeWeb(route: String, push: Boolean = true) {
        val sameBookSection = Regex("^(?:Edition|Book notes|Book boards) ([0-9]+)$")
        val previousBook = sameBookSection.matchEntire(webRoute)?.groupValues?.get(1)
        val nextBook = sameBookSection.matchEntire(route)?.groupValues?.get(1)
        if (push && webRoute != route && (previousBook == null || previousBook != nextBook)) {
            val state = board?.let { BoardPosition(it, node, boardSource, tab) }
            webHistory.add(Destination(webRoute, state))
        }
        webRoute = route
        chapterPickerIndex = null
        tab = when { route.startsWith("Book notes") || route.startsWith("Note ") || route == "Notebook" -> "Notebook"; route.startsWith("Book boards") || route.startsWith("Board ") || route in setOf("Saved","Boards") -> "Boards"; else -> "Library" }
        board = null
        node = 0
        boardSource = false
        reading = null
        readerEdition = null
        readerFrame = null
        pendingRead = null
    }
    fun webBack() {
        reply = ""
        val destination = webHistory.removeLastOrNull() ?: Destination("Home", null)
        changeWeb(destination.route, false)
        destination.board?.let {
            board = it.scene
            node = it.step
            boardSource = it.source
            tab = it.tab
        }
    }
    var edition by remember(requestedBook?.id, gateway) { mutableStateOf<TvEdition?>(null) }
    var loadedEditionId by remember(gateway) { mutableStateOf<String?>(null) }
    var editionError by remember(requestedBook?.id, gateway) { mutableStateOf(false) }
    val androidxPrefs = LocalContext.current.getSharedPreferences("tv-reading", 0)
    var retryEdition by remember { mutableIntStateOf(0) }
    LaunchedEffect(gateway, requestedBook?.id, resume, retryEdition) {
        val b = requestedBook ?: return@LaunchedEffect
        try {
            edition = withContext(Dispatchers.IO) { gateway?.companion(b.id) }
            loadedEditionId = b.id
            editionError = false
        } catch (e: CancellationException) { throw e }
        catch (_: Exception) { editionError = true }
    }
    LaunchedEffect(pendingRead, edition, editionError, loadedEditionId) {
        val request = pendingRead ?: return@LaunchedEffect
        val book = edition?.takeIf { it.id == request.first }
        if (book != null) {
            val local = savedTvIndex(book, androidxPrefs)
            val anchor = request.second.takeIf { it >= 0 } ?: local
            val chapter = book.sections.firstOrNull { anchor != null && anchor in it.start until it.end } ?: book.currentSection
            resumeWord = request.second < 0 || (local != null && local == request.second) ||
                (chapter == book.currentSection && request.second > chapter.start)
            readerEdition = book; reading = chapter; pendingRead = null
        } else if (editionError || loadedEditionId == request.first) { reply = "The reader is unavailable for this edition."; pendingRead = null }
    }
    val prefs = androidxPrefs
    val syncBookmarks = remember(gateway) { kotlinx.coroutines.sync.Mutex() }
    suspend fun flushBookmarks(server: Gateway) {
        syncBookmarks.lock()
        try {
            withContext(Dispatchers.IO) {
                val prefix = "pending:${server.storageKey}:"
                for ((key, value) in prefs.all) {
                    if (!key.startsWith(prefix) || value !is String) continue
                    try {
                        server.savePosition(key.removePrefix(prefix), JSONObject(value))
                        withContext(Dispatchers.Main.immediate) {
                            if (prefs.getString(key, null) == value) prefs.edit().remove(key).apply()
                        }
                    } catch (e: CancellationException) { throw e } catch (_: java.io.IOException) { continue }
                }
            }
        } finally { syncBookmarks.unlock() }
    }
    LaunchedEffect(gateway) {
        val server = gateway ?: return@LaunchedEffect
        while (isActive) { flushBookmarks(server); delay(30000) }
    }
    suspend fun refresh(server: Gateway) {
        loading = true
        dataError = ""
        try {
            books = withContext(Dispatchers.IO) { server.library() }
            connected = true
            resume = withContext(Dispatchers.IO) { server.resume() }
            notes = withContext(Dispatchers.IO) { server.notes() }
            boards = withContext(Dispatchers.IO) { server.boards() }
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            dataError = error.message ?: "The gateway is unavailable."
        } finally {
            loading = false
        }
    }

    fun fromBrowser(route: String, offset: Int) {
        when {
            route == "Back" -> if (boardSource) boardSource = false else webBack()
            route in setOf("Session", "Glasses", "Settings", "Offline") -> changeWeb(route)
            route.startsWith("TV read ") -> {
                val id = route.removePrefix("TV read ")
                if (books.any { it.id == id }) pendingRead = id to offset
            }
            route.startsWith("Note ") -> {
                if (notes.any { route == "Note ${it.id}" || route == "Note ${it.id} source" }) changeWeb(route)
            }
            route.startsWith("Board ") -> {
                val id = route.removePrefix("Board ").substringBefore(" ")
                val selected = board?.takeIf { it.id == id } ?: boards.find { it.id == id }
                if (selected != null) {
                    val selectedStep = if (board?.id == selected.id) node else 0
                    val selectedTab = if (board?.id == selected.id) tab else "Boards"
                    changeWeb(route)
                    board = selected
                    node = selectedStep
                    tab = selectedTab
                }
            }
            route in setOf("Home", "Library", "Saved", "Notebook", "Boards", "Search") -> {
                webQuery = null; changeWeb(route)
            }
            Regex("^(?:Edition|Cast|TV contents|All sections|Book notes|Book boards) [0-9]+(?: / [^/]{1,140})?$").matches(route) -> changeWeb(route)
        }
    }

    fun webAction(name: String, raw: String) {
        val server = gateway
        val currentBoard = board
        when (name) {
            "pair-v2-display" -> {
                val entered = runCatching { JSONObject(raw).optString("address").trim() }.getOrNull() ?: return
                if (displayUrl(entered) == null) dataError = "Enter the private WordPerch server HTTPS address."
                else openDisplay(entered)
            }

            "note-back" -> {
                val destination = raw.trim('"')
                if (notes.any { destination == "Note ${it.id}" } && webRoute == "$destination source") {
                    if (webHistory.lastOrNull()?.route == destination) webBack()
                    else changeWeb(destination, false)
                }
            }
            "board-step" -> {
                val selected = raw.toIntOrNull()
                if (currentBoard != null && selected != null && selected in currentBoard.nodes.indices) {
                    node = selected
                    boardSource = false
                    server?.let { scope.launch(Dispatchers.IO) { runCatching { it.pauseGuide(currentBoard.id) } } }
                }
            }
            "board-pause", "board-source" -> {
                if (currentBoard == null) return
                if (name == "board-source") boardSource = !boardSource
                server?.let { scope.launch(Dispatchers.IO) { runCatching { it.pauseGuide(currentBoard.id) } } }
            }
            "board-save" -> if (currentBoard != null && server != null && !saving) scope.launch {
                saving = true
                try {
                    withContext(Dispatchers.IO) { server.save(currentBoard) }
                    justSaved = justSaved + currentBoard.id
                    boards = withContext(Dispatchers.IO) { server.boards() }
                } catch (e: CancellationException) { throw e }
                catch (_: Exception) { reply = "Couldn’t save this board. Try again." }
                finally { saving = false }
            }
            "live-action" -> if (server != null) {
                val data = runCatching { JSONObject(raw) }.getOrNull() ?: return
                if (data.optString("action") !in setOf("save", "undo", "dismiss", "open-visual")) return
                if (data.optString("id") != live?.optString("id")) return
                val visual = if (data.optString("action") == "open-visual") liveVisual?.takeIf { it.first == data.optString("id") }?.second else null
                if (data.optString("action") == "open-visual") {
                    if (visual == null) return
                    data.put("action", "dismiss")
                }
                data.put("display", displayId)
                scope.launch {
                    try {
                        val next = withContext(Dispatchers.IO) { server.liveAction(data) }
                        if (next.optString("id") == live?.optString("id") &&
                            next.optInt("version") >= (live?.optInt("version") ?: 0)) live = next
                        if (data.optString("action") != "dismiss") generation++
                        if (visual != null) {
                            liveVisual = null
                            val incoming = scene(visual.getJSONObject("scene"))
                            changeWeb("Board ${incoming.id}")
                            board = incoming
                            reply = ""
                        }
                    } catch (error: CancellationException) { throw error }
                    catch (error: Exception) { reply = error.message ?: "The note changed. Try again." }
                }
            }
            "reply-dismiss" -> reply = ""
            "activity-dismiss" -> imageActivity?.let { hiddenImageActivity = it.id }
            "connect-retry" -> server?.let { generation++ }
            "connect" -> {
                val fields = runCatching { JSONObject(raw) }.getOrNull() ?: return
                val addressValue = fields.optString("address").trim()
                val keyValue = fields.optString("key")
                runCatching { Gateway(addressValue, keyValue) }
                    .onSuccess {
                        connected = false
                        address = addressValue
                        gateway = it
                        rememberAddress(addressValue)
                        changeWeb("Home", false)
                    }
                    .onFailure { dataError = it.message ?: "Check your gateway address." }
            }
            "reader-start", "reader-back", "reader-speed-down", "reader-speed-up", "reader-size-down", "reader-size-up",
            "reader-previous", "reader-next", "reader-contents" -> readerAction = readerAction.first + 1 to name
        }
    }

    fun applyPresentation(result: JSONObject) {
        when (result.optString("action")) {
            "navigate" -> {
                val dest = result.getString("tab")
                if (dest in setOf("Library", "Session", "Notebook", "Boards")) {
                    val book = result.optString("bookId").takeIf { id -> books.any { it.id == id } }
                        ?: webId ?: requestedBook?.id
                    val location = when {
                        book != null && dest == "Notebook" -> "Book notes $book"
                        book != null && dest == "Boards" -> "Book boards $book"
                        dest == "Session" -> "Glasses"
                        else -> dest
                    }
                    changeWeb(location)
                }
            }
            "search" -> { webQuery = result.getString("query"); webQueryVersion++; changeWeb("Search") }
            "open" -> {
                val destination = result.getString("tab")
                val entries = if (destination == "Notebook") notes else books
                entries.firstOrNull { it.id == result.getString("id") }?.let { item ->
                    fromBrowser(if (destination == "Notebook") "Note ${item.id}" else "Edition ${item.id}", -1)
                }
            }
            "back" -> when {
                reading != null -> reading = null
                boardSource -> boardSource = false
                else -> webBack()
            }
            "step" -> board?.let {
                if (!result.has("guideId") || (result.getString("guideId") == it.id && result.optInt("fromStep") == node && !boardSource))
                    node = result.getInt("step").coerceIn(0, it.nodes.lastIndex)
            }
            "source" -> boardSource = true
            "clearChapter" -> {
                webHistory.removeAll { it.board?.scene?.kind in setOf("recap", "characters") }
                if (board?.kind in setOf("recap", "characters")) webBack()
                boards = boards.filterNot { it.kind in setOf("recap", "characters") }
            }
            "scene" -> {
                val incoming = scene(result.getJSONObject("scene"))
                changeWeb("Board ${incoming.id}")
                if (incoming.kind in setOf("recap", "characters")) tab = "Session"
                board = incoming
            }
        }
        reply = if (result.optJSONObject("scene")?.optString("kind") == "image") "" else result.optString("reply")
        if (result.optString("action") == "navigate" && tab == "Notebook") generation++
    }

    LaunchedEffect(gateway) {
        val server = gateway ?: return@LaunchedEffect
        var after = 0
        var activityVersion = 0
        var liveVersion = 0
        var seenNoteUpdate = ""
        var first = true
        var acknowledge = false
        while (isActive) {
            if (acknowledge) withFrameNanos { }
            val state = JSONObject().put("after", after).put("tab", tab).put("step", node)
                .put("displayId", displayId).put("liveVersion", liveVersion).put("activityVersion", activityVersion).put("snapshot", first)
                .put("acknowledge", acknowledge)
                .put("entry", webRoute.takeIf { it.startsWith("Note ") }?.substringAfter("Note ")?.substringBefore(" ") ?: webId.orEmpty()).put("board", board?.id.orEmpty()).put("focused", focus)
            try {
                val update = withContext(Dispatchers.IO) { server.display(state) }
                after = update.getInt("sequence")
                activityVersion = update.optInt("activityVersion")
                liveVersion = update.optInt("liveVersion")
                val nextLive = update.optJSONObject("live")
                if (nextLive?.optString("id") != live?.optString("id")) liveVisual = null
                if (nextLive == null || nextLive.optString("id") != live?.optString("id") ||
                    nextLive.optInt("version") >= (live?.optInt("version") ?: 0)) live = nextLive
                val noteUpdate = nextLive?.takeIf { it.optInt("notesChanged") > 0 }
                    ?.let { it.optString("id") + ":" + it.optInt("notesChanged") }.orEmpty()
                if (noteUpdate.isNotEmpty() && noteUpdate != seenNoteUpdate) {
                    seenNoteUpdate = noteUpdate
                    generation++
                }
                imageActivity = update.optJSONObject("activity")?.let {
                    ImageActivity(it.getString("id"), it.getString("stage"), it.getString("title"), it.getString("detail"))
                }
                val result = update.optJSONObject("result")
                val visualReady = result?.optJSONObject("scene")?.optString("kind") in setOf("image", "characters", "recap")
                val activeId = live?.takeIf { it.optBoolean("open") }?.optString("id")
                if (visualReady && activeId != null && result?.optJSONObject("scene")?.optString("kind") != "recap") {
                    liveVisual = activeId to result!!
                } else result?.let(::applyPresentation)
                acknowledge = result != null
                first = false
            } catch (error: CancellationException) { throw error }
            catch (_: Exception) { delay(3000) }
        }
    }

    LaunchedEffect(gateway, generation) { gateway?.let { refresh(it) } }
    Box(Modifier.fillMaxSize().background(Color(0xff0b0c0e))) {
        val currentEdition = edition
        val connection = JSONObject().put("address", address).put("error", dataError).put("connected", connected)
        val detailState = JSONObject().put("connection", connection)
            .put("boardStep", node).put("boardSource", boardSource).put("boardSaving", saving)
        imageActivity?.takeUnless { it.id == hiddenImageActivity }?.let { item ->
            detailState.put("activity", JSONObject().put("stage", item.stage).put("title", item.title).put("detail", item.detail))
        }
        if (reply.isNotBlank()) detailState.put("reply", reply)
        chapterPickerIndex?.let { detailState.put("chapterPickerIndex", it) }
        live?.let { session ->
            val payload = JSONObject(session.toString())
            imageActivity?.let { payload.put("activity", JSONObject().put("stage", it.stage).put("title", it.title)) }
            liveVisual?.takeIf { it.first == session.optString("id") }?.second?.optJSONObject("scene")?.let {
                payload.put("availableVisual", it.optString("kind"))
            }
            detailState.put("live", payload)
        }
        board?.let { selected ->
            detailState.put("activeBoard", boardRecord(selected))
                .put("boardSaved", selected.id in justSaved || boards.any { it.id == selected.id })
        }
        val displayRoute = when {
            webRoute == "Home" && !connected && loading -> "Connecting"
            webRoute == "Home" && !connected -> if (gateway == null) "Settings" else "Offline"
            else -> webRoute
        }
        val webState = remember(displayRoute, webQuery, webQueryVersion, books, continued?.id, currentEdition, notes, boards, detailState.toString(), reading) {
            browseState(displayRoute, webQuery, webQueryVersion, books, continued?.id, currentEdition,
                currentEdition?.let { savedTvIndex(it, prefs) }, currentEdition?.let { readingSpeed(it, prefs) }, notes, boards, detailState)
        }
        key(gateway) {
            BrowseWeb(gateway, webState, if (reading != null) readerFrame else null,
                ::fromBrowser, ::webAction, { focus = it })
        }
        reading?.let { section ->
            val shown = readerEdition ?: edition
            val server = gateway
            if (shown != null && server != null) key(shown.edition, section.start) {
                WordReader(shown, section, server, resumeWord, readerAction,
                    present = { readerFrame = it }, sendBookmark = { scope.launch { flushBookmarks(server) } },
                    openContents = { index -> changeWeb("All sections ${shown.id}"); chapterPickerIndex = index; retryEdition++ },
                    nextChapter = { reading = it; resumeWord = false },
                    close = { reading = null; readerFrame = null; retryEdition++ })
            }
        }
    }
}

private fun readingSpeed(book: TvEdition, prefs: android.content.SharedPreferences): Int {
    val remote = book.position.optInt("wpm", 300)
    val speed = if (savedTvIndex(book, prefs) == null) remote else prefs.getInt("speed:${book.edition}", remote)
    return speed.coerceIn(100, 2400)
}

private fun savedTvIndex(book: TvEdition, prefs: android.content.SharedPreferences): Int? {
    val id=book.edition
    return prefs.getInt("index:$id",-1).takeIf { it in 0 until book.count &&
        prefs.getLong("saved:$id",0) >= book.position.optLong("savedAt",0) }
}

@Composable
private fun WordReader(book: TvEdition, section: TvSection, gateway: Gateway, resume: Boolean, action: Pair<Int, String>,
                       present: (String) -> Unit, sendBookmark: () -> Unit, openContents: (Int) -> Unit,
                       nextChapter: (TvSection) -> Unit, close: () -> Unit) {
    val prefs=LocalContext.current.getSharedPreferences("tv-reading",0)
    val segment = remember { mutableStateMapOf<Int, List<TvWord>>() }
    var blockIndex by remember { mutableIntStateOf(0) }
    var restarting by remember { mutableStateOf(false) }
    val block = section.blocks[blockIndex]
    val words = segment[block.start].orEmpty()
    var index by remember(section) { mutableIntStateOf(0) }
    var speed by remember { mutableIntStateOf(readingSpeed(book, prefs)) }
    var playing by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    var retry by remember { mutableIntStateOf(0) }
    var wordSize by remember { mutableIntStateOf(prefs.getInt("sharedWordSize", 96).coerceIn(48, 160)) }
    fun resize(amount: Int) {
        wordSize = (wordSize + amount).coerceIn(48, 160)
        prefs.edit().putInt("sharedWordSize", wordSize).apply()
    }
    val openedAt = remember { System.currentTimeMillis() }
    var dirty by remember { mutableStateOf(false) }
    val next = book.sections.firstOrNull { it.start == section.end }
    fun save() {
        if (!dirty || words.isEmpty()) return
        dirty = false
        val now = System.currentTimeMillis()
        val at = section.blocks[blockIndex].start
        val word = segment[at]?.getOrNull(index) ?: return
        val absolute = at + index
        val edit = prefs.edit().putInt("index:${book.edition}", absolute)
            .putInt("speed:${book.edition}", speed).putLong("saved:${book.edition}", now)
        if (word.spine > 0) {
            val locator = JSONObject().put("id", book.id).put("title", book.title).put("edition", book.edition)
                .put("index", word.legacy).put("textOffset", word.offset).put("spine", word.spine)
                .put("fraction", absolute.toDouble() / (book.count - 1).coerceAtLeast(1)).put("complete", absolute == book.count - 1)
                .put("wpm", speed).put("chapter", section.label).put("openedAt", openedAt).put("savedAt", now)
            edit.putString("pending:${gateway.storageKey}:${book.id}", locator.toString())
        }
        edit.apply()
        sendBookmark()
    }
    suspend fun load(which: Int): List<TvWord> {
        val start = section.blocks[which].start
        val end = section.blocks.getOrNull(which + 1)?.start ?: section.end
        return segment[start] ?: withContext(Dispatchers.IO) { gateway.words(book, start, end) }.also { segment[start] = it }
    }
    LaunchedEffect(section, retry) {
        failed = false
        try {
            val resumeAtWord = (resume || retry > 0) && !restarting
            val local = if (resumeAtWord) savedTvIndex(book, prefs)?.takeIf { it in section.start until section.end } else null
            blockIndex = if (!resumeAtWord) 0 else section.blocks.indexOfLast {
                when {
                    local != null -> it.start <= local
                    book.position.has("textOffset") -> it.offset <= book.position.getInt("textOffset")
                    else -> it.legacy <= book.position.optInt("index", -1)
                }
            }.coerceAtLeast(0)
            val page = load(blockIndex)
            index = if (!resumeAtWord) 0 else if (local != null) local - section.blocks[blockIndex].start
                else page.indexOfFirst { it.legacy == book.position.optInt("index",-1) &&
                    (!book.position.has("textOffset") || it.offset == book.position.optInt("textOffset")) }.coerceAtLeast(0)
            restarting = false
        } catch (e: CancellationException) { throw e } catch (_: Exception) { failed = true }
    }
    LaunchedEffect(blockIndex, words.isNotEmpty()) {
        if (words.isEmpty()) return@LaunchedEffect
        val upcoming = blockIndex + 1
        if (upcoming < section.blocks.size) try { load(upcoming) }
            catch (e: CancellationException) { throw e } catch (_: Exception) { /* Retry when playback reaches this block. */ }
        val retained = section.blocks.subList(blockIndex, (blockIndex + 2).coerceAtMost(section.blocks.size)).map { it.start }
        segment.keys.toList().filterNot(retained::contains).forEach(segment::remove)
    }
    LaunchedEffect(playing, speed) {
        if (!playing) return@LaunchedEffect
        var deadline = android.os.SystemClock.uptimeMillis().toDouble()
        while (section.blocks[blockIndex].start + index + 1 < section.end) {
            deadline += 60000.0 / speed
            delay((deadline.toLong() - android.os.SystemClock.uptimeMillis()).coerceAtLeast(1))
            val page = segment.getValue(section.blocks[blockIndex].start)
            if (index == page.lastIndex) {
                try { load(blockIndex + 1) }
                catch (e: CancellationException) { throw e }
                catch (_: Exception) { failed = true; playing = false; save(); return@LaunchedEffect }
                index = 0
                blockIndex++
                deadline = maxOf(deadline, android.os.SystemClock.uptimeMillis().toDouble())
            } else index++
            dirty = true
            if (index % 64 == 0 && index != 0) save()
        }
        playing = false
        save()
    }
    val latestSave by rememberUpdatedState({save()})
    DisposableEffect(Unit){onDispose { latestSave() }}
    val current = words.getOrNull(index)
    val absolute = block.start + index
    val finished = current != null && absolute + 1 == section.end
    val frame = JSONObject().put("book", book.title).put("chapter", section.label)
        .put("index", absolute).put("count", book.count).put("start", section.start).put("end", section.end)
        .put("wpm", speed).put("size", wordSize).put("playing", playing).put("failed", failed)
        .put("finished", finished).put("complete", finished && next == null)
        .put("word", current?.let { JSONArray(listOf(it.left, it.pivot, it.right)) } ?: JSONObject.NULL)
        .toString()
    SideEffect { present(frame) }
    var consumed by remember { mutableIntStateOf(action.first) }
    LaunchedEffect(action.first) {
        if (consumed == action.first) return@LaunchedEffect
        consumed = action.first
        when (action.second) {
            "reader-back" -> { save(); close() }
            "reader-contents" -> { save(); openContents(absolute) }
            "reader-start" -> when {
                failed -> retry++
                playing -> { playing = false; save() }
                finished && next != null -> { save(); nextChapter(next) }
                finished -> { restarting = true; index = 0; blockIndex = 0; retry++ }
                current != null -> { playing = true; dirty = true }
                else -> Unit
            }
            "reader-speed-down", "reader-speed-up" -> {
                speed = (speed + if (action.second.endsWith("up")) 25 else -25).coerceIn(100, 2400)
                dirty = current != null
                save()
            }
            "reader-size-down", "reader-size-up" -> resize(if (action.second.endsWith("up")) 4 else -4)
            "reader-previous", "reader-next" -> if (current != null) {
                playing = false
                val target = (absolute + if (action.second.endsWith("next")) 1 else -1).coerceIn(section.start, section.end - 1)
                val page = section.blocks.indexOfLast { it.start <= target }
                try {
                    load(page)
                    index = target - section.blocks[page].start
                    blockIndex = page
                    dirty = true
                    save()
                } catch (e: CancellationException) { throw e }
                catch (_: Exception) { failed = true }
            }
        }
    }
}
