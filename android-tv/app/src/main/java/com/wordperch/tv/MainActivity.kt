package com.wordperch.tv

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.*
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

private val ink = Color(0xff101113)
private val panel = Color(0xff202226)
private val lifted = Color(0xff3a3c41)
private val cream = Color(0xfff3f4f5)
private val pale = Color(0xffcdcdcd)
private val green = Color(0xffdedede)
private val muted = Color(0xffafafaf)
private val brass = Color(0xffedc992)
private val round = RoundedCornerShape(8.dp)
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
private val shelfScroll = object : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float {
        val end = offset + size
        return when {
            size > containerSize && offset < 0f && end > containerSize -> 0f
            offset < 0f -> offset
            end > containerSize -> end - containerSize
            else -> 0f
        }
    }
}

private val tabs = listOf("Library", "Session", "Notebook", "Boards")

private data class ImageActivity(val id: String, val stage: String, val title: String, val detail: String)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val prefs = getSharedPreferences("connection", MODE_PRIVATE)
        val address = if (BuildConfig.DEBUG) intent.getStringExtra("testGateway") else null
        val review = if (BuildConfig.DEBUG) getSharedPreferences("emulator-review", MODE_PRIVATE) else null
        if (address == "http://127.0.0.1:8253") review?.edit()?.putString("address", address)?.apply()
        val reviewAddress = address ?: review?.getString("address", null)
        val access = if (BuildConfig.DEBUG) intent.getStringExtra("testAccess") else null
        setContent {
            MaterialTheme {
                Workspace(reviewAddress ?: prefs.getString("gateway", BuildConfig.PILOT_GATEWAY).orEmpty(), access.orEmpty(), BuildConfig.DEBUG && reviewAddress != null) {
                    review?.edit()?.remove("address")?.apply()
                    prefs.edit().putString("gateway", it).apply()
                }
            }
        }
    }
}

