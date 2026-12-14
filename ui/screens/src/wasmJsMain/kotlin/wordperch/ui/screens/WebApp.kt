package wordperch.ui.screens

import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.Key
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch
import wordperch.client.WordPerchClient
import wordperch.ui.kit.LocalFocusVisible
import wordperch.ui.kit.rememberKitFontsLoaded
import wordperch.ui.screens.setup.adminPageTitle
import wordperch.ui.screens.setup.adminPages
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.web_title
import wordperch.ui.screens.resources.web_title_admin
import wordperch.ui.screens.resources.web_title_ask
import wordperch.ui.screens.resources.web_title_authors
import wordperch.ui.screens.resources.web_title_book
import wordperch.ui.screens.resources.web_title_chapter
import wordperch.ui.screens.resources.web_title_export
import wordperch.ui.screens.resources.web_title_finish_note
import wordperch.ui.screens.resources.web_title_finish_setup
import wordperch.ui.screens.resources.web_title_finished
import wordperch.ui.screens.resources.web_title_note_history
import wordperch.ui.screens.resources.web_title_notebook
import wordperch.ui.screens.resources.web_title_place_notes
import wordperch.ui.screens.resources.web_title_reading
import wordperch.ui.screens.resources.web_title_reading_list
import wordperch.ui.screens.resources.web_title_remote
import wordperch.ui.screens.resources.web_title_series
import wordperch.ui.screens.resources.web_title_setup
import wordperch.ui.screens.resources.web_title_sign_in
import wordperch.ui.screens.resources.web_title_suggest
import wordperch.ui.screens.resources.web_title_suggestions
import wordperch.ui.screens.resources.web_title_up_next
import wordperch.ui.screens.resources.web_title_chats
import wordperch.ui.screens.i18n.tr

/**
 * The browser's address bar and Back button for the app's screen stack.
 *
 * Each screen has a hash address (#/library, #/book/<id>, #/reader/<id> ...). Every history entry
 * records its depth in the stack, so the browser's Back and Forward map onto [AppModel.back]: Back
 * closes an open panel first, as the system Back does on a phone. An address typed or opened
 * directly is replayed through [AppModel.tour], which opens the screen once signed in.
 */
class WebRouter(private val model: AppModel, private val server: String) {
    private var depth = 0
    private var pendingGo = 0

    /** Reads the address the page opened at, and follows the browser's Back and Forward from now on. */
    fun start() {
        val asked = queryTour()
        (asked ?: tourFor(currentHash()))?.let { model.tourIsLink = asked == null; model.tour = it }
        onPopState { target -> popped(target) }
    }

    /** Called whenever the screen stack settles. */
    fun sync() {
        val stack = model.stack.toList()
        if (stack.isEmpty()) return
        val route = stack.last()
        if (route == Route.Connect) {
            // "Use a different server": a page served by one server can only talk to that server,
            // so the browser signs out of it and starts over at sign-in.
            leave()
            return
        }
        val wanted = depthOf(stack)
        val address = hashFor(route, model.settingsSection)
        setTitle(titleFor(route))
        if (adopt) {
            adopt = false
            depth = wanted
            replaceState(depth, address)
            return
        }
        when {
            depth == 0 -> {
                // First settle: a home entry under whatever opened, so Back stays in the app.
                replaceState(1, if (wanted > 1) "#/" else address)
                for (d in 2..wanted) pushState(d, address)
                depth = wanted
            }
            wanted > depth -> { for (d in depth + 1..wanted) pushState(d, address); depth = wanted }
            wanted < depth -> {
                pendingGo++
                val steps = wanted - depth
                depth = wanted
                historyGo(steps)
            }
            else -> replaceState(depth, address)
        }
    }

