package com.wordperch.tv

import android.annotation.SuppressLint
import android.os.Handler
import android.os.Looper
import android.view.KeyEvent
import android.webkit.JavascriptInterface
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import org.json.JSONArray
import org.json.JSONObject

private const val uiOrigin = "https://wordperch.invalid"
private val uiFiles = mapOf("shell.html" to "text/html", "shell.js" to "application/javascript",
    "tv-live.js" to "application/javascript", "tv-detail.js" to "application/javascript", "tv-reader.js" to "application/javascript",
    "browse.js" to "application/javascript", "browse.css" to "text/css", "preview.css" to "text/css")

private class TvUiBridge(val readyCallback: () -> Unit, val openCallback: (String, Int) -> Unit, val focusCallback: (String) -> Unit, val actionCallback: (String, String) -> Unit) {
    private val main = Handler(Looper.getMainLooper())
    @JavascriptInterface fun ready() { main.post(readyCallback) }
    @JavascriptInterface fun open(route: String, offset: Int) { main.post { openCallback(route, offset) } }
    @JavascriptInterface fun act(action: String, data: String) { if (action.length <= 40 && data.length <= 4096) main.post { actionCallback(action, data) } }
    @JavascriptInterface fun focus(label: String) { main.post { focusCallback(label.take(150)) } }
}

@SuppressLint("SetJavaScriptEnabled")
@Composable
internal fun BrowseWeb(gateway: Gateway?, state: String, reader: String?,
                       open: (String, Int) -> Unit, action: (String, String) -> Unit, focused: (String) -> Unit) {
    val context = LocalContext.current
    val latestOpen by rememberUpdatedState(open)
    val latestAction by rememberUpdatedState(action)
    val latestFocus by rememberUpdatedState(focused)
    var pageLoad by remember(gateway) { mutableIntStateOf(0) }
    val browser = remember(gateway) {
        WebView(context).apply {
            // Android Emulator's software GPU can display a blank hardware WebView despite a painted DOM.
            if (android.os.Build.HARDWARE in setOf("ranchu", "goldfish"))
                setLayerType(android.view.View.LAYER_TYPE_SOFTWARE, null)
            layoutParams = android.view.ViewGroup.LayoutParams(-1, -1)
            setBackgroundColor(android.graphics.Color.rgb(11, 12, 14))
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            isVerticalScrollBarEnabled = false
            settings.allowContentAccess = false
            settings.allowFileAccess = false
            settings.useWideViewPort = true
            settings.loadWithOverviewMode = true
            settings.textZoom = 100
            isFocusableInTouchMode = true
            addJavascriptInterface(TvUiBridge({ pageLoad++ }, { r, i -> latestOpen(r, i) }, { latestFocus(it) }, { name, data -> latestAction(name, data) }), "Wordperch")
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) = true
                override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse {
                    val uri = request.url
                    fun missing() = WebResourceResponse("text/plain", "UTF-8", 404, "Unavailable", emptyMap(), null)
                    if (uri.scheme != "https" || uri.authority != "wordperch.invalid" || request.method != "GET") return missing()
                    val path = uri.path.orEmpty()
                    val file = path.removePrefix("/")
                    return try {
                        if (file in uiFiles || file in setOf("fonts/serif.ttf", "fonts/sans.ttf", "fonts/sans-bold.ttf")) {
                            WebResourceResponse(uiFiles[file] ?: "font/ttf", if (file.endsWith(".ttf")) null else "UTF-8", context.assets.open(file))
                        } else if (path.startsWith("/media/")) {
                            val bytes = gateway?.media(path.removePrefix("/media")) ?: return missing()
                            val mime = when {
                                bytes.size >= 12 && String(bytes, 8, 4, Charsets.US_ASCII) == "WEBP" -> "image/webp"
                                bytes.firstOrNull()?.toInt() == -1 -> "image/jpeg"
                                else -> "image/png"
                            }
                            WebResourceResponse(mime, null, bytes.inputStream())
                        } else missing()
                    } catch (_: java.io.IOException) { missing() }
                }
            }
            setOnKeyListener { _, key, event ->
                if (key == KeyEvent.KEYCODE_DPAD_CENTER) {
                    if (event.action == KeyEvent.ACTION_UP) evaluateJavascript(
                        "document.activeElement?.matches('button') ? (document.activeElement.click(), true) : false"
                    ) { handled ->
                        if (handled == "false") {
                            dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_ENTER))
                            dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_ENTER))
                        }
                    }
                    true
                } else false
            }
            loadUrl("$uiOrigin/shell.html")
        }
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        AndroidView({ browser }, Modifier.requiredSize(maxWidth, maxHeight))
    }
    LaunchedEffect(browser, pageLoad, state) {
        if (pageLoad > 0) browser.evaluateJavascript("window.wordperchRender($state)", null)
    }
    LaunchedEffect(browser, pageLoad, reader) {
        if (pageLoad > 0) browser.evaluateJavascript("window.wordperchReader?.(${reader ?: "null"})", null)
    }
    LaunchedEffect(browser) { browser.requestFocus() }
    BackHandler { browser.evaluateJavascript("window.wordperchBack()", null) }
    DisposableEffect(browser) {
        onDispose { browser.removeJavascriptInterface("Wordperch"); browser.destroy() }
    }
}