@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
private fun Workspace(initialAddress: String, initialToken: String, testConnection: Boolean, rememberAddress: (String) -> Unit) {
    val scope = rememberCoroutineScope()
    var gateway by remember { mutableStateOf(runCatching { Gateway(initialAddress, initialToken) }.getOrNull()) }
    var address by remember { mutableStateOf(initialAddress) }
    var token by remember { mutableStateOf(initialToken) }
    var tab by remember { mutableStateOf("Library") }
    var books by remember { mutableStateOf(if (gateway == null) sampleBooks else emptyList()) }
    var resume by remember { mutableStateOf<Resume?>(null) }
    var notes by remember { mutableStateOf(if (gateway == null) sampleNotes else emptyList()) }
    var noteSection by remember { mutableStateOf("Overview") }
    var noteEdition by remember { mutableStateOf("") }
    var noteIdea by remember { mutableStateOf("") }
    var noteQuery by remember { mutableStateOf("") }
    var boards by remember { mutableStateOf<List<Scene>>(if (gateway == null) listOf(sampleTree, sampleGuide) else emptyList()) }
    var active by remember { mutableStateOf<Entry?>(null) }
    var board by remember { mutableStateOf<Scene?>(null) }
    var priorChapterBoard by remember { mutableStateOf<Pair<Scene, Int>?>(null) }
    var boardSource by remember { mutableStateOf(false) }
    var node by remember { mutableIntStateOf(0) }
    var focus by remember { mutableStateOf("") }
    var query by remember { mutableStateOf("") }
    var reply by remember { mutableStateOf("") }
    var imageActivity by remember { mutableStateOf<ImageActivity?>(null) }
    var hiddenImageActivity by remember { mutableStateOf("") }
    var assistant by remember { mutableStateOf(false) }
    var settings by remember { mutableStateOf(false) }
    var connected by remember { mutableStateOf(false) }
    var loading by remember { mutableStateOf(gateway != null) }
    var saving by remember { mutableStateOf(false) }
    var justSaved by remember(gateway) { mutableStateOf(setOf<String>()) }
    var generation by remember { mutableIntStateOf(0) }
    var dataError by remember { mutableStateOf("") }
    val primaryFocus = remember { FocusRequester() }
    val micFocus = remember { FocusRequester() }
    val settingsFocus = remember { FocusRequester() }

    var menu by remember { mutableStateOf(false) }
    var searching by remember { mutableStateOf(false) }
    var portrait by remember { mutableStateOf<TvPerson?>(null) }
    var reading by remember { mutableStateOf<TvSection?>(null) }
    var resumeWord by remember { mutableStateOf(false) }
    var returnBook by remember { mutableStateOf<Entry?>(null) }
    var returnShelf by remember { mutableStateOf("") }
    var returnId by remember { mutableStateOf("") }
    val heroFocus = remember { FocusRequester() }
    val menuFocus = remember { FocusRequester() }
    val searchFocus = remember { FocusRequester() }
    val resultFocus = remember { FocusRequester() }
    var searchEditor by remember { mutableStateOf(false) }
    val continued = books.firstOrNull { it.id == resume?.id } ?: books.firstOrNull()
    var webRoute by remember { mutableStateOf<String?>("Home") }
    val webHistory = remember { mutableStateListOf<String>() }
    var webQuery by remember { mutableStateOf<String?>(null) }
    var pendingRead by remember { mutableStateOf<Pair<String, Int>?>(null) }
    var readerEdition by remember { mutableStateOf<TvEdition?>(null) }
    val webId = webRoute?.let { Regex("^(?:Edition|Cast|TV contents|All sections|Book notes|Book boards) ([0-9]+).*").matchEntire(it)?.groupValues?.get(1) }
    val requestedBook = pendingRead?.first?.let { id -> books.find { it.id == id } } ?:
        webId?.let { id -> books.find { it.id == id } } ?: if (tab == "Library") (active ?: continued) else null
    val useWeb = webRoute != null && gateway != null && connected && !settings && !assistant && board == null && active == null
    fun changeWeb(route: String, push: Boolean = true) {
        if (push && webRoute != null && webRoute != route) webHistory.add(webRoute!!)
        webRoute = route
        tab = when { route.startsWith("Book notes") || route == "Notebook" -> "Notebook"; route.startsWith("Book boards") || route in setOf("Saved","Boards") -> "Boards"; else -> "Library" }
        active = null; board = null; reading = null; readerEdition = null; portrait = null; searching = false
        settings = false; assistant = false; menu = false; pendingRead = null
    }
    fun webBack() { changeWeb(webHistory.removeLastOrNull() ?: "Home", false) }
    var edition by remember(requestedBook?.id, gateway) { mutableStateOf<TvEdition?>(null) }
    var loadedEditionId by remember(gateway) { mutableStateOf<String?>(null) }
    var editionError by remember(requestedBook?.id, gateway) { mutableStateOf(false) }
    val androidxPrefs = androidx.compose.ui.platform.LocalContext.current.getSharedPreferences("tv-reading", 0)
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
    fun closePage() {
        reading = null
        portrait = null
        active = null
        board = priorChapterBoard?.first
        node = priorChapterBoard?.second ?: 0
        priorChapterBoard = null
        boardSource = false
        returnBook?.let { source -> tab = "Library"; active = source; returnBook = null }
    }
    fun backFromNative() {
        if (webHistory.isNotEmpty() && priorChapterBoard == null) webBack()
        else closePage()
    }

    fun navigate(destination: String) {
        returnBook = null
        returnId = ""
        returnShelf = ""
        searchEditor = false
        searching = false
        menu = false
        priorChapterBoard = null
        closePage()
        query = ""
        tab = destination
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
            route == "Back" -> webBack()
            route in setOf("Session", "Glasses", "Settings") -> {
                webRoute?.let(webHistory::add)
                webRoute = null; navigate(if (route == "Session") route else "Library")
                assistant = route == "Glasses"; settings = route == "Settings"
            }
            route.startsWith("TV read ") -> {
                val id = route.removePrefix("TV read ")
                if (books.any { it.id == id }) pendingRead = id to offset
            }
            route.startsWith("Note ") -> notes.find { "Note ${it.id}" == route }?.let {
                webRoute?.let(webHistory::add); webRoute = null; navigate("Notebook"); active = it
            }
            route.startsWith("Board ") -> boards.find { "Board ${it.id}" == route }?.let {
                webRoute?.let(webHistory::add); webRoute = null; navigate("Boards"); board = it; node = 0
            }
            route in setOf("Home", "Library", "Saved", "Notebook", "Boards", "Search") -> {
                webQuery = null; changeWeb(route)
            }
            Regex("^(?:Edition|Cast|TV contents|All sections|Book notes|Book boards) [0-9]+(?: / [^/]{1,140})?$").matches(route) -> changeWeb(route)
        }
    }

    fun applyPresentation(result: JSONObject) {
        menu = false
        assistant = false
        settings = false
        when (result.optString("action")) {
            "navigate" -> {
                val dest = result.getString("tab")
                if (dest == "Session") fromBrowser(dest, -1) else changeWeb(dest)
            }
            "search" -> { webQuery = result.getString("query"); changeWeb("Search") }
            "open" -> {
                val destination = result.getString("tab")
                val entries = if (destination == "Notebook") notes else books
                entries.firstOrNull { it.id == result.getString("id") }?.let { item ->
                    fromBrowser(if (destination == "Notebook") "Note ${item.id}" else "Edition ${item.id}", -1)
                }
            }
            "back" -> when {
                reading != null -> reading = null
                portrait != null -> portrait = null
                boardSource -> boardSource = false
                webRoute != null -> webBack()
                else -> closePage()
            }
            "step" -> board?.let {
                if (!result.has("guideId") || (result.getString("guideId") == it.id && result.optInt("fromStep") == node && !boardSource))
                    node = result.getInt("step").coerceIn(0, it.nodes.lastIndex)
            }
            "source" -> boardSource = true
            "clearChapter" -> {
                priorChapterBoard = null
                if (board?.kind in setOf("recap", "characters")) closePage()
                boards = boards.filterNot { it.kind in setOf("recap", "characters") }
            }
            "scene" -> {
                val previous = board?.takeIf { it.kind == "recap" }?.let { it to node }
                val incoming = scene(result.getJSONObject("scene"))
                webRoute?.let(webHistory::add); webRoute = null
                navigate(if (incoming.kind in setOf("recap", "characters")) "Session" else "Boards")
                board = incoming
                if (incoming.kind == "characters") priorChapterBoard = previous
            }
        }
        reply = if (result.optJSONObject("scene")?.optString("kind") == "image") "" else result.optString("reply")
        if (result.optString("action") == "navigate" && tab == "Notebook") generation++
    }

    LaunchedEffect(gateway) {
        val server = gateway ?: return@LaunchedEffect
        var after = 0
        var activityVersion = 0
        var first = true
        var acknowledge = false
        while (isActive) {
            if (acknowledge) withFrameNanos { }
            val state = JSONObject().put("after", after).put("tab", tab).put("step", node)
                .put("activityVersion", activityVersion).put("snapshot", first)
                .put("acknowledge", acknowledge)
                .put("entry", active?.id ?: webId.orEmpty()).put("board", board?.id.orEmpty()).put("focused", focus)
            try {
                val update = withContext(Dispatchers.IO) { server.display(state) }
                after = update.getInt("sequence")
                activityVersion = update.optInt("activityVersion")
                imageActivity = update.optJSONObject("activity")?.let {
                    ImageActivity(it.getString("id"), it.getString("stage"), it.getString("title"), it.getString("detail"))
                }
                val result = update.optJSONObject("result")
                result?.let(::applyPresentation)
                acknowledge = result != null
                first = false
            } catch (error: CancellationException) { throw error }
            catch (_: Exception) { delay(3000) }
        }
    }

    LaunchedEffect(gateway, generation) { gateway?.let { refresh(it) } }
    LaunchedEffect(continued?.id, active, tab, searching, connected) {
        if (!useWeb && returnId.isEmpty() && continued != null && active == null && tab == "Library" && !searching && !menu && !settings && !assistant) heroFocus.requestFocus()
    }
    LaunchedEffect(searching, active) { if (searching && active == null && returnId.isEmpty()) searchFocus.requestFocus() }
    LaunchedEffect(tab, active?.id, board?.id, settings, assistant) {
        if (useWeb) return@LaunchedEffect
        when {
            settings -> settingsFocus.requestFocus()
            assistant -> micFocus.requestFocus()
            active != null || board != null -> primaryFocus.requestFocus()
        }
    }

    BackHandler(!useWeb && !menu && reading == null && portrait == null && (searching || settings || assistant || active != null || board != null || query.isNotEmpty() || reply.isNotBlank())) {
        when {
            settings -> { if (webHistory.isNotEmpty()) webBack() else settings = false }
            assistant -> { if (webHistory.isNotEmpty()) webBack() else assistant = false }
            reply.isNotBlank() -> reply = ""
            boardSource -> boardSource = false
            active != null || board != null -> backFromNative()
            searching -> { searching = false; query = "" }
            else -> query = ""
        }
    }

    androidx.compose.runtime.CompositionLocalProvider(FocusedLabel provides { focus = it }, LocalBringIntoViewSpec provides shelfScroll) {
        Box(Modifier.fillMaxSize().background(ink)) {
        Column(Modifier.fillMaxSize()) {
            Column(Modifier.fillMaxWidth().weight(1f)) {
                val visibleActivity = imageActivity?.takeUnless { it.id == hiddenImageActivity }
                AnimatedVisibility(visibleActivity != null, enter = fadeIn(tween(180)) + expandVertically(tween(220)),
                    exit = fadeOut(tween(120)) + shrinkVertically(tween(180))) {
                    if (visibleActivity != null) {
                        ImageProgress(visibleActivity) { hiddenImageActivity = visibleActivity.id }
                    }
                }
                if (useWeb) {
                    val currentEdition = edition
                    val webState = remember(webRoute, webQuery, books, continued?.id, currentEdition, notes, boards, reading) {
                        browseState(webRoute!!, webQuery, books, continued?.id, currentEdition,
                            currentEdition?.let { savedTvIndex(it, prefs) }, currentEdition?.let { readingSpeed(it, prefs) }, notes, boards)
                    }
                    Box(Modifier.weight(1f).fillMaxWidth()) {
                        key(gateway) { BrowseWeb(gateway!!, webState, reading == null && !menu,
                            ::fromBrowser, { focus = it }, {}) }
                    }
                } else {
                val home = tab == "Library" && active == null && board == null && !assistant && !settings && !searching && query.isBlank()
                val editionPage = tab == "Library" && active != null && board == null && !settings && !assistant
                val collection = tab in setOf("Boards", "Notebook") && board == null && active == null && !settings && !assistant
                val edgeToEdge = home || editionPage || collection
                val scrollState = androidx.compose.runtime.key(tab, active?.id, board?.id, settings, assistant, searching) { rememberScrollState() }
                Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(scrollState)
                    .padding(horizontal = if (edgeToEdge) 0.dp else 34.dp)
                    .padding(top = if (edgeToEdge) 0.dp else 65.dp, bottom = 26.dp)) {
                when {
                    settings -> Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                        Heading("Connect your library", "Use the same Wordperch gateway as your phone and glasses.")
                        Edit("Gateway address", address, { address = it }, Modifier.focusRequester(settingsFocus))
                        Edit("Access key, if configured", token, { token = it }, secret = true)
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            Action("Connect", selected = true) {
                                runCatching { Gateway(address, token) }
                                    .onSuccess { server ->
                                        connected = false
                                        gateway = server
                                        rememberAddress(address)
                                        settings = false
                                    }
                                    .onFailure { dataError = it.message ?: "Check the gateway URL." }
                            }
                            Action("Cancel") { settings = false }
                        }
                        if (dataError.isNotBlank()) Label(dataError, 16, brass)
                    }
                    assistant -> Column(verticalArrangement = Arrangement.spacedBy(15.dp)) {
                        Heading("Control from your glasses", "Open Wordperch on your Even G2 and talk to Jeff there.")
                        Label("“Show my notebook on the TV.”", 23, cream)
                        Label("“On the TV, walk me through what I just read.”", 23, cream)
                        Label("“On the TV, go to the next step.”", 23, cream)
                        Action("Back", modifier = Modifier.focusRequester(micFocus)) { if (webHistory.isNotEmpty()) webBack() else assistant = false }
                    }
                    board != null -> {
                        val shown = board!!
                        BoardView(shown, node, gateway, primaryFocus, select = { node = it; boardSource = false },
                            showingSource = boardSource, toggleSource = { boardSource = !boardSource },
                            pause = { scope.launch { withContext(Dispatchers.IO) { runCatching { gateway?.pauseGuide(shown.id) } } } },
                            close = ::backFromNative, saving = saving,
                            saved = shown.id in justSaved || boards.any { it.id == shown.id }, onSave = {
                                gateway?.let { server ->
                                    scope.launch {
                                        saving = true
                                        try {
                                            withContext(Dispatchers.IO) { server.save(shown) }
                                            justSaved = justSaved + shown.id
                                            boards = withContext(Dispatchers.IO) { server.boards() }
                                        } catch (error: CancellationException) { throw error }
                                        catch (error: Exception) { reply = error.message ?: "Could not save this board." }
                                        finally { saving = false }
                                    }
                                }
                            })
                    }
                    active != null -> {
                        val item = active!!
                        val isNote = tab == "Notebook"
                        if (!isNote) {
                            EditionDetail(item, edition, primaryFocus, gateway, { section, atBookmark ->
                                reading = section; resumeWord = atBookmark
                            }, { portrait = it }, notes.filter { it.edition.isNotBlank() && it.edition == edition?.edition },
                            { note -> navigate("Notebook"); returnBook = item; active = note }, ::closePage)
                            val safeBoards = boards.filter { it.sourceEdition == edition?.edition && !it.libraryOffsets && it.cutoff in 1..(edition?.position?.optInt("textOffset") ?: 0) }
                            if (safeBoards.isNotEmpty()) {
                                Label("Chapter boards", 24, heavy = true, modifier = Modifier.padding(start = 34.dp))
                                LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp), contentPadding = PaddingValues(6.dp)) {
                                    item { Spacer(Modifier.width(20.dp)) }
                                    items(safeBoards, key = { it.id }) { scene ->
                                        BoardPoster(scene, gateway, Modifier) { returnBook = item; board = scene; active = null; node = 0 }
                                    }
                                }
                            }
                            if (editionError) Action("Retry book details") { retryEdition++ }
                        } else {
                            var page by remember(item.id) { mutableIntStateOf(0) }
                            var showingSource by remember(item.id) { mutableStateOf(false) }
                            val body = if (showingSource) item.quote else item.noteBody.ifBlank { "This recording has no transcript. The source passage is saved with the note." }
                            val pages = remember(body) { pageText(body, 430) }
                            Label("NOTEBOOK", 12, green, tracked = true)
                            Spacer(Modifier.height(5.dp))
                            Heading(item.noteTitle, listOf(item.title, item.detail).filter(String::isNotBlank).joinToString("   ·   "))
                            Spacer(Modifier.height(18.dp))
                            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(panel).padding(24.dp),
                                    verticalArrangement = Arrangement.spacedBy(12.dp)) {
                                    Label(if (showingSource) "SOURCE PASSAGE" else "READING NOTE", 12, green, tracked = true)
                                    Label(pages[page.coerceAtMost(pages.lastIndex)], 23, cream, lineSp = 33)
                            }
                            Spacer(Modifier.height(18.dp))
                            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                Action("Back", modifier = Modifier.focusRequester(primaryFocus), onClick = ::backFromNative)
                                if (item.quote.isNotBlank()) {
                                    Action(if (showingSource) "Show note" else "View source", selected = true) {
                                        showingSource = !showingSource
                                        page = 0
                                    }
                                }
                                if (pages.size > 1) {
                                    if (page > 0) Action("Previous page") { page-- }
                                    if (page < pages.lastIndex) Action("Next page") { page++ }
                                    Label("${page + 1} / ${pages.size}", 15, muted, modifier = Modifier.align(Alignment.CenterVertically))
                                }
                            }
                        }
                    }
                    tab == "Library" -> {
                        val matches = books.filter { query.isEmpty() || it.title.contains(query, true) || it.detail.contains(query, true) }
                        if (home) {
                            continued?.let { book ->
                                BookBillboard(book, edition, resume?.takeIf { it.id == book.id }, gateway, heroFocus,
                                    resumeReading = { reading = it; resumeWord = true },
                                    open = { returnId = ""; active = book })
                            }
                            Column(Modifier.padding(horizontal = 34.dp)) {
                                Label("Your library", 24, heavy = true)
                                CoverShelf(matches, gateway, menuFocus, returnId.takeIf { returnShelf == "library" }.orEmpty(), { returnId = "" }) { returnId = it.id; returnShelf = "library"; active = it }
                                val subjects = books.flatMap { it.genres }.groupingBy { it.lowercase() }.eachCount()
                                    .filterValues { it in 2 until books.size }.toList().sortedByDescending { it.second }.take(4)
                                for ((genre, _) in subjects) {
                                    val shelf = books.filter { b -> b.genres.any { it.equals(genre, true) } }
                                    Label(genre.replaceFirstChar { it.titlecase() }, 24, heavy = true)
                                    CoverShelf(shelf, gateway, menuFocus, returnId.takeIf { returnShelf == genre }.orEmpty(), { returnId = "" }) {
                                        returnId = it.id; returnShelf = genre; active = it
                                    }
                                }
                            }
                        } else {
                            Heading("Search", "")
                            Action(query.ifBlank { "Search by title or author" }, Modifier.focusRequester(searchFocus)) {
                                menu = false
                                searchEditor = true
                            }
                            Spacer(Modifier.height(15.dp))
                            Label(if (query.isBlank()) "All books" else "${matches.size} ${if (matches.size == 1) "match" else "matches"}", 20, heavy = true)
                            CoverShelf(matches, gateway, menuFocus, returnId.takeIf { returnShelf == "search" }.orEmpty(), { returnId = "" }, resultFocus) { returnId = it.id; returnShelf = "search"; active = it }
                            if (matches.isEmpty()) Label("Try another title or author.", 17, pale)
                        }
                    }
                    tab == "Session" -> {
                        Heading("Session", "Finish a chapter, then choose Chapter recap on TV in Wordperch.")
                        Spacer(Modifier.height(14.dp))
                        Action("How to use Jeff") { assistant = true }
                    }
                    tab == "Notebook" -> {
                        val recent = remember(notes, noteSection) {
                            if (noteSection == "Overview") notes.filter { it.noteBody.isNotEmpty() }.maxByOrNull { it.created } else null
                        }
                        if (recent != null) {
                            val source = books.firstOrNull { it.title.equals(recent.title, true) && it.cover }
                            CollectionFeature("Notebook", recent.noteTitle, listOf(recent.title, recent.detail).filter(String::isNotBlank).joinToString("   ·   "),
                                "Open note", source?.let { "/covers/${it.id}" }.orEmpty(), gateway, cover = true) { active = recent }
                        }
                        Column(Modifier.padding(horizontal = 34.dp).padding(top = if (recent == null) 62.dp else 12.dp)) {
                        if (recent == null) Heading("Notebook", "")
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            listOf("Overview", "Books", "Ideas", "Review", "Search").forEachIndexed { index, section ->
                                Action(section, selected = noteSection == section,
                                    modifier = if (index == 0) Modifier.focusRequester(primaryFocus) else Modifier) {
                                    noteSection = section
                                    noteEdition = ""
                                    noteIdea = ""
                                }
                            }
                        }
                        Spacer(Modifier.height(14.dp))
                        val visibleNotes = when (noteSection) {
                            "Review" -> notes.filter { it.question }
                            "Books" -> notes.filter { (it.edition.ifBlank { it.title }) == noteEdition }
                            "Ideas" -> notes.filter { noteIdea in it.ideas }
                            "Search" -> if (noteQuery.isBlank()) emptyList() else notes.filter { entry ->
                                listOf(entry.title, entry.detail, entry.headline, entry.body, entry.quote).any { it.contains(noteQuery.trim(), ignoreCase = true) }
                            }
                            else -> notes
                        }
                        val notebookBooks = notes.groupBy { it.edition.ifBlank { it.title } }
                        if (noteSection == "Books" && notebookBooks.isNotEmpty()) {
                            LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                items(notebookBooks.keys.toList()) { edition ->
                                    Action(notebookBooks.getValue(edition).first().title, selected = noteEdition == edition) { noteEdition = edition }
                                }
                            }
                        }
                        if (noteSection == "Ideas") {
                            val ideas = notes.flatMap { it.ideas }.distinct().sorted()
                            if (ideas.isEmpty()) Label("Saved ideas will appear here.", 17, pale)
                            LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                items(ideas) { topic -> Action(topic, selected = topic == noteIdea) { noteIdea = topic } }
                            }
                        }
                        if (noteSection == "Search") {
                            Edit("Search notes", noteQuery, { noteQuery = it }, Modifier.fillMaxWidth(.65f))
                            if (noteQuery.isNotBlank() && visibleNotes.isEmpty()) Label("No matching notes.", 17, pale)
                        }
                        if (notes.isEmpty()) {
                            Label("No synced notes yet.", 18, pale)
                            Action("Ask Jeff") { assistant = true }
                        } else if (noteSection == "Review" && visibleNotes.isEmpty()) {
                            Label("No open questions.", 18, pale)
                        }
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            visibleNotes.filterNot { it.id == recent?.id }.forEach { item ->
                                val target = Modifier.fillMaxWidth().focusProperties { left = menuFocus }
                                val name = item.noteTitle
                                Target(name, target, action = { active = item }) {
                                    Column(Modifier.padding(horizontal = 14.dp, vertical = 10.dp)) {
                                        Label(name, 18, heavy = true, lines = 2)
                                        Label("${item.title} · ${item.detail}", 12, green, lines = 1)
                                        if (item.quote.isNotBlank()) Label("“${item.quote}”", 14, pale, lines = 2)
                                    }
                                }
                            }
                        }
                    }
                    }
                    else -> {
                        val featured = boards.firstOrNull { it.kind == "image" && it.image.isNotEmpty() }
                        if (featured != null) {
                            CollectionFeature("Boards", featured.title, "Illustration", "View illustration", featured.image, gateway) {
                                board = featured; node = 0
                            }
                        }
                        Column(Modifier.padding(horizontal = 34.dp).padding(top = if (featured == null) 65.dp else 10.dp)) {
                            if (featured == null) Heading("Boards", "")
                            if (boards.isEmpty()) Action("Ask Jeff to build a board", modifier = Modifier.focusRequester(primaryFocus)) { assistant = true }
                            val shelves = listOf("Illustrations" to setOf("image"), "Chapter recaps" to setOf("recap"),
                                "Relationships" to setOf("characters", "tree"), "Guides" to setOf("guide"))
                            for ((label, kinds) in shelves) {
                                val items = boards.filter { it.kind in kinds }
                                if (items.isEmpty()) continue
                                Label(label, 23, heavy = true)
                                LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp), contentPadding = PaddingValues(vertical = 8.dp, horizontal = 4.dp)) {
                                    items(items, key = { it.id }) { item ->
                                        val first = if (item == items.first()) Modifier.focusProperties { left = menuFocus } else Modifier
                                        BoardPoster(item, gateway, first) { board = item; node = 0 }
                                    }
                                }
                            }
                        }
                    }
                }

                }
                }
                val status = when {
                    loading -> "Syncing with Wordperch…"
                    dataError.isNotBlank() -> dataError
                    connected && testConnection -> "Connected to local test gateway"
                    connected -> "Connected to Wordperch"
                    else -> "Preview · sample data"
                }
                AnimatedVisibility(!assistant && reply.isNotBlank(), enter = fadeIn(), exit = fadeOut()) {
                    Row(Modifier.fillMaxWidth().clip(round).background(lifted).padding(horizontal = 16.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(15.dp)) {
                        Label("JEFF", 13, green, tracked = true)
                        Label(reply, 16, cream, modifier = Modifier.weight(1f), lines = 2)
                        Action("Dismiss") { reply = "" }
                    }
                }
                if (!useWeb) Spacer(Modifier.height(8.dp))
                if (loading || dataError.isNotBlank() || !connected) Label(status, 12, if (dataError.isBlank()) muted else brass, lines = 1, modifier = Modifier.padding(horizontal = 34.dp))
            }
        }
        if (!useWeb) Box(Modifier.align(Alignment.TopStart).padding(start = 32.dp, top = 14.dp)) {
            Action("‹   " + if (settings) "Settings" else if (assistant) "Glasses" else if (searching) "Search" else tab,
                Modifier.focusRequester(menuFocus)) { menu = true }
        }
        BackHandler(!useWeb && !menu && !assistant && !settings && active == null && board == null && reading == null && portrait == null && !searching && reply.isBlank() && query.isBlank()) { menu = true }
        if (menu) TvNavigation(if (searching) "Search" else if (settings) "Settings" else if (assistant) "Glasses" else tab, { menu = false }) { destination ->
            menu = false
            settings = false
            assistant = false
            reply = ""
            when (destination) {
                "Settings" -> settings = true
                "Glasses" -> assistant = true
                "Search" -> { navigate("Library"); searching = true; searchEditor = true }
                else -> { if (destination in setOf("Library","Notebook","Boards") && connected) changeWeb(destination) else navigate(destination); if (destination != "Library" && gateway != null) generation++ }
            }
        }
        if (searchEditor) {
            val editor = remember { FocusRequester() }
            val keyboard = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
            fun finishSearch() {
                keyboard?.hide()
                searchEditor = false
                scope.launch {
                    withFrameNanos { }
                    val hasMatches = books.any { query.isBlank() || it.title.contains(query, true) || it.detail.contains(query, true) }
                    if (hasMatches) resultFocus.requestFocus() else searchFocus.requestFocus()
                }
            }
            Dialog(onDismissRequest = { finishSearch() }) {
                Column(Modifier.fillMaxWidth().clip(round).background(panel).padding(22.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Edit("Title or author", query, { query = it }, Modifier.focusRequester(editor), submit = ::finishSearch)
                    Action("Show results", onClick = ::finishSearch)
                }
                LaunchedEffect(Unit) { editor.requestFocus() }
            }
        }
        portrait?.let { p -> CastPortrait(p, gateway) { portrait = null } }
        reading?.let { section ->
            val shown = readerEdition ?: edition
            val server = gateway
            if (shown != null && server != null) key(shown.edition, section.start) {
                WordReader(shown, section, server, resumeWord,
                    sendBookmark = { scope.launch { flushBookmarks(server) } },
                    nextChapter = { reading = it; resumeWord = false }, close = { reading = null; retryEdition++ })
            }
        }
        }
    }
}

