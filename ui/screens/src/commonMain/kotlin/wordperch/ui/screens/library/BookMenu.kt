package wordperch.ui.screens.library

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.clearText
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
import wordperch.client.bookLoans
import wordperch.client.endLoan
import wordperch.client.lend
import wordperch.client.renewLoan
import wordperch.ui.screens.setup.dateOf
import wordperch.client.BookMarks
import wordperch.client.FeedbackInput
import wordperch.client.ReadingListSummary
import wordperch.client.RemoteNow
import wordperch.ui.kit.BackLayer
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.DraftPrompt
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.rememberDraftGuard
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
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.failure
import wordperch.ui.screens.reader.MenuRow
import wordperch.ui.screens.settings.BookPrivacyControl
import wordperch.ui.screens.shortTyping

/*
 * A book's menu: queue it up next, mark it finished, hide it from Home, or tell the server's admin something is
 * wrong with it. The marks are the reader's own and follow them to every device.
 */

@Composable
internal fun BoxScope.BookMenu(model: AppModel, bookId: String, title: String, onClose: () -> Unit, changed: () -> Unit) {
    val c = wp.colors
    val screen = wordperch.ui.screens.screenPixels()
    val tv = wp.isTv
    val client = model.client ?: return
    val display = model.session is Session.Display
    val scope = rememberCoroutineScope()
    var marks by remember { mutableStateOf<BookMarks?>(null) }
    val readerId = (model.session as? Session.Reader)?.profile?.id
    var privacy by remember(client, readerId, bookId) { mutableStateOf<wordperch.study.BookPrivacy?>(null) }
    LaunchedEffect(client, readerId, bookId) {
        if (readerId != null) runCatching { client.intelligence(book = bookId, expectedReader = readerId) }.getOrNull()?.let {
            privacy = wordperch.study.BookPrivacy(it.bookRevision, it.bookPrivate)
        }
    }
    // Lending (#100): the reader's loan of this book, or the loans they made of it. A shared TV doesn't lend.
    var loans by remember { mutableStateOf<wordperch.client.BookLoans?>(null) }
    LaunchedEffect(bookId) { if (!display) loans = runCatching { client.bookLoans(bookId) }.getOrNull() }
    val borrowed = loans?.borrowed
    var reporting by remember { mutableStateOf(false) }
    // The menu's other pages: the reader's lists, or making sure about Start over.
    var page by remember { mutableStateOf<String?>(null) }
    var lists by remember { mutableStateOf<List<ReadingListSummary>?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    fun lending(done: String, action: suspend () -> Unit) {
        scope.launch {
            runCatching { action() }
                .onSuccess { note = done; changed() }
                .onFailure { e ->
                    note = when ((e as? ApiException)?.code) {
                        "borrower_has_book" -> "They can already open it."
                        "loan_age_limit" -> "It's outside their age limit."
                        "lending_off" -> "Your server's owner has turned lending off."
                        else -> failure(e).message
                    }
                }
        }
    }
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
    val frame = when { wp.isPhone -> Modifier.fillMaxWidth(); tv -> Modifier.width(720.dp).fillMaxHeight(); else -> Modifier.width(460.dp) }
    val report = rememberTextFieldState()
    LaunchedEffect(reporting) { if (!reporting) report.clearText() }
    WpModal(onClose) {
    // Inside the menu's own layer: each page of the menu is one Back step, and a written report asks before it is thrown away.
    BackLayer(active = page != null) { page = null }
    BackLayer(active = reporting) { reporting = false }
    val draft = rememberDraftGuard(reporting && report.text.isNotBlank())
    Box(frame) {
        WpSheet(when { reporting -> "Report a problem"; page == "lists" -> "Add to list"; page == "collections" -> "Add to collection"; page == "over" -> "Start over?"; page == "lend" -> if (borrowed != null) "Borrowed" else "Lend"; else -> title }, Modifier.fillMaxWidth().then(if (tv) Modifier.fillMaxHeight() else Modifier), editing = shortTyping()) {
            val scroll = rememberScrollState()
            LaunchedEffect(page, reporting) { scroll.scrollTo(0) }
            Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(scroll),
                verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
                val m = marks
                if (reporting) {
                    val text = report
                    DraftPrompt(draft, "Discard your report?", "Keep writing") { reporting = false }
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
                } else if (page == "collections") {
                    CollectionsMenu(model, bookId, { note = it }) { icon, label, isFirst, go ->
                        MenuRow(icon, label, if (isFirst) Modifier.focusRequester(first) else Modifier, go)
                    }
                    WpButton("Back", { page = null; note = null }, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
                } else if (page == "lend") {
                    val l = loans
                    val body = if (tv) 22f else 15f
                    if (l?.borrowed != null) {
                        val loan = l.borrowed!!
                        WpText("${loan.lender} lent you this book until ${dateOf(loan.dueAt)}. Your place, notes and highlights stay yours after you give it back.",
                            body, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.4f)
                        if (loan.canRenew) MenuRow(WpIcons.refreshCw, "Renew for 21 more days", Modifier.focusRequester(first)) {
                            lending("Renewed until ${dateOf(loan.dueAt + LOAN_SECONDS)}.") {
                                val renewed = client.renewLoan(loan.id); loans = l.copy(borrowed = renewed)
                            }
                        } else WpText("You've renewed it once already.", 13f, c.text3, Modifier.fillMaxWidth())
                        MenuRow(WpIcons.rotateCcw, "Give it back to ${loan.lender}", if (loan.canRenew) Modifier else Modifier.focusRequester(first)) {
                            lending("Given back.") { client.endLoan(loan.id); loans = l.copy(borrowed = null); page = null; onClose(); if ((model.stack.lastOrNull() as? Route.Book)?.id == bookId) model.back() }
                        }
                    } else if (l != null) {
                        WpText(if (l.enabled) "Lend it to someone in your household for 21 days. They read it here and can't download it. They can renew once and keep their own notes. You can ask for it back at any time."
                            else "Your server's owner has turned lending off.", body, c.text2, Modifier.fillMaxWidth(), lineHeight = 1.4f)
                        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            l.lent.forEachIndexed { i, loan ->
                                MenuRow(WpIcons.user, "Ask ${loan.borrower} for it back, due ${dateOf(loan.dueAt)}", if (i == 0) Modifier.focusRequester(first) else Modifier) {
                                    lending("Asked ${loan.borrower} for it back.") { client.endLoan(loan.id); loans = client.bookLoans(bookId) }
                                }
                            }
                            l.candidates.forEachIndexed { i, who ->
                                MenuRow(WpIcons.users, "Lend to ${who.name}", if (i == 0 && l.lent.isEmpty()) Modifier.focusRequester(first) else Modifier) {
                                    lending("Lent to ${who.name} until ${dateOf(nowSeconds() + LOAN_SECONDS)}.") { loans = client.lend(bookId, who.id) }
                                }
                            }
                            if (l.enabled && l.candidates.isEmpty() && l.lent.isEmpty()) WpText("There's no one else in your household to lend it to.", 15f, c.text3)
                        }
                    } else WpText("\u2026", 16f, c.text3)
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
                        // Collections (#135) change only from the reader's own devices too.
                        if (!display) MenuRow(WpIcons.libraryBig, "Add to collection") { note = null; page = "collections" }
                        loans?.let { l ->
                            if (l.borrowed != null) MenuRow(WpIcons.users, "Borrowed from ${l.borrowed!!.lender}") { note = null; page = "lend" }
                            else if (l.enabled || l.lent.isNotEmpty()) MenuRow(WpIcons.users, if (l.lent.isEmpty()) "Lend" else "Lent to ${l.lent.joinToString { it.borrower }}") { note = null; page = "lend" }
                        }
                        // Downloads per device: a TV reads from the server and keeps nothing.
                        if (!display && borrowed == null) {
                            val saving = model.saved.saving[bookId]
                            when {
                                saving != null -> MenuRow(WpIcons.download, "Keeping on this device, ${(saving * 100).toInt()}%") {}
                                model.saved.has(bookId) -> MenuRow(WpIcons.download, "Remove from this device") {
                                    note = if (model.saved.remove(bookId)) "Removed from this device. It's still on your server." else unsentPlace
                                }
                                // Saving a copy is a download; it's gone when the owner turned downloads off.
                                model.permissions.download -> MenuRow(WpIcons.download, "Keep on this device") {
                                    note = "Saving. You can close this menu."
                                    model.saveBook(bookId, title, screen) { why -> note = why ?: "Saved. You can read it here without your server." }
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
                        if (readerId != null && model.canAsk) privacy?.let { policy ->
                            BookPrivacyControl(client, readerId, bookId, policy) { privacy = it }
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
    } }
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

/** A loan's length and its one renewal, in seconds (#100). */
private const val LOAN_SECONDS = 21L * 24 * 3600

private fun nowSeconds(): Long = kotlin.time.Clock.System.now().epochSeconds