private fun List<String>.json() = JSONArray(this)
internal fun browseState(route: String, query: String?, queryVersion: Int, books: List<Entry>, current: String?, edition: TvEdition?,
                         savedIndex: Int?, speed: Int?, notes: List<Entry>, boards: List<Scene>,
                         detail: JSONObject): String {
    val catalog = JSONObject()
    val rows = books.sortedBy { it.title.lowercase() }.map { b ->
        JSONObject().put("id", b.id).put("title", b.title).put("author", b.detail).put("genres", b.genres.json())
            .put("cover", if (b.cover) "/media/covers/${b.id}" else "").also { row ->
                if (b.id != edition?.id) return@also
                val data = edition.data
                fun art(name: String) = if (name.isEmpty()) "" else "/media${edition.base}/art/$name"
                val sections = edition.sections
                val active = sections.find { savedIndex != null && savedIndex in it.start until it.end } ?: edition.currentSection
                val offset = edition.position.optInt("textOffset")
                val block = active.blocks.lastOrNull { it.offset <= offset }
                val estimate = if (block == null) active.start else (block.start + edition.position.optInt("index",block.legacy) - block.legacy).coerceIn(active.start, active.end-1)
                row.put("edition", edition.edition).put("bookmark", savedIndex != null || edition.position.has("index")).put("index", savedIndex ?: estimate).put("wordCount", edition.count)
                    .put("wpm", speed ?: 300).put("current", active.label).put("feature", art(data.optString("hero")))
                    .put("backdrop", art(data.optString("backdrop")))
                    .put("sections", JSONArray(sections.map { JSONObject().put("title", it.label).put("start", it.start).put("end", it.end).put("frontMatter", it.frontMatter) }))
                    .put("parts", JSONArray(sections.filter { it.part.isNotEmpty() }.groupBy { it.part }.map { (part, ss) ->
                        JSONObject().put("name", part).put("chapters", JSONArray(ss.map { s -> JSONObject().put("title", s.title)
                            .put("section", s.label).put("start", s.start).put("end", s.end).put("asset", if (s.image.isBlank()) "" else "/media${s.image}").put("teaser", s.teaser) }))
                    })).put("people", JSONArray(edition.people.mapIndexed { i, person ->
                        val p = JSONObject(data.getJSONArray("people").getJSONObject(i).toString())
                        p.put("id", p.optString("id", person.name)).put("image", "/media${person.image}")
                    })).put("boards", boards.filter { it.sourceEdition == edition.edition && !it.libraryOffsets && it.cutoff in 1..offset }.map { it.id }.json())
            }
    }
    val saved = JSONArray()
    for (b in boards) saved.put(boardRecord(b))
    for (n in notes.sortedByDescending { it.created }) saved.put(JSONObject().put("route","Note ${n.id}").put("kind","Note")
        .put("title",n.noteTitle).put("ideas",n.ideas.json()).put("question",n.question).put("body",n.noteBody).put("bookId",n.bookId).put("book",n.title).put("chapter",n.detail).put("edition",n.edition).put("quote",n.quote))
    for (key in detail.keys()) catalog.put(key, detail.get(key))
    catalog.put("books", JSONArray(rows)).put("current", current.orEmpty()).put("saved", saved)
    return JSONObject().put("route", route).put("catalog", catalog).also {
        if (query != null) it.put("query", query).put("queryVersion", queryVersion)
    }.toString()
}

internal fun boardRecord(board: Scene): JSONObject {
    val label = when (board.kind) {
        "image" -> "Illustration"
        "recap" -> "Chapter recap"
        "tree" -> "Relationship map"
        "characters" -> "Cast"
        else -> "Guide"
    }
    val nodes = board.nodes.map {
        JSONObject().put("id", it.id).put("parent", it.parent).put("title", it.title)
            .put("relationship", it.relationship).put("body", it.body).put("quote", it.quote)
    }
    return JSONObject().put("route", "Board ${board.id}").put("title", board.title)
        .put("type", board.kind).put("kind", label).put("subtitle", board.subtitle)
        .put("book", board.sourceTitle).put("chapter", board.sourceChapter).put("edition", board.sourceEdition).put("cutoff", board.cutoff)
        .put("art", if (board.image.isBlank()) "" else "/media${board.image}").put("nodes", JSONArray(nodes))
}