@Composable
private fun Heading(title: String, subtitle: String) {
    Label(title, 32, heavy = true, lines = 2)
    Spacer(Modifier.height(5.dp))
    Label(subtitle, 17, pale, lines = 2)
}

@Composable
private fun ImageProgress(activity: ImageActivity, dismiss: () -> Unit) {
    val failed = activity.stage == "failed"
    val accent = if (failed) brass else green
    val status = when (activity.stage) {
        "preparing" -> "Preparing your illustration"
        "generating" -> "Creating your illustration"
        else -> "Illustration could not be created"
    }
    val frame = RoundedCornerShape(14.dp)
    Box(Modifier.fillMaxWidth().padding(bottom = 15.dp).clip(frame)
        .background(Brush.horizontalGradient(listOf(if (failed) Color(0xff322a20) else Color(0xff20332d), panel)))
        .border(1.dp, accent.copy(alpha = .22f), frame)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 13.dp),
            horizontalArrangement = Arrangement.spacedBy(18.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
                verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Label("JEFF  /  ILLUSTRATION", 10, accent, tracked = true, lines = 1)
                Label(status, 21, heavy = true, lines = 1)
                Label(if (activity.stage == "generating") activity.title else activity.detail, 15, pale, lines = 2)
            }
            Action(if (failed) "Dismiss" else "Hide", onClick = dismiss)
        }
        if (!failed) {
            val motion = rememberInfiniteTransition(label = "Illustration progress")
            val position by motion.animateFloat(-.3f, 1f,
                infiniteRepeatable(tween(1800), RepeatMode.Restart), label = "Progress travel")
            Canvas(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(2.dp)) {
                val start = size.width * position
                val end = start + size.width * .3f
                drawLine(Brush.horizontalGradient(listOf(Color.Transparent, accent, Color.Transparent), start, end),
                    Offset(start, size.height / 2), Offset(end, size.height / 2), size.height)
            }
        }
    }
}

