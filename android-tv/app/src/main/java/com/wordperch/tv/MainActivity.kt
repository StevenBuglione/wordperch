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
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

private val ink = Color(0xff212121)
private val panel = Color(0xff303030)
private val lifted = Color(0xff414141)
private val cream = Color(0xfff3f4f5)
private val pale = Color(0xffcdcdcd)
private val green = Color(0xffdedede)
private val muted = Color(0xffafafaf)
private val brass = Color(0xffedc992)
private val round = RoundedCornerShape(8.dp)
private val tabs = listOf("Library", "Session", "Notebook", "Boards")

private data class ImageActivity(val id: String, val stage: String, val title: String, val detail: String)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val prefs = getSharedPreferences("connection", MODE_PRIVATE)
        val address = if (BuildConfig.DEBUG) intent.getStringExtra("testGateway") else null
        val access = if (BuildConfig.DEBUG) intent.getStringExtra("testAccess") else null
        setContent {
            MaterialTheme {
                Workspace(address ?: prefs.getString("gateway", BuildConfig.PILOT_GATEWAY).orEmpty(), access.orEmpty(), BuildConfig.DEBUG && address != null) {
                    prefs.edit().putString("gateway", it).apply()
                }
            }
        }
    }
}

@Composable
private fun Workspace(initialAddress: String, initialToken: String, testConnection: Boolean, rememberAddress: (String) -> Unit) {
    val scope = rememberCoroutineScope()
    var gateway by remember { mutableStateOf(runCatching { Gateway(initialAddress, initialToken) }.getOrNull()) }
    var address by remember { mutableStateOf(initialAddress) }
    var token by remember { mutableStateOf(initialToken) }
    var tab by remember { mutableStateOf("Library") }
    var books by remember { mutableStateOf(sampleBooks) }
    var resume by remember { mutableStateOf<Resume?>(null) }
    var notes by remember { mutableStateOf(sampleNotes) }
    var noteSection by remember { mutableStateOf("Overview") }
    var noteEdition by remember { mutableStateOf("") }
    var noteIdea by remember { mutableStateOf("") }
    var noteQuery by remember { mutableStateOf("") }
    var boards by remember { mutableStateOf<List<Scene>>(listOf(sampleTree, sampleGuide)) }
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
    val rail = remember { tabs.associateWith { FocusRequester() } }
    val primaryFocus = remember { FocusRequester() }
    val micFocus = remember { FocusRequester() }
    val settingsFocus = remember { FocusRequester() }

    fun closePage() {
        active = null
        board = priorChapterBoard?.first
        node = priorChapterBoard?.second ?: 0
        priorChapterBoard = null
        boardSource = false
    }

    fun navigate(destination: String) {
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

    fun applyPresentation(result: JSONObject) {
        assistant = false
        settings = false
        when (result.optString("action")) {
            "navigate" -> navigate(result.getString("tab"))
            "search" -> { navigate("Library"); query = result.getString("query") }
            "open" -> {
                val destination = result.getString("tab")
                val entries = if (destination == "Notebook") notes else books
                entries.firstOrNull { it.id == result.getString("id") }?.let { item ->
                    navigate(destination)
                    active = item
                }
            }
            "back" -> closePage()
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
                .put("entry", active?.id.orEmpty()).put("board", board?.id.orEmpty()).put("focused", focus)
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
    LaunchedEffect(Unit) { rail.getValue("Library").requestFocus() }
    LaunchedEffect(tab, active?.id, board?.id, settings, assistant) {
        when {
            settings -> settingsFocus.requestFocus()
            assistant -> micFocus.requestFocus()
            active != null || board != null -> primaryFocus.requestFocus()
        }
    }

    BackHandler(settings || assistant || active != null || board != null || query.isNotEmpty() || reply.isNotBlank()) {
        when {
            settings -> settings = false
            assistant -> assistant = false
            reply.isNotBlank() -> reply = ""
            boardSource -> boardSource = false
            active != null || board != null -> closePage()
            else -> query = ""
        }
    }

    androidx.compose.runtime.CompositionLocalProvider(FocusedLabel provides { focus = it }) {
        Column(Modifier.fillMaxSize().background(ink).padding(horizontal = 32.dp)) {
            Row(Modifier.fillMaxWidth().padding(top = 14.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Label("Wordperch", 22, cream, heavy = true, lines = 1, modifier = Modifier.padding(end = 16.dp))
                tabs.forEach {
                    val destination = it
                    Action(it, selected = tab == it, modifier = Modifier.focusRequester(rail.getValue(it))
                        .focusProperties { if (tab == destination && !settings && !assistant && tab != "Session") down = primaryFocus }) {
                        navigate(it)
                        assistant = false
                        settings = false
                        reply = ""
                        if (it != "Library" && gateway != null) generation++
                    }
                }
                Spacer(Modifier.weight(1f))
                Action("Glasses") {
                    settings = false
                    assistant = true
                }
                Action("Settings") {
                    assistant = false
                    settings = true
                }
            }
            Box(Modifier.fillMaxWidth().height(1.dp).background(lifted))
            Column(Modifier.fillMaxWidth().weight(1f).padding(top = 15.dp, bottom = 15.dp)) {
                val visibleActivity = imageActivity?.takeUnless { it.id == hiddenImageActivity }
                AnimatedVisibility(visibleActivity != null, enter = fadeIn(tween(180)) + expandVertically(tween(220)),
                    exit = fadeOut(tween(120)) + shrinkVertically(tween(180))) {
                    if (visibleActivity != null) {
                        ImageProgress(visibleActivity) { hiddenImageActivity = visibleActivity.id }
                    }
                }
                Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState())) {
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
                        Action("Back", modifier = Modifier.focusRequester(micFocus)) { assistant = false }
                    }
                    board != null -> {
                        val shown = board!!
                        BoardView(shown, node, gateway, primaryFocus, select = { node = it; boardSource = false },
                            showingSource = boardSource, toggleSource = { boardSource = !boardSource },
                            pause = { scope.launch { withContext(Dispatchers.IO) { runCatching { gateway?.pauseGuide(shown.id) } } } },
                            close = ::closePage, saving = saving,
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
                        var page by remember(item.id) { mutableIntStateOf(0) }
                        var showingSource by remember(item.id) { mutableStateOf(false) }
                        val body = if (showingSource) item.quote else item.body
                        val pages = remember(body) { pageText(body, 430) }
                        if (isNote) {
                            Label("NOTEBOOK", 12, green, tracked = true)
                            Spacer(Modifier.height(5.dp))
                        }
                        Heading(item.title, item.detail)
                        Spacer(Modifier.height(18.dp))
                        if (isNote) {
                            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(panel).padding(24.dp),
                                verticalArrangement = Arrangement.spacedBy(12.dp)) {
                                Label(if (showingSource) "SOURCE PASSAGE" else "READING NOTE", 12, green, tracked = true)
                                Label(pages[page.coerceAtMost(pages.lastIndex)], 23, cream, lineSp = 33)
                            }
                        } else {
                            Label(pages[page], 24, pale, modifier = Modifier.widthIn(max = 760.dp), lineSp = 33)
                        }
                        Spacer(Modifier.height(18.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            Action("Back", modifier = Modifier.focusRequester(primaryFocus), onClick = ::closePage)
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
                    tab == "Library" -> {
                        val matches = books.filter { query.isEmpty() || it.title.contains(query, true) || it.detail.contains(query, true) }
                        val continued = if (connected) books.firstOrNull { it.id == resume?.id } else books.firstOrNull()
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            Label("Library", 30, heavy = true)
                            Spacer(Modifier.weight(1f))
                            Action("Search", modifier = Modifier.focusRequester(primaryFocus).focusProperties { left = rail.getValue(tab) }) { assistant = true }
                        }
                        Spacer(Modifier.height(15.dp))
                        if (query.isNotEmpty()) {
                            Label("Results for “$query”", 22, heavy = true)
                            Label("${matches.size} matches", 14, muted)
                            Action("Clear search") { query = "" }
                        } else if (continued != null) {
                            Row(Modifier.fillMaxWidth().clip(round).background(panel).padding(horizontal = 12.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                Column(Modifier.weight(1f)) {
                                    Label("CONTINUE READING", 10, green, tracked = true)
                                    Label(continued.title, 18, heavy = true, lines = 1)
                                    val position = resume
                                    val chapter = position?.description?.ifBlank { continued.detail } ?: continued.detail
                                    Label(if (position != null) "$chapter · ${(position.fraction * 100).toInt()}% read" else chapter,
                                        13, muted, lines = 1)
                                    if (position != null) {
                                        Box(Modifier.width(158.dp).padding(top = 5.dp).height(3.dp).clip(round).background(lifted)) {
                                            Box(Modifier.fillMaxWidth(position.fraction).fillMaxHeight().background(green))
                                        }
                                    }
                                }
                                Action("View book", selected = true) { active = continued }
                            }
                        }
                        Spacer(Modifier.height(12.dp))
                        if (query.isEmpty()) Label("All books", 23, heavy = true)
                        if (matches.isEmpty()) Label("No books found.", 17, pale)
                        Spacer(Modifier.height(6.dp))
                        CoverShelf(matches, gateway, rail.getValue(tab)) { active = it }
                    }
                    tab == "Session" -> {
                        Heading("Session", "Finish a chapter, then choose Chapter recap on TV in Wordperch.")
                        Spacer(Modifier.height(14.dp))
                        Action("How to use Jeff") { assistant = true }
                    }
                    tab == "Notebook" -> {
                        Heading("Notebook", "")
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
                            visibleNotes.forEach { item ->
                                val target = Modifier.fillMaxWidth().focusProperties { left = rail.getValue(tab) }
                                val name = item.headline.ifBlank { item.title }
                                Target(name, target, action = { active = item }) {
                                    Column(Modifier.padding(horizontal = 14.dp, vertical = 10.dp)) {
                                        Label(name, 16, heavy = true, lines = 1)
                                        Label("${item.title} · ${item.detail}", 12, green, lines = 1)
                                        Label(item.body, 14, pale, lines = 2)
                                    }
                                }
                            }
                        }
                    }
                    else -> {
                        Heading("Boards", "Explore a visual guide, open a family tree, or ask Jeff to build something new.")
                        Spacer(Modifier.height(18.dp))
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(12.dp), contentPadding = PaddingValues(4.dp)) {
                            items(boards, key = { it.id }) { item ->
                                val first = if (item == boards.first()) Modifier.focusRequester(primaryFocus)
                                    .focusProperties { left = rail.getValue(tab) } else Modifier
                                Tile(if (item.kind == "tree") "Family tree" else if (item.kind == "image") "Image" else "Walkthrough",
                                    item.title, item.subtitle, first) { board = item; node = 0 }
                            }
                        }
                        if (boards.isEmpty()) Action("Ask Jeff to build a board", modifier = Modifier.focusRequester(primaryFocus).focusProperties { left = rail.getValue(tab) }) { assistant = true }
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
                Spacer(Modifier.height(8.dp))
                Label(status, 12, if (dataError.isBlank()) muted else brass, lines = 1)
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
private fun CoverShelf(entries: List<Entry>, gateway: Gateway?, railFocus: FocusRequester, select: (Entry) -> Unit) {
    LazyRow(horizontalArrangement = Arrangement.spacedBy(13.dp), contentPadding = PaddingValues(horizontal = 4.dp, vertical = 6.dp)) {
        items(entries, key = { it.id }) { item ->
            val target = Modifier.width(114.dp).height(189.dp)
            Target(item.title, if (item == entries.first()) target.focusProperties { left = railFocus } else target,
                action = { select(item) }) {
                Column(Modifier.fillMaxSize().padding(5.dp)) {
                    val cover = Modifier.fillMaxWidth().height(128.dp)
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
private fun Picture(gateway: Gateway?, path: String, modifier: Modifier, description: String? = null) {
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
            if (artwork != null) Image(artwork, description, Modifier.fillMaxSize(), contentScale = ContentScale.Fit)
        }
    }
}

@Composable
private fun Edit(label: String, value: String, setValue: (String) -> Unit, modifier: Modifier = Modifier, secret: Boolean = false) {
    Column(verticalArrangement = Arrangement.spacedBy(5.dp)) {
        Label(label, 14, pale)
        var focused by remember { mutableStateOf(false) }
        BasicTextField(value, setValue, singleLine = true, textStyle = TextStyle(color = cream, fontSize = 17.sp),
            visualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None,
            cursorBrush = SolidColor(green),
            modifier = modifier.width(470.dp).onFocusChanged { focused = it.hasFocus }
                .clip(round).background(panel).border(2.dp, if (focused) green else Color.Transparent, round).padding(13.dp))
    }
}

private val FocusedLabel = staticCompositionLocalOf<(String) -> Unit> { {} }

@Composable
private fun Action(label: String, modifier: Modifier = Modifier, selected: Boolean = false, onClick: () -> Unit) {
    Target(label, modifier, selected, onClick) {
        Label(label, 15, cream, lines = 1, modifier = Modifier.padding(horizontal = 13.dp, vertical = 9.dp))
    }
}

@Composable
private fun Target(label: String, modifier: Modifier, selected: Boolean = false, action: () -> Unit, content: @Composable () -> Unit) {
    var focused by remember { mutableStateOf(false) }
    val onFocus = FocusedLabel.current
    val scale by animateFloatAsState(if (focused) 1.035f else 1f, tween(110), label = "D-pad focus")
    Box(modifier.onFocusChanged { focused = it.isFocused; if (it.isFocused) onFocus(label) }
        .graphicsLayer { scaleX = scale; scaleY = scale }.clip(round)
        .background(if (focused || selected) lifted else panel)
        .border(if (focused) 2.dp else 1.dp, if (focused) green else Color(0xff313a43), round)
        .clickable(role = Role.Button, onClick = action), contentAlignment = Alignment.CenterStart) { content() }
}

@Composable
private fun Label(text: String, size: Int, color: Color = cream, heavy: Boolean = false, tracked: Boolean = false,
                  lines: Int = Int.MAX_VALUE, modifier: Modifier = Modifier, lineSp: Int = size + 5) {
    Text(text, modifier = modifier, color = color, fontSize = size.sp, maxLines = lines, overflow = TextOverflow.Ellipsis,
        letterSpacing = if (tracked) 1.7.sp else 0.sp,
        lineHeight = lineSp.sp, fontFamily = FontFamily.SansSerif,
        fontWeight = if (heavy) FontWeight.SemiBold else if (tracked) FontWeight.Medium else FontWeight.Normal)
}