    private fun popped(target: Int) {
        if (pendingGo > 0) {
            // Our own history.go after the app went back: the entry is now the right depth.
            pendingGo--
            replaceState(depth, hashFor(model.route, model.settingsSection))
            return
        }
        val now = depthOf(model.stack)
        if (target in 0 until now) {
            backTo(target)
            return
        }
        // Forward, an address typed into the bar, or a link to a hash: open what the entry names.
        val hash = currentHash()
        val tour = if (hash != hashFor(model.route, model.settingsSection)) tourFor(hash) else null
        if (tour != null) {
            val before = model.stack.toList()
            model.tourIsLink = true
            model.tour = tour
            // The stack changed: the next settle relabels this entry with the new depth.
            if (model.stack.toList() != before) { adopt = true; return }
        }
        depth = depthOf(model.stack)
        replaceState(depth, hashFor(model.route, model.settingsSection))
    }

    private fun backTo(target: Int) {
        var guard = 32
        while (depthOf(model.stack) > target && guard-- > 0) {
            val before = model.stack.toList()
            if (!model.back()) break
            // Back closed a panel and kept the screen: that used this history step.
            if (model.stack.toList() == before) break
            // Back from a tab's root shows Home as the reader left it, which may be deeper than its root (#103).
            if (model.stack.firstOrNull() != before.firstOrNull()) break
        }
        val now = depthOf(model.stack)
        // A panel that closed, or the app's root: put back the entries the screen still needs.
        depth = target
        replaceState(depth, if (now > target) hashOfDepth(target) else hashFor(model.route, model.settingsSection))
        for (d in target + 1..now) pushState(d, hashFor(model.route, model.settingsSection))
        depth = now
    }

    /** The address of the screen at [depth] in the current stack, for the entry under it. */
    private fun hashOfDepth(depth: Int): String {
        val stack = model.stack.toList()
        val offset = depthOf(stack) - stack.size
        return stack.getOrNull(depth - 1 - offset)?.let(::hashFor) ?: "#/"
    }

    /** Set while a history entry's own address is being opened: the next settle relabels that entry. */
    private var adopt = false

    private fun leave() {
        if (leaving) return
        leaving = true
        MainScope().launch {
            runCatching { WordPerchClient(server).signOut() }
            reloadAt("#/signin")
        }
    }
    private var leaving = false