@Composable
private fun CoverShelf(entries: List<Entry>, gateway: Gateway?, railFocus: FocusRequester, returnId: String,
                       restored: () -> Unit, first: FocusRequester? = null, select: (Entry) -> Unit) {
    val state = androidx.compose.foundation.lazy.rememberLazyListState()
    val restore = remember { FocusRequester() }
    LaunchedEffect(returnId) {
        val index = entries.indexOfFirst { it.id == returnId }
        if (index >= 0) {
            state.scrollToItem(index)
            snapshotFlow { state.layoutInfo.visibleItemsInfo.any { it.key == returnId } }.first { it }
            restore.requestFocus()
            restored()
        }
    }
    LazyRow(state = state, horizontalArrangement = Arrangement.spacedBy(13.dp), contentPadding = PaddingValues(horizontal = 4.dp, vertical = 6.dp)) {
        items(entries, key = { it.id }) { item ->
            val target = Modifier.width(131.dp).height(224.dp)
                .then(if (first != null && item == entries.first()) Modifier.focusRequester(first) else Modifier)
                .then(if (item.id == returnId) Modifier.focusRequester(restore) else Modifier)
            Target(item.title, if (item == entries.first()) target.focusProperties { left = railFocus } else target, transparent = true,
                action = { select(item) }) {
                Column(Modifier.fillMaxSize().padding(5.dp)) {
                    val cover = Modifier.fillMaxWidth().height(162.dp)
                    if (item.cover) {
                        Picture(gateway, "/covers/${item.id}", cover)
                    } else {
                        val colors = listOf(Color(0xff37514a), Color(0xff3d4058), Color(0xff5c4a39), Color(0xff425365))
                        val color = colors[Math.floorMod(item.title.hashCode(), colors.size)]
                        Box(cover.clip(round).background(Brush.verticalGradient(listOf(color, ink))).padding(11.dp),
                            contentAlignment = Alignment.Center) {
                            Text(item.title, color = cream, fontSize = 16.sp, fontFamily = FontFamily.Serif,
                                textAlign = TextAlign.Center, maxLines = 3, overflow = TextOverflow.Ellipsis)
                        }
                    }
                    Spacer(Modifier.height(4.dp))
                    Label(item.title, 13, heavy = true, lines = 2, lineSp = 15)
                    Label(item.detail, 11, muted, lines = 1, lineSp = 13)
                }
            }
        }
    }
}

