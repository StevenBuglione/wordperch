package wordperch.ui.screens.library

import androidx.compose.foundation.background
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import wordperch.client.Inbox
import wordperch.client.InboxItem
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure

/*
 * The Inbox, as the prototype lays it out: news from the reader's server, newest first, grouped by when it
 * happened. Unread news carries a white dot; opening the Inbox marks it read. Each kind can be turned off in
 * Settings, Notifications.
 */

@OptIn(kotlin.time.ExperimentalTime::class)
private fun nowSeconds(): Long = kotlin.time.Clock.System.now().epochSeconds

private fun ago(at: Long, now: Long): String {
    val s = (now - at).coerceAtLeast(0)
    return when {
        s < 60 -> "Just now"
        s < 3600 -> "${s / 60} min ago"
        s < 86_400 -> "${s / 3600} h ago"
        s < 2 * 86_400 -> "Yesterday"
        else -> "${s / 86_400} days ago"
    }
}

private val filters = listOf("All", "Books", "Your server")
private fun InboxItem.shows(filter: Int) = when (filter) { 1 -> kind != "admin" && kind != "reply"; 2 -> kind == "admin" || kind == "reply"; else -> true }

/** The bell beside the account button, with a white dot when there is news. */
@Composable
internal fun InboxButton(model: AppModel, modifier: Modifier = Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    val tv = wp.isTv
    val lit = tv && i.focused
    val client = model.client
    LaunchedEffect(client, model.route) {
        val display = model.session is Session.Display
        client?.let { runCatching { it.inbox(display) }.getOrNull()?.let { box ->
            model.inboxUnread = box.unread
            if (!display) model.alerts.raise(box.items, model.route is Route.Reader)
        } }
    }
    val size = when { tv -> 56; wp.isPhone -> 34; else -> 36 }
    val unread = model.inboxUnread
    // When the TV's Inbox closes, the remote comes back to the bell it was opened from.
    val bell = remember { androidx.compose.ui.focus.FocusRequester() }
    var wasOpen by remember { mutableStateOf(false) }
    LaunchedEffect(model.tvInbox) {
        if (wasOpen && !model.tvInbox) runCatching { bell.requestFocus() }
        wasOpen = model.tvInbox
    }
    Box(modifier.size(size.dp)) {
        // The name sits on the control itself, so a screen reader announces "Inbox, button".
        Box(Modifier.size(size.dp).focusRequester(bell).clip(CircleShape).semantics(mergeDescendants = true) {
            contentDescription = if (unread > 0) "Inbox, $unread new" else "Inbox"; role = androidx.compose.ui.semantics.Role.Button
        }.wpTap(i, { if (tv) model.tvInbox = true else model.tab("inbox") }).background(if (lit) c.primary else c.avatar),
            contentAlignment = Alignment.Center) {
            WpIconView(WpIcons.bell, if (tv) 26f else 17f, if (lit) c.textOnPrimary else c.text1)
        }
        if (unread > 0) Box(Modifier.align(Alignment.TopEnd).size(if (tv) 14.dp else 9.dp).clip(CircleShape).background(Color.White))
    }
}