    companion object {
        /** A tab at the root sits one step above home, since Back from it goes home. */
        fun depthOf(stack: List<Route>): Int {
            val root = stack.firstOrNull()
            return stack.size + if (root is Route.Home && root.tab != "home") 1 else 0
        }

        /** The address for [route]; [section] is the Settings section open on it, if any. */
        fun hashFor(route: Route, section: String? = null): String = when (route) {
            Route.Connect, Route.SignIn, Route.Pair -> "#/signin"
            is Route.Home -> if (route.tab == "home") "#/" else "#/${route.tab}" +
                (section?.takeIf { route.tab == "settings" }?.let { "/" + enc(it.lowercase().replace(' ', '-')) } ?: "")
            is Route.Book -> "#/book/${enc(route.id)}"
            is Route.Reader -> "#/reader/${enc(route.id)}"
            is Route.Shelf -> "#/shelf/${route.kind}/${enc(route.id.ifEmpty { "0" })}" + if (route.name.isNotEmpty()) "/${enc(route.name)}" else "" // i18n-ignore: web address
            is Route.Ask -> "#/ask" + (route.bookId?.let { "/${enc(it)}" } ?: "")
            is Route.Chat -> "#/chats" + (route.thread?.let { "/${enc(it)}" } ?: "")
            is Route.Finished -> "#/finished/${enc(route.id)}"
            Route.Setup -> "#/setup"
            is Route.FinishOnWeb -> "#/setup"
            is Route.Admin -> if (route.page.isEmpty()) "#/admin" else "#/admin/${enc(route.page)}"
            is Route.Remote -> "#/remote/${enc(route.deviceId)}"
            is Route.FinishNote -> "#/finish-note/${enc(route.draftId)}"
            Route.NoteSuggestions -> "#/note-suggestions"
            is Route.Export -> "#/export"
            is Route.Debrief -> "#/debrief/${enc(route.bookId)}/${route.chapter}" // i18n-ignore: web address
            is Route.NoteHistory -> "#/note-history/${enc(route.noteId)}"
            // The selection lives only in memory, so a reload returns to Notes.
            is Route.NoteProposal -> "#/notebook"
            is Route.PlaceNotes -> "#/place-notes/${enc(route.bookId)}"
        }

        fun titleFor(route: Route): String {
            val name = when (route) {
                Route.Connect, Route.SignIn, Route.Pair -> tr(Res.string.web_title_sign_in)
                is Route.Home -> when (route.tab) {
                    "home" -> null
                    "notebook" -> tr(Res.string.web_title_notebook)
                    else -> tabLabel(route.tab) ?: route.tab.replaceFirstChar { it.uppercase() }
                }
                is Route.Book -> route.title.ifEmpty { tr(Res.string.web_title_book) }
                is Route.Reader -> route.title.ifEmpty { tr(Res.string.web_title_reading) }
                is Route.Shelf -> route.name.ifEmpty { tr(when { route.kind.startsWith("series") -> Res.string.web_title_series; route.kind == "upnext" -> Res.string.web_title_up_next
                    route.kind == "list" -> Res.string.web_title_reading_list; else -> Res.string.web_title_authors }) }
                is Route.Ask -> tr(Res.string.web_title_ask)
                is Route.Chat -> tr(Res.string.web_title_chats)
                is Route.Finished -> tr(Res.string.web_title_finished)
                Route.Setup -> tr(Res.string.web_title_setup)
                is Route.FinishOnWeb -> tr(Res.string.web_title_finish_setup)
                is Route.Admin -> tr(Res.string.web_title_admin, adminPageTitle(route.page))
                is Route.Remote -> tr(Res.string.web_title_remote)
                is Route.FinishNote -> tr(Res.string.web_title_finish_note)
                Route.NoteSuggestions -> tr(Res.string.web_title_suggestions)
                is Route.Export -> tr(Res.string.web_title_export)
                is Route.Debrief -> tr(Res.string.web_title_chapter, route.chapter)
                is Route.NoteHistory -> tr(Res.string.web_title_note_history)
                is Route.NoteProposal -> tr(Res.string.web_title_suggest)
                is Route.PlaceNotes -> tr(Res.string.web_title_place_notes)
            }
            return if (name == null) "WordPerch" else tr(Res.string.web_title, name)
        }

        private val tabs = setOf("home", "library", "series", "authors", "search", "notebook", "settings", "inbox", "chats")

        /** The [AppModel.tour] spec for a hash address, or null for none or an unknown one. */
        fun tourFor(hash: String): String? {
            val path = hash.removePrefix("#").removePrefix("/").substringBefore('?')
            val query = hash.substringAfter('?', "").split('&').associate { it.substringBefore('=') to dec(it.substringAfter('=', "")) }
            val parts = path.split('/').filter { it.isNotEmpty() }.map(::dec)
            if (parts.isEmpty()) return null
            return when (parts[0]) {
                in tabs -> when {
                    parts[0] == "search" && parts.size > 1 -> "search:${parts[1]}"
                    parts[0] == "search" && !query["q"].isNullOrBlank() -> "search:${query["q"]}"
                    // "#/settings/privacy" opens Settings at that section.
                    parts[0] == "settings" && parts.size > 1 -> "settings:${parts[1]}"
                    // "#/chats/<thread>" reopens one conversation.
                    parts[0] == "chats" && parts.size > 1 -> "chat:${parts[1]}"
                    else -> parts[0]
                }
                "book" -> parts.getOrNull(1)?.let { "book:$it" }
                // "#/admin/readers" opens the server's admin at that page; "#/setup" its first-run setup.
                "admin" -> "admin:${parts.getOrElse(1) { "" }.takeIf { it in adminPages }.orEmpty()}" // i18n-ignore: tour spec
                "setup" -> "setup"
                "finished" -> parts.getOrNull(1)?.let { "finished:$it" }
                "remote" -> parts.getOrNull(1)?.let { "remote:$it" }
                "finish-note" -> parts.getOrNull(1)?.let { "finish-note:$it" }
                "note-suggestions" -> "note-suggestions"
                "highlights" -> "highlights"
                "export" -> "export"
                "debrief" -> if (parts.size >= 3) "debrief:${parts[1]}:${parts[2]}" else null // i18n-ignore: tour spec
                "note-history" -> parts.getOrNull(1)?.let { "note-history:$it" }
                "place-notes" -> parts.getOrNull(1)?.let { "place-notes:$it" }
                "reader", "read" -> parts.getOrNull(1)?.let { id -> "reader:$id" + (parts.getOrNull(2)?.let { ":$it" } ?: "") }
                "shelf" -> {
                    val kind = parts.getOrNull(1)?.takeIf { it in setOf("series", "author", "list", "upnext") }
                    // A library's ID is any text, another library's holds a slash: it stays encoded inside the spec.
                    val id = parts.getOrNull(2)?.takeIf { it.isNotEmpty() }
                    if (kind != null && id != null) "shelf:$kind:${enc(id)}:${parts.getOrElse(3) { "" }}" else null // i18n-ignore: tour spec
                }
                "ask" -> "ask:${parts.getOrElse(1) { "" }}:${parts.drop(2).joinToString(":")}" // i18n-ignore: tour spec
                else -> null
            }
        }

        private fun enc(text: String): String = encodeComponent(text)
        private fun dec(text: String): String = runCatching { decodeComponent(text) }.getOrDefault(text)
    }
}