@Composable
private fun Tile(type: String, title: String, subtitle: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Target(title, modifier.width(220.dp).height(102.dp), action = onClick) {
        Column(Modifier.fillMaxSize().padding(11.dp)) {
            Label(type.uppercase(), 10, green, tracked = true, lines = 1)
            Spacer(Modifier.height(4.dp))
            Label(title, 18, heavy = true, lines = 2)
            Label(subtitle, 12, pale, lines = 1)
        }
    }
}

@Composable
private fun BoardView(scene: Scene, node: Int, gateway: Gateway?, requestFocus: FocusRequester, select: (Int) -> Unit,
                      close: () -> Unit, saving: Boolean, saved: Boolean, showingSource: Boolean,
                      toggleSource: () -> Unit, pause: () -> Unit, onSave: () -> Unit) {
    if (scene.kind == "image") {
        Label("ILLUSTRATION", 12, green, tracked = true)
        Spacer(Modifier.height(5.dp))
        Label(scene.title, 32, heavy = true, lines = 2)
        if (scene.subtitle.isNotBlank()) Label(scene.subtitle, 13, muted, lines = 2)
    } else {
        Heading(scene.title, scene.subtitle)
    }
    Spacer(Modifier.height(12.dp))
    val current = scene.nodes.getOrNull(node)
    when (scene.kind) {
        "tree", "characters" -> Tree(scene.nodes, node, select)
        "image" -> Picture(gateway, scene.image, Modifier.fillMaxWidth().height(276.dp), description = scene.title)
        else -> Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(4.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            scene.nodes.forEachIndexed { index, step ->
                Action("${index + 1}  ${step.title}", selected = index == node) { select(index) }
            }
        }
    }
    Spacer(Modifier.height(8.dp))
    if (current != null && scene.kind != "image") {
        if (current.relationship.isNotBlank()) {
            val parent = scene.nodes.firstOrNull { it.id == current.parent }
            Label(listOfNotNull(current.relationship.replaceFirstChar { it.uppercase() }, parent?.title).joinToString(" · "), 17, cream)
        }
        if (showingSource && current.quote.isNotBlank()) Label("“${current.quote}”", 19, cream, lines = 7)
        else Label(current.body, 19, pale, lines = 5)
    }
    Spacer(Modifier.height(10.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Action("Back", modifier = Modifier.focusRequester(requestFocus), onClick = close)
        if (current?.quote?.isNotBlank() == true) Action(if (showingSource) "Back to explanation" else "View passage") {
            pause()
            toggleSource()
        }
        if (scene.kind == "recap") Action("Pause Jeff", onClick = pause)
        if (scene.kind in setOf("guide", "recap") && node > 0) Action("Previous") { select(node - 1) }
        if (scene.kind in setOf("guide", "recap") && node < scene.nodes.lastIndex) Action("Next") { select(node + 1) }
        if (gateway != null && !scene.id.startsWith("sample:")) {
            when {
                saved -> Label("Saved to Boards", 15, green, modifier = Modifier.align(Alignment.CenterVertically))
                else -> Action(if (saving) "Saving…" else "Save board", selected = true) { if (!saving) onSave() }
            }
        }
    }
}

@Composable
private fun Tree(nodes: List<Node>, selected: Int, select: (Int) -> Unit) {
    val depth = remember(nodes) {
        val lookup = nodes.associateBy { it.id }
        nodes.associate { entry ->
            entry.id to generateSequence(entry) { lookup[it.parent] }.take(4).count().minus(1)
        }
    }
    val rows = nodes.groupBy { depth[it.id] ?: 0 }.toSortedMap().values.toList()
    val stepX = 155.dp
    val stepY = 45.dp
    val width = stepX * (rows.maxOfOrNull { it.size } ?: 1)
    Box(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(4.dp)) {
        Box(Modifier.width(width).height(stepY * rows.size)) {
            Canvas(Modifier.matchParentSize()) {
                val positions = rows.flatMapIndexed { y, row ->
                    row.mapIndexed { x, entry -> entry.id to Offset((x + .5f) * stepX.toPx(), (y + .45f) * stepY.toPx()) }
                }.toMap()
                nodes.forEach { entry ->
                    val start = positions[entry.parent]
                    val end = positions[entry.id]
                    if (start != null && end != null) {
                        val bend = (start.y + end.y) / 2
                        drawLine(muted, start, Offset(start.x, bend), 2f)
                        drawLine(muted, Offset(start.x, bend), Offset(end.x, bend), 2f)
                        drawLine(muted, Offset(end.x, bend), end, 2f)
                    }
                }
            }
            Column {
                rows.forEach { row ->
                    Row(Modifier.height(stepY), verticalAlignment = Alignment.Top) {
                        row.forEach { entry ->
                            Box(Modifier.width(stepX), contentAlignment = Alignment.TopCenter) {
                                val nodeIndex = nodes.indexOf(entry)
                                val name = if (entry.relationship.isBlank()) entry.title else "${entry.title} · ${entry.relationship}"
                                Action(name, modifier = Modifier.width(145.dp), selected = nodeIndex == selected) { select(nodeIndex) }
                            }
                        }
                    }
                }
            }
        }
    }
}

private fun pageText(content: String, pageLength: Int): List<String> {
    if (content.isBlank()) return listOf("Ask Jeff about this title or open a note from the Notebook.")
    val pages = mutableListOf<String>()
    var remaining = content.trim()
    while (remaining.length > pageLength) {
        val split = remaining.lastIndexOfAny(charArrayOf(' ', '\n'), pageLength).takeIf { it > 0 } ?: pageLength
        pages += remaining.take(split).trim()
        remaining = remaining.drop(split).trimStart()
    }
    if (remaining.isNotBlank()) pages += remaining
    return pages
}

@Composable
private fun Picture(gateway: Gateway?, path: String, modifier: Modifier, description: String? = null, crop: Boolean = false) {
    var bitmap by remember(gateway, path) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(gateway, path) {
        if (gateway != null && path.isNotBlank()) {
            try { bitmap = withContext(Dispatchers.IO) { gateway.picture(path) } }
            catch (error: CancellationException) { throw error }
            catch (_: Exception) { bitmap = null }
        }
    }
    val artwork = bitmap
    Box(modifier.clip(RoundedCornerShape(if (description == null) 7.dp else 14.dp))
        .background(if (description == null) panel else Color(0xff0b0d10)), contentAlignment = Alignment.Center) {
        AnimatedVisibility(artwork != null, enter = fadeIn(tween(220))) {
            if (artwork != null) Image(artwork, description, Modifier.fillMaxSize(), contentScale = if (crop) ContentScale.Crop else ContentScale.Fit)
        }
    }
}

@Composable
private fun Edit(label: String, value: String, setValue: (String) -> Unit, modifier: Modifier = Modifier, secret: Boolean = false, submit: (() -> Unit)? = null) {
    Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
        Label(label, 14, pale)
        var focused by remember { mutableStateOf(false) }
        val keyboard = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
        BasicTextField(value, setValue, singleLine = true,
            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(imeAction = if (submit != null) androidx.compose.ui.text.input.ImeAction.Search else androidx.compose.ui.text.input.ImeAction.Done),
            keyboardActions = androidx.compose.foundation.text.KeyboardActions(onSearch = { submit?.invoke() }, onDone = { keyboard?.hide() }),
            textStyle = TextStyle(color = cream, fontSize = 17.sp),
            visualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None,
            cursorBrush = SolidColor(green),
            modifier = modifier.width(470.dp).onFocusChanged { focused = it.hasFocus }
                .clip(round).background(panel).border(2.dp, if (focused) green else Color.Transparent, round).padding(13.dp))
    }
}