@Composable
fun InboxScreen(model: AppModel) {
    val c = wp.colors
    val tv = wp.isTv
    val phone = wp.isPhone
    val client = model.client
    val display = model.session is Session.Display
    var inbox by remember { mutableStateOf<Inbox?>(null) }
    var failed by remember { mutableStateOf<Load.Failed?>(null) }
    var filter by remember { mutableIntStateOf(0) }
    var round by remember { mutableIntStateOf(0) }
    LaunchedEffect(client, round) {
        val cl = client ?: return@LaunchedEffect
        failed = null
        runCatching { cl.inbox(display) }
            .onSuccess {
                inbox = it
                // The dots stay for this visit; next time they are read.
                if (it.unread > 0) runCatching { cl.inboxSeen(display) }
                model.inboxUnread = 0
            }
            .onFailure { failed = failure(it) }
    }
    val now = remember(inbox) { nowSeconds() }
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(
            start = if (tv) 90.dp else if (phone) 20.dp else 40.dp, end = if (tv) 90.dp else if (phone) 20.dp else 40.dp,
            top = if (tv) 70.dp else if (phone) 2.dp else 80.dp, bottom = if (wp.isPhone) 30.dp else 60.dp,
        ),
        verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 14.dp),
    ) {
        if (phone) {
            val back = rememberInteraction()
            Row(Modifier.height(44.dp).wpTap(back, { model.tab("home") }), horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically) {
                WpIconView(WpIcons.chevronLeft, 20f, c.text1)
                WpText("Home", 17f, c.text1)
            }
        }
        WpText("Inbox", if (tv) 56f else if (phone) 34f else 30f, c.text1, Modifier.semantics { heading() },
            weight = if (phone || tv) FontWeight.Bold else FontWeight.SemiBold, letterSpacing = if (tv) -1f else -0.5f)
        Box(Modifier.then(if (phone) Modifier.fillMaxWidth() else Modifier.width(if (tv) 640.dp else 420.dp))) {
            WpSegmented(filters, filter, { filter = it }, Modifier.fillMaxWidth())
        }
        val list = inbox
        when {
            failed != null -> Failed(model, failed!!, { round++ })
            list == null -> Skeletons(5)
            else -> {
                val shown = list.items.filter { it.shows(filter) }
                if (shown.isEmpty()) Box(Modifier.fillMaxWidth().padding(top = if (tv) 80.dp else 40.dp), contentAlignment = Alignment.Center) {
                    WpStateBlock(WpIcons.bell, "Nothing new",
                        "New books, X-Ray guides and answers from your server's admin show up here. Choose what reaches you in Settings, Notifications.")
                }
                val groups = shown.groupBy { item ->
                    when { now - item.at < 86_400 -> "Today"; now - item.at < 7 * 86_400 -> "This week"; else -> "Earlier" }
                }
                val split = !phone && !tv && shown.isNotEmpty()
                var preview by remember(inbox, filter) { mutableStateOf(shown.firstOrNull()) }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(32.dp)) {
                    Column(if (split) Modifier.weight(0.44f) else Modifier.widthIn(max = if (tv) 1240.dp else 760.dp),
                        verticalArrangement = Arrangement.spacedBy(if (tv) 8.dp else 4.dp)) {
                        for ((label, items) in groups) {
                            WpText(label, if (tv) 24f else 13f, c.text3, Modifier.padding(top = if (tv) 10.dp else 6.dp, bottom = 4.dp).semantics { heading() },
                                weight = FontWeight.SemiBold)
                            items.forEach { item ->
                                InboxRow(model, item, now, selected = split && preview == item,
                                    preview = if (split) ({ preview = item }) else null)
                            }
                        }
                    }
                    if (split) preview?.let { item ->
                        Column(Modifier.weight(0.56f).widthIn(max = 700.dp).clip(RoundedCornerShape(24.dp)).background(c.raised)
                            .padding(28.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                            WpText(ago(item.at, now), 14f, c.text3)
                            WpText(item.title, 27f, c.text1, weight = FontWeight.SemiBold)
                            WpText(item.body, 18f, c.text2, lineHeight = 1.45f)
                            val book = item.bookId
                            if (item.kind == "draft") WpButton("Finish note", {
                                model.open(Route.FinishNote(item.id.removePrefix("draft-")))
                            }, icon = WpIcons.notebookPen)
                            else if (book != null) WpButton("View book", { model.open(Route.Book(book, "")) }, icon = WpIcons.bookOpen)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun InboxRow(model: AppModel, item: InboxItem, now: Long, selected: Boolean = false,
                     preview: (() -> Unit)? = null, onOpen: () -> Unit = {}) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val lit = tv && i.focused
    val book = item.bookId
    if (preview != null) LaunchedEffect(i.focused, i.hovered) { if (i.focused || i.hovered) preview() }
    // A note started on the TV opens to be finished; other news opens its book.
    val open = if (item.kind == "draft" && !wp.isTv) ({ onOpen(); model.open(Route.FinishNote(item.id.removePrefix("draft-"))) })
        else book?.let { { onOpen(); model.open(Route.Book(it, "")) } }
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 20.dp else 12.dp))
            .then(if (open != null || tv || preview != null) Modifier.wpTap(i, open ?: preview ?: {}) else Modifier)
            .background(when { lit -> c.primary; selected -> c.selected; else -> Color.Transparent })
            .padding(horizontal = if (tv) 20.dp else if (preview != null) 14.dp else 0.dp, vertical = if (tv) 16.dp else 10.dp),
        horizontalArrangement = Arrangement.spacedBy(if (tv) 22.dp else 14.dp), verticalAlignment = Alignment.Top,
    ) {
        val lead = if (tv) 64.dp else 40.dp
        if (book != null && item.kind != "xray" && item.kind != "reply") {
            WpCover(item.title, dimensions = DpSize(lead, lead * 1.5f), radius = 4.dp) { CoverArt(model, book) }
        } else {
            Box(Modifier.size(lead).clip(RoundedCornerShape(if (tv) 14.dp else 10.dp)).background(if (lit) Color(0x140B0B0C) else c.fill2),
                contentAlignment = Alignment.Center) {
                // A reply that waits for a chapter shows a lock: nothing of it is on screen yet.
                WpIconView(when { item.waitsFor != null -> WpIcons.lock; item.kind == "xray" -> WpIcons.scanText; item.kind == "reply" -> WpIcons.messageCircle; item.kind == "draft" -> WpIcons.notebookPen; else -> WpIcons.server },
                    if (tv) 30f else 19f, if (lit) Color(0xFF0B0B0C) else c.text1)
            }
        }
        if (item.unread) Box(Modifier.padding(top = if (tv) 10.dp else 6.dp).size(if (tv) 12.dp else 8.dp).clip(CircleShape)
            .background(if (lit) Color(0xFF0B0B0C) else c.text1))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(if (tv) 6.dp else 3.dp)) {
            WpText(item.title, if (tv) 28f else 16f, if (lit) Color(0xFF0B0B0C) else c.text1, weight = FontWeight.SemiBold, maxLines = 2)
            val quoted = (item.kind == "admin" || item.kind == "reply") && item.waitsFor == null
            WpText(item.body, if (tv) 22f else 14f, if (lit) Color(0x990B0B0C) else c.text2, maxLines = if (preview == null && quoted) Int.MAX_VALUE else 2,
                book = quoted, italic = item.kind == "admin")
            WpText(ago(item.at, now), if (tv) 20f else 13f, if (lit) Color(0x990B0B0C) else c.text3)
        }
    }
}

/**
 * The TV's Inbox: a panel over the screen, under the bell, with the newest few items. Select on a book
 * opens it; Back closes the panel and leaves the remote where it was. Everything is in Settings too.
 */
@Composable
internal fun TvInboxPopover(model: AppModel) {
    val c = wp.colors
    val client = model.client
    var inbox by remember { mutableStateOf<Inbox?>(null) }
    var failed by remember { mutableStateOf<Load.Failed?>(null) }
    var attempt by remember { mutableIntStateOf(0) }
    val first = remember { androidx.compose.ui.focus.FocusRequester() }
    LaunchedEffect(client, attempt) {
        val cl = client ?: return@LaunchedEffect
        failed = null
        runCatching { cl.inbox(display = true) }
            .onSuccess { inbox = it; if (it.unread > 0) runCatching { cl.inboxSeen(display = true) }; model.inboxUnread = 0 }
            .onFailure { failed = failure(it) }
    }
    val now = remember(inbox) { nowSeconds() }
    wordperch.ui.kit.WpModal({ model.tvInbox = false }) {
        Column(
            Modifier.align(Alignment.TopEnd).padding(top = 130.dp, end = 90.dp).width(760.dp)
                .clip(RoundedCornerShape(28.dp)).background(c.raised).padding(28.dp)
                .focusGroup(),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                WpText("Inbox", 34f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.Bold)
                WpText("Back to close", 20f, c.text3)
            }
            val list = inbox
            // Every state holds the remote's focus, so the panel never opens without a visible target.
            when {
                failed != null -> {
                    WpText(failed!!.message, 22f, c.text2)
                    WpButton("Try again", { attempt++ }, Modifier.focusRequester(first))
                }
                list == null -> {
                    Skeletons(3)
                    WpButton("Close", { model.tvInbox = false }, Modifier.focusRequester(first), kind = ButtonKind.SECONDARY)
                }
                list.items.isEmpty() -> {
                    WpStateBlock(WpIcons.bell, "Nothing new", "New books, X-Ray guides and answers from your server's admin show up here.")
                    WpButton("Close", { model.tvInbox = false }, Modifier.focusRequester(first), kind = ButtonKind.SECONDARY)
                }
                else -> list.items.take(5).forEachIndexed { n, item ->
                    Box(if (n == 0) Modifier.focusRequester(first) else Modifier) { InboxRow(model, item, now, onOpen = { model.tvInbox = false }) }
                }
            }
            if ((inbox?.items?.size ?: 0) > 5) WpButton("See all ${inbox!!.items.size}", { model.tvInbox = false; model.tab("inbox") }, kind = ButtonKind.SECONDARY)
        }
    }
    // Focus follows the panel from loading to its result, or to the failure and back again.
    LaunchedEffect(inbox, failed, attempt) { runCatching { first.requestFocus() } }
}