/** Starts the app in the page: [mount] shows [content] full-window, as ComposeViewport does. */
fun startWordPerchWeb(mount: (@Composable () -> Unit) -> Unit) {
    val web = WebPlatform()
    // Only the browser offers first-run setup and the server's admin.
    val platform = object : Platform by web { override val canAdminister = true }
    installAdminHooks()
    val model = AppModel(platform, MainScope())
    inviteFromUrl()?.takeIf { it.isNotBlank() }?.let { model.pendingInvite = it }
    aiHandoffFromUrl()?.split(' ')?.takeIf { it.size == 2 && Regex("[a-z][a-z0-9-]{0,31}").matches(it[0]) && it[1].length in 16..256 }
        ?.let { (provider, reference) -> model.pendingAiHandoff = provider to reference; model.tour = "settings:Intelligence" }
    if (freeTermsFromUrl()) { model.pendingFreeTerms = true; model.tour = "settings:Intelligence" }
    signInResultFromUrl()?.takeIf { it.matches(Regex("[a-z_]{1,40}")) }?.let { model.signInResult = it }
    model.pairFromLink(pairFromUrl(), kotlin.time.Clock.System.now().epochSeconds)
    val router = WebRouter(model, web.server)
    router.start()
    installKeyScrolling({ model.route is Route.Reader }) { button ->
        // The browser can deliver the first key to the document before the canvas has focus.
        if (model.route !is Route.Reader || model.closeOverlay != null || model.askPane != null) false
        else model.playbackKey?.invoke(when (button) {
            1 -> Key.DirectionLeft
            2 -> Key.DirectionRight
            else -> Key.Spacebar
        }) ?: false
    }
    val focusVisible = mutableStateOf(false)
    onInputKind { keyboard -> focusVisible.value = keyboard }
    onTab { tabWithoutFocus?.invoke() }
    // Escape goes back a screen, as Back does on a phone. Compose handles it itself when one of its
    // controls has focus; this catches it when none does.
    onUnhandledEscape { model.back() }
    // Ctrl+F (Cmd+F) in a book opens Search in book: the browser's own find can't see text drawn on the canvas.
    onFindKey { model.onFind?.let { it(); true } ?: false }
    mount {
        LaunchedEffect(model) {
            snapshotFlow { Triple(model.starting, model.stack.toList(), model.settingsSection) }.collect { (starting, _, _) ->
                if (!starting) router.sync()
            }
        }
        // The page's own splash shows until the typefaces arrive, then the app replaces it.
        if (rememberKitFontsLoaded()) {
            // Tab with nothing focused (after a click, or at first) enters the app from here, as a
            // page's first Tab does; the native apps get that first focus from the system.
            val host = remember { FocusRequester() }
            var inside by remember { mutableStateOf(false) }
            DisposableEffect(host) {
                tabWithoutFocus = { if (!inside) runCatching { host.requestFocus() } }
                onDispose { tabWithoutFocus = null }
            }
            Box(Modifier.fillMaxSize().focusRequester(host).onFocusChanged { inside = it.hasFocus }.focusable()) {
                CompositionLocalProvider(LocalFocusVisible provides focusVisible.value) { WordPerchApp(model) }
            }
            LaunchedEffect(Unit) { removeSplash() }
        }
    }
}