private val OnBright = staticCompositionLocalOf { false }
private val FocusedLabel = staticCompositionLocalOf<(String) -> Unit> { {} }

@Composable
private fun Action(label: String, modifier: Modifier = Modifier, selected: Boolean = false, onClick: () -> Unit) {
    Target(label, modifier, selected, onClick) {
        Label(label, 15, cream, lines = 1, modifier = Modifier.padding(horizontal = 13.dp, vertical = 9.dp))
    }
}

@Composable
private fun Target(label: String, modifier: Modifier, selected: Boolean = false, action: () -> Unit, transparent: Boolean = false, content: @Composable () -> Unit) {
    var focused by remember { mutableStateOf(false) }
    val onFocus = FocusedLabel.current
    val scale by animateFloatAsState(if (focused) 1.035f else 1f, tween(110), label = "D-pad focus")
    Box(modifier.onFocusChanged { focused = it.isFocused; if (it.isFocused) onFocus(label) }
        .graphicsLayer { scaleX = scale; scaleY = scale }.clip(round)
        .background(if (focused) cream else if (selected) lifted else if (transparent) Color.Transparent else panel)
        .border(if (focused) 2.dp else 1.dp, if (focused) green else Color.Transparent, round)
        .clickable(role = Role.Button, onClick = action), contentAlignment = Alignment.CenterStart) {
        CompositionLocalProvider(OnBright provides focused) { content() }
    }
}

@Composable
private fun Label(text: String, size: Int, color: Color = cream, heavy: Boolean = false, tracked: Boolean = false,
                  lines: Int = Int.MAX_VALUE, modifier: Modifier = Modifier, lineSp: Int = size + 5) {
    Text(text, modifier = modifier, color = if (OnBright.current) ink else color, fontSize = size.sp, maxLines = lines, overflow = TextOverflow.Ellipsis,
        letterSpacing = if (tracked) 1.7.sp else 0.sp,
        lineHeight = lineSp.sp, fontFamily = FontFamily.SansSerif,
        fontWeight = if (heavy) FontWeight.SemiBold else if (tracked) FontWeight.Medium else FontWeight.Normal)
}

@Composable
private fun TvNavigation(selected: String, close: () -> Unit, choose: (String) -> Unit) {
    val entry = remember { FocusRequester() }
    Dialog(onDismissRequest = close, properties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false)) {
        val window = (androidx.compose.ui.platform.LocalView.current.parent as? androidx.compose.ui.window.DialogWindowProvider)?.window
        SideEffect { window?.setDimAmount(.25f) }
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.CenterStart) {
            Column(Modifier.padding(start = 20.dp).width(212.dp).clip(RoundedCornerShape(22.dp))
                .background(Color(0xf026282b)).padding(13.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                Label("Wordperch", 22, heavy = true, modifier = Modifier.padding(start = 9.dp, bottom = 8.dp))
                (listOf("Search") + tabs + listOf("Glasses", "Settings")).forEach { name ->
                    var focused by remember { mutableStateOf(false) }
                    val modifier = if (name == selected) Modifier.focusRequester(entry) else Modifier
                    Box(modifier.fillMaxWidth().onFocusChanged { focused = it.isFocused }
                        .clip(RoundedCornerShape(12.dp)).background(if (focused) cream else if (name == selected) lifted else Color.Transparent)
                        .clickable(role = Role.Button) { choose(name) }.padding(horizontal = 15.dp, vertical = 8.dp)) {
                        Label(name, 17, if (focused) ink else cream, heavy = focused || name == selected)
                    }
                }
            }
        }
        LaunchedEffect(Unit) { entry.requestFocus() }
    }
}

