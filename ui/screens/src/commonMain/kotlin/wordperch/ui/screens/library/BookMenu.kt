package wordperch.ui.screens.library

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.ApiException
import wordperch.client.BookMarks
import wordperch.client.FeedbackInput
import wordperch.client.ReadingListSummary
import wordperch.client.RemoteNow
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.LocalSafeInsets
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.failure
import wordperch.ui.screens.reader.MenuRow
import wordperch.ui.screens.shortTyping

/*
 * A book's menu: queue it up next, mark it finished, hide it from Home, or tell the server's admin something is
 * wrong with it. The marks are the reader's own and follow them to every device.
 */

@Composable
internal fun BoxScope.BookMenu(model: AppModel, bookId: String, title: String, onClose: () -> Unit, changed: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val client = model.client ?: return
    val display = model.session is Session.Display
    val scope = rememberCoroutineScope()
    var marks by remember { mutableStateOf<BookMarks?>(null) }
    var privacy by remember(client, bookId) { mutableStateOf<wordperch.study.BookPrivacy?>(null) }
    var changingPrivacy by remember { mutableStateOf(false) }
    LaunchedEffect(client, bookId, display) {
        if (!display) runCatching { client.intelligence(book = bookId) }.getOrNull()?.let {
            privacy = wordperch.study.BookPrivacy(it.bookRevision, it.bookPrivate)
        }
    }
    var reporting by remember { mutableStateOf(false) }
    // The menu's other pages: the reader's lists, or making sure about Start over.
    var page by remember { mutableStateOf<String?>(null) }
    var lists by remember { mutableStateOf<List<ReadingListSummary>?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var loadFailed by remember { mutableStateOf<String?>(null) }
    var attempt by remember { mutableStateOf(0) }
    // Without the book's marks the menu can't say what each choice would do, so it says what went wrong instead.
    LaunchedEffect(bookId, attempt) {
        runCatching { client.bookMarks(bookId, display) }.onSuccess { marks = it; loadFailed = null }.onFailure { loadFailed = failure(it).message }
    }
    // The reader's TVs that are on now, which can open this book where the reader is (F-12).
    var tvsOn by remember { mutableStateOf<List<RemoteNow>>(emptyList()) }
    LaunchedEffect(bookId) {
        if (!display) tvsOn = runCatching { client.devices().mapNotNull { d -> runCatching { client.remoteNow(d.id) }.getOrNull()?.takeIf { it.live } } }
            .getOrNull().orEmpty()
    }
    // On a remote the menu takes focus as it opens, on its first row.
    val first = remember { FocusRequester() }
    LaunchedEffect(marks != null, loadFailed, reporting, page) { if (tv && (marks != null || loadFailed != null)) runCatching { first.requestFocus() } }
    LaunchedEffect(page) {
        if (page == "lists" && lists == null) runCatching { client.readingLists(bookId) }.onSuccess { lists = it }.onFailure { note = failure(it).message }
    }
    fun change(finished: Boolean? = null, hidden: Boolean? = null, next: Boolean? = null, done: String) {
        scope.launch {
            runCatching { client.markBook(bookId, finished, hidden, next, display) }
                .onSuccess { marks = it; note = done; changed() }
                .onFailure { note = failure(it).message }
        }
    }
    Box(Modifier.fillMaxSize().background(c.scrim).wpTap(rememberInteraction(), onClose.takeUnless { tv }))
    val place = when { wp.isPhone -> Alignment.BottomCenter; tv -> Alignment.CenterEnd; else -> Alignment.Center }
    val frame = when { wp.isPhone -> Modifier.fillMaxWidth(); tv -> Modifier.width(720.dp).fillMaxHeight(); else -> Modifier.width(460.dp) }
    val safeBottom = if (wp.isPhone) Modifier.windowInsetsPadding(
        (LocalSafeInsets.current ?: WindowInsets.safeDrawing).only(WindowInsetsSides.Bottom)) else Modifier
    Box(Modifier.align(place).then(frame).imePadding()) {
        WpSheet(when { reporting -> "Report a problem"; page == "lists" -> "Add to list"; page == "over" -> "Start over?"; else -> title }, Modifier.fillMaxWidth().then(if (tv) Modifier.fillMaxHeight() else Modifier), contentInsets = safeBottom, editing = shortTyping()) {
            val scroll = rememberScrollState()
            LaunchedEffect(page, reporting) { scroll.scrollTo(0) }
            Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(scroll),
                verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
                val m = marks
                if (reporting) {
                    val text = rememberTextFieldState()
                    if (!shortTyping()) WpText("Only your server's admin sees this. Tell them what's wrong with this book: its cover, its details, missing pages, or text that doesn't read right.",
                        if (tv) 22f else 14f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.4f)
                    WpField(text, "What's wrong?", Modifier.fillMaxWidth(), icon = null, lines = 4)
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        WpButton("Cancel", { reporting = false }, Modifier.weight(1f).focusRequester(first), kind = ButtonKind.SECONDARY)
                        WpButton("Send", {
                            scope.launch {
                                runCatching { client.sendFeedback(FeedbackInput("book", text.text.toString().trim(), bookId), display) }
                                    .onSuccess { reporting = false; note = "Sent. Your server's admin will see it." }
                                    .onFailure { note = failure(it).message }
                            }
                        }, Modifier.weight(1f), enabled = text.text.isNotBlank())
                    }
                } else if (page == "lists") {
                    val all = lists
                    WpText("Your reading lists are kept in Kavita, so its own reader shows them too.", if (tv) 22f else 13f, c.text3, Modifier.fillMaxWidth())
                    if (all == null) WpText("\u2026", 16f, c.text3)
                    else Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        all.forEachIndexed { i, l ->
                            MenuRow(if (l.has) WpIcons.check else WpIcons.list, l.title + if (l.promoted) " (shared)" else "", if (i == 0) Modifier.focusRequester(first) else Modifier) {
                                scope.launch {
                                    runCatching { if (l.has) client.removeFromList(bookId, l.id) else client.addToList(bookId, listId = l.id) }
                                        .onSuccess { lists = it; note = if (l.has) "Taken off ${l.title}." else "Added to ${l.title}." }
                                        .onFailure { note = failure(it).message }
                                }
                            }
                        }
                        if (all.isEmpty()) WpText("You have no lists yet. Name one to start it.", 15f, c.text2)
                    }
                    val name = rememberTextFieldState()
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                        WpField(name, "New list", Modifier.weight(1f), icon = null)
                        WpButton("Add", {
                            val t = name.text.toString().trim()
                            scope.launch {
                                runCatching { client.addToList(bookId, title = t) }
                                    .onSuccess { lists = it; note = "Added to $t."; name.edit { replace(0, length, "") } }
                                    .onFailure { note = failure(it).message }
                            }
                        }, enabled = name.text.isNotBlank(), compact = true)
                    }
                    WpButton("Back", { page = null; note = null }, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
                } else if (page == "over") {
                    WpText("Reset your reading position on all WordPerch devices? Your notes, highlights, history and Kavita position will stay intact.",
                        if (tv) 22f else 15f, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.4f)
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        WpButton("Cancel", { page = null }, Modifier.weight(1f).focusRequester(first), kind = ButtonKind.SECONDARY)
                        WpButton("Start over", {
                            scope.launch {
                                runCatching { client.startOver(bookId, display) }
                                    .onSuccess { page = null; note = "Starting from the beginning."; changed() }
                                    .onFailure { note = failure(it).message }
                            }
                        }, Modifier.weight(1f), icon = WpIcons.rotateCcw)
                    }
                } else if (m == null && loadFailed != null) {
                    WpText(loadFailed.orEmpty(), if (tv) 22f else 15f, c.text2, Modifier.fillMaxWidth())
                    WpButton("Try again", { loadFailed = null; attempt++ }, Modifier.fillMaxWidth().focusRequester(first))
                } else if (m == null) {
                    WpText("…", if (tv) 24f else 16f, c.text3)
                } else {
                    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (tv) 6.dp else 2.dp)) {
                        MenuRow(WpIcons.bookmark, if (m.next) "Remove from Up next" else "Add to Up next", Modifier.focusRequester(first)) {
                            change(next = !m.next, done = if (m.next) "Removed from Up next." else "Added to Up next on Home.")
                        }
                        MenuRow(WpIcons.check, if (m.finished) "Mark as not finished" else "Mark as finished") {
                            if (m.finished) change(finished = false, done = "Back in Continue reading.")
                            else model.open(Route.Finished(bookId, title))
                        }
                        MenuRow(WpIcons.eye, if (m.hidden) "Show on Home" else "Hide from Home") {
                            change(hidden = !m.hidden, done = if (m.hidden) "Back on Home." else "Hidden from Home. It stays in your library.")
                        }
                        // Kavita's lists change only from the reader's own devices, not a shared TV.
                        if (!display) MenuRow(WpIcons.list, "Add to list") { note = null; page = "lists" }
                        // Downloads per device: a TV reads from the server and keeps nothing.
                        if (!display) {
                            val saving = model.saved.saving[bookId]
                            when {
                                saving != null -> MenuRow(WpIcons.download, "Saving to this device, ${(saving * 100).toInt()}%") {}
                                model.saved.has(bookId) -> MenuRow(WpIcons.download, "Remove from this device") {
                                    model.saved.remove(bookId); note = "Removed from this device. It's still on your server."
                                }
                                else -> MenuRow(WpIcons.download, "Save to this device") {
                                    note = "Saving. You can close this menu."
                                    model.saveBook(bookId, title) { why -> note = why ?: "Saved. You can read it here without your server." }
                                }
                            }
                        }
                        tvsOn.forEach { t ->
                            MenuRow(WpIcons.tv, "Read on ${t.device}") {
                                scope.launch {
                                    runCatching { client.remoteCommand(t.deviceId, "open:$bookId") }
                                        .onSuccess { onClose(); model.open(Route.Remote(t.deviceId, t.device)) }
                                        .onFailure { e ->
                                            note = if (e is ApiException && e.code == "display_not_on") "${t.device} is off or asleep. Open WordPerch on it first."
                                                else failure(e).message
                                        }
                                }
                            }
                        }
                        if (!display) privacy?.let { policy ->
                            MenuRow(WpIcons.shieldCheck, if (policy.private) "Private book  ·  On" else "Keep this book private") {
                                if (!changingPrivacy) {
                                    changingPrivacy = true
                                    scope.launch {
                                        try {
                                            privacy = client.bookPrivacy(bookId, policy.copy(private = !policy.private))
                                            note = if (policy.private) "This book follows your usual privacy settings." else "This book will only use local models or sources."
                                        } catch (e: kotlinx.coroutines.CancellationException) { throw e }
                                        catch (_: Exception) { note = "Couldn’t change privacy. Reopen this menu to refresh." }
                                        finally { changingPrivacy = false }
                                    }
                                }
                            }
                        }
                        MenuRow(WpIcons.rotateCcw, "Start over") { note = null; page = "over" }
                        if (model.stack.lastOrNull() !is Route.Book) MenuRow(WpIcons.info, "Details") { onClose(); model.open(Route.Book(bookId, title)) }
                        MenuRow(WpIcons.messageCircle, "Report a problem with this book") { reporting = true }
                    }
                }
                note?.let { WpText(it, if (tv) 22f else 14f, c.text2, Modifier.fillMaxWidth()) }
            }
            if (!tv && !reporting && page == null) {
                WpButton("Done", onClose, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
            }
        }
    }
}

@Composable
private fun MenuRow(icon: WpIcon, label: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val lit = tv && i.focused
    val ink = if (lit) Color(0xFF0B0B0C) else c.text1
    Row(modifier.fillMaxWidth().height(if (tv) 72.dp else 52.dp).clip(RoundedCornerShape(if (tv) 16.dp else 12.dp)).wpTap(i, onClick)
        .background(if (lit) Color(0xFFF5F5F7) else Color.Transparent).padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        WpIconView(icon, if (tv) 26f else 19f, ink)
        WpText(label, if (tv) 26f else 17f, ink, Modifier.weight(1f), weight = FontWeight.Medium, maxLines = 1)
    }
}