private fun currentHash(): String = js("location.hash")
private fun queryTour(): String? = js("new URLSearchParams(location.search).get('tour')")
private fun onPopState(block: (Int) -> Unit): Unit = js(
    "window.addEventListener('popstate', (e) => block(e.state && typeof e.state.wpDepth === 'number' ? e.state.wpDepth : -1))", // i18n-ignore: JavaScript
)
private fun pushState(depth: Int, url: String): Unit = js("history.pushState({wpDepth: depth}, '', url)")
private fun replaceState(depth: Int, url: String): Unit = js("history.replaceState({wpDepth: depth}, '', url)")
private fun historyGo(steps: Int): Unit = js("history.go(steps)")
private fun setTitle(title: String): Unit = js("{ document.title = title; }")
private fun reloadAt(hash: String): Unit = js("{ location.replace(location.pathname + location.search + hash); location.reload(); }")
private fun encodeComponent(text: String): String = js("encodeURIComponent(text)")
private fun decodeComponent(text: String): String = js("decodeURIComponent(text)")
private fun removeSplash(): Unit = js("{ const s = document.getElementById('splash'); if (s) s.remove(); }")

/**
 * Keyboard scrolling, which Compose lists lack: PageUp, PageDown, Home and End scroll whatever is
 * under the middle of the window, and in the reader Space and the up and down arrows do too. Keys
 * typed into a text field are left alone.
 */
private fun installKeyScrolling(reading: () -> Boolean, play: (Int) -> Boolean): Unit = js(
    """{
    const canvasOf = (root) => {
        for (const el of root.querySelectorAll('*')) {
            if (el.tagName === 'CANVAS') return el;
            if (el.shadowRoot) { const c = canvasOf(el.shadowRoot); if (c) return c; }
        }
        return null;
    };
    window.addEventListener('keydown', (e) => {
        if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return;
        let a = document.activeElement;
        while (a && a.shadowRoot && a.shadowRoot.activeElement) a = a.shadowRoot.activeElement;
        if (a && (a.tagName === 'INPUT' || a.tagName === 'TEXTAREA' || a.isContentEditable)) return;
        const page = window.innerHeight * 0.85;
        const inReader = reading();
        const button = e.key === ' ' ? 0 : e.key === 'ArrowLeft' ? 1 : e.key === 'ArrowRight' ? 2 : -1;
        if (inReader && button >= 0 && play(button)) {
            e.preventDefault();
            e.stopPropagation();
            return;
        }
        let dy = 0;
        if (e.key === 'PageDown') dy = page;
        else if (e.key === 'PageUp') dy = -page;
        else if (e.key === 'End') dy = 1e6;
        else if (e.key === 'Home') dy = -1e6;
        else if (inReader && e.key === ' ') dy = e.shiftKey ? -page : page;
        else if (inReader && e.key === 'ArrowDown') dy = 64;
        else if (inReader && e.key === 'ArrowUp') dy = -64;
        if (!dy) return;
        const canvas = canvasOf(document.getElementById('app'));
        if (!canvas) return;
        e.preventDefault();
        canvas.dispatchEvent(new WheelEvent('wheel', {
            deltaY: dy, deltaMode: 0, clientX: window.innerWidth / 2, clientY: window.innerHeight / 2,
            bubbles: true, cancelable: true, composed: true,
        }));
    }, true);
}""",
)