@Composable
private fun CollectionFeature(section: String, title: String, detail: String, button: String, image: String,
                              gateway: Gateway?, cover: Boolean = false, open: () -> Unit) {
    Box(Modifier.fillMaxWidth().height(if (cover) 250.dp else 300.dp).background(ink)) {
        if (image.isNotEmpty()) Picture(gateway, image, Modifier.align(Alignment.CenterEnd).fillMaxHeight()
            .fillMaxWidth(if (cover) .48f else 1f), crop = true)
        Box(Modifier.matchParentSize().background(Brush.horizontalGradient(
            0f to ink, .28f to ink, .55f to Color(0xe0101113), 1f to Color.Transparent)))
        Box(Modifier.matchParentSize().background(Brush.verticalGradient(0f to Color.Transparent, .65f to Color.Transparent, 1f to ink)))
        Column(Modifier.align(Alignment.BottomStart).fillMaxWidth(.65f).padding(start = 34.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(7.dp)) {
            Label(section.uppercase(), 12, brass, tracked = true)
            Text(title, color = cream, fontSize = (if (cover) 34 else 45).sp, lineHeight = (if (cover) 38 else 50).sp,
                fontWeight = if (cover) FontWeight.Normal else FontWeight.SemiBold, fontFamily = if (cover) FontFamily.Serif else FontFamily.SansSerif,
                maxLines = 2, overflow = TextOverflow.Ellipsis)
            Label(detail, 15, pale, lines = 1)
            Action(button, onClick = open)
        }
    }
}

@Composable
private fun BookBillboard(book: Entry, edition: TvEdition?, bookmark: Resume?, gateway: Gateway?, focus: FocusRequester,
                          resumeReading: (TvSection) -> Unit, open: () -> Unit) {
    val local = androidx.compose.ui.platform.LocalContext.current.getSharedPreferences("tv-reading", 0)
    val saved = edition?.let { savedTvIndex(it, local) }
    val chapter = edition?.sections?.find { saved != null && saved in it.start until it.end } ?: edition?.currentSection
    Box(Modifier.fillMaxWidth().height(345.dp).background(Color(0xff17242a))) {
        if (!edition?.hero.isNullOrBlank()) Picture(gateway, edition!!.hero, Modifier.fillMaxSize(), crop = true)
        else if (book.cover) Picture(gateway, "/covers/${book.id}", Modifier.align(Alignment.CenterEnd)
            .fillMaxHeight().fillMaxWidth(.47f))
        Box(Modifier.matchParentSize().background(Brush.horizontalGradient(listOf(Color(0xff101316),Color(0xaa101316),Color.Transparent))))
        Box(Modifier.matchParentSize().background(Brush.verticalGradient(0f to Color.Transparent,.72f to Color.Transparent,1f to ink)))
        Column(Modifier.align(Alignment.BottomStart).fillMaxWidth(.62f).padding(start = 34.dp, bottom = 20.dp),
            verticalArrangement = Arrangement.spacedBy(7.dp)) {
            Label(book.detail.uppercase(), 12, cream, tracked = true, lines = 1)
            val short = book.title.length <= 9
            Text(if (short) book.title.uppercase() else book.title, color = cream, fontFamily = FontFamily.Serif,
                fontSize = (if (short) 62 else 37).sp, lineHeight = (if (short) 68 else 41).sp,
                letterSpacing = (if (short) 5 else 0).sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (bookmark != null || saved != null) {
                val percent = if (saved != null) saved * 100 / edition.count else ((bookmark?.fraction ?: 0f) * 100).toInt()
                Label("${chapter?.label ?: bookmark?.description.orEmpty()}   ·   $percent% read", 14, pale)
            }
            if (!chapter?.teaser.isNullOrBlank()) Label(chapter!!.teaser, 16, cream, lines = 2)
            Row(horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                Action(if (chapter == null) "Book details" else if (bookmark != null || saved != null) "Resume reading" else "Read on TV",
                    Modifier.focusRequester(focus), selected = true) { if (chapter != null) resumeReading(chapter) else open() }
                if (chapter != null) Action("Book details", onClick = open)
            }
        }
    }
}

@Composable
private fun EditionDetail(book: Entry, edition: TvEdition?, focus: FocusRequester, gateway: Gateway?,
                          read: (TvSection, Boolean) -> Unit, portrait: (TvPerson) -> Unit, notes: List<Entry>,
                          openNote: (Entry) -> Unit, close: () -> Unit) {
    LaunchedEffect(edition?.edition) { if (edition != null) focus.requestFocus() }
    val local = androidx.compose.ui.platform.LocalContext.current.getSharedPreferences("tv-reading", 0)
    val saved = edition?.let { savedTvIndex(it, local) }
    val current = edition?.sections?.find { saved != null && saved in it.start until it.end } ?: edition?.currentSection
    var part by remember(edition?.edition) { mutableStateOf(current?.part.orEmpty()) }
    var full by remember(book.id) { mutableStateOf(false) }
    Box(Modifier.fillMaxWidth().height(260.dp).background(ink)) {
        if (!edition?.hero.isNullOrBlank()) Picture(gateway, edition!!.hero, Modifier.fillMaxSize(), crop = true)
        else if (book.cover) Picture(gateway, "/covers/${book.id}", Modifier.align(Alignment.CenterEnd).fillMaxHeight().fillMaxWidth(.45f))
        Box(Modifier.matchParentSize().background(Brush.horizontalGradient(listOf(ink, Color(0xcf101113), Color.Transparent))))
        Box(Modifier.matchParentSize().background(Brush.verticalGradient(0f to Color.Transparent, .76f to Color.Transparent, 1f to ink)))
        Column(Modifier.align(Alignment.BottomStart).fillMaxWidth(.63f).padding(start = 34.dp, bottom = 17.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Label(book.detail, 15, pale)
            Label(book.title, 39, heavy = true, lines = 2)
            if (current != null) Label(listOf(current.label, current.teaser).filter(String::isNotBlank).joinToString("   ·   "), 16, pale, lines = 2)
            Row(horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                if (current != null) Action(if (saved != null || edition?.position?.has("index") == true) "Resume ${current.label}" else "Read on TV",
                    Modifier.focusRequester(focus), selected = true) { read(current, true) }
                Action("Back", if(current == null) Modifier.focusRequester(focus) else Modifier, onClick = close)
            }
        }
    }
    Column(Modifier.padding(horizontal = 34.dp)) {
    if (edition != null) {
        Spacer(Modifier.height(14.dp))
        Label("Chapters", 24, heavy = true)
        val parts = edition.sections.map { it.part }.filter(String::isNotEmpty).distinct()
        val sections = if (parts.isEmpty() || full) edition.sections else edition.sections.filter { it.part == part.ifBlank { parts.first() } }
        if (parts.isNotEmpty()) LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp), contentPadding = PaddingValues(vertical = 5.dp)) {
            items(parts) { name -> Action(name, selected = !full && name == part) { part = name; full = false } }
            item { Action("Full contents", selected = full) { full = true } }
        }
        val speed = readingSpeed(edition, local)
        androidx.compose.runtime.key(book.id, part, full) {
            LazyRow(horizontalArrangement = Arrangement.spacedBy(13.dp), contentPadding = PaddingValues(6.dp)) {
                items(sections, key = { it.start }) { s ->
                    Target(s.label + " · " + s.title, Modifier.width(230.dp), transparent = true, action = { read(s, s == current) }) {
                        Column {
                            if(s.image.isNotEmpty()) Picture(gateway, s.image, Modifier.fillMaxWidth().height(116.dp), crop = true)
                            Column(Modifier.padding(9.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                                val minutes = ((s.end-s.start+speed-1)/speed).coerceAtLeast(1)
                                Label(if (s.label == s.title) "$minutes min" else "${s.label}   ·   $minutes min",12, pale,lines=1)
                                Label(s.title, 18, heavy=true, lines=2)
                                if(s.teaser.isNotBlank()) Label(s.teaser,14,pale,lines=3)
                            }
                        }
                    }
                }
            }
        }
        if(edition.people.isNotEmpty()){
            Spacer(Modifier.height(10.dp));Label("Cast",24,heavy=true)
            LazyRow(horizontalArrangement=Arrangement.spacedBy(12.dp),contentPadding=PaddingValues(6.dp)){
                items(edition.people,key={it.image}) { p ->
                    Target(p.name,Modifier.width(145.dp),transparent=true,action={portrait(p)}) {
                        Column(Modifier.fillMaxWidth().padding(8.dp),horizontalAlignment=Alignment.CenterHorizontally){
                            Box(Modifier.size(94.dp).clip(androidx.compose.foundation.shape.CircleShape)){
                                Picture(gateway,p.image,Modifier.fillMaxSize(),crop=true)
                            }
                            Label(p.name,17,heavy=true,lines=2);Label(p.role,13,pale,lines=2)
                        }
                    }
                }
            }
        }
    }
    if(notes.isNotEmpty()){
        Spacer(Modifier.height(12.dp));Label("Notebook",24,heavy=true)
        notes.forEach { note -> Action(note.noteTitle) { openNote(note) } }
    }
    }
}

@Composable
private fun CastPortrait(person: TvPerson, gateway: Gateway?, close: () -> Unit) {
    val focus = remember { FocusRequester() }
    Dialog(onDismissRequest = close, properties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false)) {
        Row(Modifier.fillMaxSize().background(ink).padding(34.dp), verticalAlignment=Alignment.CenterVertically,
            horizontalArrangement=Arrangement.spacedBy(32.dp)) {
            Picture(gateway,person.image,Modifier.fillMaxHeight().fillMaxWidth(.38f),crop=true)
            Column(verticalArrangement=Arrangement.spacedBy(12.dp)){
                Label("CAST",12,brass,tracked=true);Label(person.name,38,heavy=true)
                Label(person.role,17,pale);Label(person.bio,20,cream,lineSp=27)
                var source by remember { mutableStateOf(false) }
                if(source) Label("“${person.evidence}”",17,pale)
                Row(horizontalArrangement=Arrangement.spacedBy(10.dp)){
                    Action("Back",Modifier.focusRequester(focus),onClick=close)
                    if(person.evidence.isNotBlank()) Action(if(source) "Hide passage" else "Source passage") { source=!source }
                }
            }
        }
        LaunchedEffect(Unit){ focus.requestFocus() }
    }
}

@Composable
private fun BoardPoster(scene: Scene, gateway: Gateway?, modifier: Modifier, open: () -> Unit) {
    val kind = when(scene.kind) { "tree" -> "Relationship map"; "image" -> "Illustration"; "recap" -> "Chapter recap"; "characters" -> "Cast"; else -> "Walkthrough" }
    Target(scene.title,modifier.width(235.dp), action=open){
        Column {
            if(scene.image.isNotBlank()) Picture(gateway,scene.image,Modifier.fillMaxWidth().height(122.dp),crop=true)
            else Box(Modifier.fillMaxWidth().height(122.dp).background(Brush.linearGradient(listOf(Color(0xff3c5058),Color(0xff142225)))).padding(15.dp)){
                CompositionLocalProvider(OnBright provides false) {
                    val root = scene.nodes.firstOrNull { parent -> scene.nodes.any { it.parent == parent.id } }
                    if (scene.kind == "tree" && root != null) {
                        val children = scene.nodes.filter { it.parent == root.id }.take(2)
                        Column(Modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                            Label(root.title, 17, heavy = true, lines = 1)
                            Canvas(Modifier.fillMaxWidth().height(20.dp)) {
                                val center = size.width / 2
                                val y = size.height * .45f
                                drawLine(pale, Offset(center, 0f), Offset(center, y), 2f)
                                children.indices.forEach { index ->
                                    val x = size.width * (index + .5f) / children.size
                                    drawLine(pale, Offset(center, y), Offset(x, y), 2f)
                                    drawLine(pale, Offset(x, y), Offset(x, size.height), 2f)
                                }
                            }
                            Row(Modifier.fillMaxWidth()) {
                                children.forEach { child -> Box(Modifier.weight(1f), contentAlignment = Alignment.Center) { Label(child.title, 14, lines = 1) } }
                            }
                        }
                    } else Column(Modifier.align(Alignment.CenterStart), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                        scene.nodes.take(3).forEach { node -> Label(node.title, 15, cream, lines = 1) }
                    }
                }
            }
            Column(Modifier.padding(10.dp)) { Label(kind,12,pale);Label(scene.title,19,heavy=true,lines=2) }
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
private fun WordReader(book: TvEdition, section: TvSection, gateway: Gateway, resume: Boolean, sendBookmark: () -> Unit, nextChapter: (TvSection) -> Unit, close: () -> Unit) {
    val prefs=androidx.compose.ui.platform.LocalContext.current.getSharedPreferences("tv-reading",0)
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
    val focus=remember { FocusRequester() }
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
    Dialog(onDismissRequest={save();close()},properties=androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth=false)){
        Box(Modifier.fillMaxSize().background(Color(0xff0a0c0f)).padding(32.dp)) {
            if(words.isNotEmpty()){
                val w=words[index]
                androidx.compose.ui.layout.Layout(content={
                    listOf(w.left,w.pivot,w.right).forEachIndexed { i,t -> Text(t,color=cream,fontSize=58.sp,
                        fontWeight=if(i==1) FontWeight.Bold else FontWeight.Normal,fontFamily=FontFamily.Serif,maxLines=1,softWrap=false) }
                },modifier=Modifier.align(Alignment.Center).fillMaxWidth()){measurables,constraints->
                    val pieces=measurables.map { it.measure(constraints.copy(minWidth=0)) }
                    val mid=(constraints.maxWidth-pieces[1].width)/2
                    layout(constraints.maxWidth,pieces.maxOf { it.height }) {
                        pieces[0].place(mid-pieces[0].width,0);pieces[1].place(mid,0);pieces[2].place(mid+pieces[1].width,0)
                    }
                }
            }
            if(!playing){
                Column(Modifier.align(Alignment.TopStart)){Label(section.label,22,heavy=true)
                    if(words.isNotEmpty()) {
                        val minutes = (section.end - block.start - index - 1 + speed - 1) / speed
                        val bookMinutes = (book.count - block.start - index - 1 + speed - 1) / speed
                        Label("${(block.start+index+1)*100/book.count}% read   ·   $minutes min left in chapter   ·   $bookMinutes min left in book",15,pale)
                    }}
            }
            Column(Modifier.align(Alignment.BottomStart)){
                if(failed) { Label("Couldn’t open this chapter.",18);Action("Retry"){retry++} }
                if(words.isEmpty() && !failed)Label("Opening chapter…",18)
                if(!playing) Label(if(block.start + index + 1 == section.end && words.isNotEmpty()) "Chapter complete" else "$speed WPM",16,pale)
                Row(horizontalArrangement=Arrangement.spacedBy(8.dp)){
                    if(playing){
                        Box(Modifier.size(1.dp).focusRequester(focus).clickable { playing=false;save() })
                    }else{
                        val finished = words.isNotEmpty() && block.start + index + 1 == section.end
                        Action(if (!finished) "Read" else if (next != null) "Next chapter" else "Read again", Modifier.focusRequester(focus)) {
                            if (finished && next != null) { save(); nextChapter(next) }
                            else if (finished) { restarting = true; index = 0; blockIndex = 0; retry++ }
                            else if (words.isNotEmpty()) { playing = true; dirty = true }
                        }
                        Action("Slower"){speed=(speed-25).coerceAtLeast(100);dirty=true;save()}
                        Action("Faster"){speed=(speed+25).coerceAtMost(2400);dirty=true;save()}
                        Action("Back"){save();close()}
                    }
                }
            }
        }
        LaunchedEffect(playing){focus.requestFocus()}
    }
}