/** The invitation code in the address, from `?invite=` or `#/signin?invite=`; taken out of the address once read. */
private fun inviteFromUrl(): String? = js("""(() => {
    const code = new URLSearchParams(location.search).get('invite') || new URLSearchParams(location.hash.split('?')[1] || '').get('invite');
    if (code) history.replaceState(history.state, '', location.pathname + '#/');
    return code;
})()""")

/**
 * A scanned AI sign-in QR code, from `?connect=<provider>&handoff=<reference>`, as "provider reference". It is taken out
 * of the address at once, so the single-use reference stays out of history and bookmarks.
 */
private fun aiHandoffFromUrl(): String? = js("""(() => {
    const q = new URLSearchParams(location.search);
    const provider = q.get('connect'), reference = q.get('handoff');
    if (!provider || !reference) return null;
    history.replaceState(history.state, '', location.pathname + '#/settings/intelligence');
    return provider + ' ' + reference;
})()""")

/** A TV's free-models QR code, from `?terms=openrouter` (#207); taken out of the address once read. */
private fun freeTermsFromUrl(): Boolean = js("""(() => {
    if (new URLSearchParams(location.search).get('terms') !== 'openrouter') return false;
    history.replaceState(history.state, '', location.pathname + '#/settings/intelligence');
    return true;
})()""")

/** A TV's pairing code from its QR code, `?pair=`; taken out of the address once read. */
private fun pairFromUrl(): String? = js("""(() => {
    const code = new URLSearchParams(location.search).get('pair');
    if (code) history.replaceState(history.state, '', location.pathname + '#/settings/devices');
    return code;
})()""")

/** The result of an identity-provider sign-in, from `?signin=`; taken out of the address once read. */
private fun signInResultFromUrl(): String? = js("""(() => {
    const result = new URLSearchParams(location.search).get('signin');
    if (result) history.replaceState(history.state, '', location.pathname + location.hash);
    return result;
})()""")

private fun onFindKey(find: () -> Boolean): Unit = js(
    "window.addEventListener('keydown', (e) => { if ((e.ctrlKey || e.metaKey) && !e.altKey && (e.key === 'f' || e.key === 'F') && find()) e.preventDefault(); }, true)", // i18n-ignore: JavaScript
)

private fun onUnhandledEscape(back: () -> Unit): Unit = js(
    "window.addEventListener('keyup', (e) => { if (e.key === 'Escape' && !e.defaultPrevented) back(); })", // i18n-ignore: JavaScript
)

/** Tells [kind] whether the reader last used the keyboard (true) or a mouse, pen or finger (false). */
private fun onInputKind(kind: (Boolean) -> Unit): Unit = js(
    """{
    window.addEventListener('keydown', (e) => { if (e.key === 'Tab' || e.key.startsWith('Arrow') || e.key === 'Enter' || e.key === ' ') kind(true); }, true);
    window.addEventListener('pointerdown', () => kind(false), true);
}""",
)

private var tabWithoutFocus: (() -> Unit)? = null

private fun onTab(block: () -> Unit): Unit = js(
    "window.addEventListener('keydown', (e) => { if (e.key === 'Tab') block(); }, true)", // i18n-ignore: JavaScript
)
