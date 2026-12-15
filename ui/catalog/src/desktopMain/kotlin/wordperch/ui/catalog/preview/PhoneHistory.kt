package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

private val folder = WpIcon("section", listOf("M3 5q0-1 1-1h5l3 3h8q1 0 1 1v11q0 1-1 1H4q-1 0-1-1Z"))
private val writeChat = WpIcon("write-chat", listOf("M12 4H5Q3 4 3 6V19Q3 21 5 21H18Q20 21 20 19V12","M9 15l1-4L19 2l3 3-9 9Z"))

/** User-written titles may be any length. Preserve the complete accessible name on a single-line row. */
@Composable
internal fun ThreadTitle(text: String, size: Int, weight: FontWeight = FontWeight.Normal,
                         modifier: Modifier = Modifier, color: Color = ink) {
    BasicText(text, modifier, style = TextStyle(color, size.sp, fontFamily = wp.ui, fontWeight = weight),
        maxLines = 1, overflow = TextOverflow.Ellipsis)
}

@Composable
internal fun PhoneChatList(c: Conversation, modifier: Modifier) {
    val j = c.journey
    val results = j.matchingChats(j.chatQuery.text)
    val filter = j.pick("chatFilter")
    val heading = listOf("Recent chats", "In this book", "Study", "Archived")[filter]
    val inner = if (view.short) 2.dp else 8.dp
    val label = if (view.short) 16f else 17f
    Column(modifier.fadeEnd(chatPaper).verticalScroll(rememberScrollState()).padding(horizontal = inner)
        .padding(top = if (view.short) 2.dp else 10.dp, bottom = 12.dp)) {
        WpText("Ask", 33f, ink, weight = FontWeight.Medium, book = true)
        Spacer(Modifier.height(if (view.short) 13.dp else 31.dp))
        Row(Modifier.fillMaxWidth().action("Reading context", shape) { c.panel = Panel.SCOPE }.padding(vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            if (c.scope != "No book") Jacket(j.book, if (view.short) 32 else 50)
            else WpIconView(WpIcons.library, 28f, gold)
            Column(Modifier.weight(1f)) {
                ThreadTitle(if (c.scope == "No book") "Your library" else titles[j.book], 21, FontWeight.SemiBold)
                ThreadTitle(c.scope, 15, modifier = Modifier.padding(top = 5.dp), color = gold)
            }
            WpIconView(WpIcons.chevronDown, 19f, ink)
        }
        Spacer(Modifier.height(if (view.short) 10.dp else 23.dp))
        if (filter == 0) AskStarters(c)
        WpText(heading, label, chatMuted, Modifier.padding(bottom = 12.dp))
        if (c.lab.parked) Link(WpIcons.messageCircle, "Continue book chat", false) {
            j.away = true
            c.surface = Surface.CHAT
            c.resumeDiscussion()
        }
        if (results.isEmpty()) {
            WpText("No conversations here yet.", 17f, ink, Modifier.padding(vertical = 10.dp))
            Link(WpIcons.list, "Sort and filter") { c.panel = Panel.FILTERS }
        }
        results.forEach { i ->
            val title = j.history[i]
            val detail = when {
                j.enabled("Pin $i") -> "Pinned"
                i == j.recentThread -> "Just now"
                i < 2 -> "Today"
                else -> "Yesterday"
            }
            val unread = j.enabled("unread$i")
            Row(Modifier.fillMaxWidth().heightIn(min = 76.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f).action(title, shape) { c.openSession(i) }.padding(vertical = 10.dp)) {
                    ThreadTitle(title, 18, if (unread) FontWeight.SemiBold else FontWeight.Normal)
                    ThreadTitle("$BOOK  ·  $detail", 15, modifier = Modifier.padding(top = 4.dp), color = chatMuted)
                }
                Box(Modifier.size(44.dp).action("Options for $title") {
                    j.thread = i
                    c.visit(MANAGE_CHAT)
                }, Alignment.CenterEnd) {
                    if (unread) Spacer(Modifier.size(10.dp).background(Color(0xff4794ef), pill))
                    else WpIconView(WpIcons.ellipsis, 19f, chatMuted)
                }
            }
        }
    }
}

@Composable
internal fun PhoneHistory(c: Conversation, modifier: Modifier) {
    val j = c.journey
    val query = rememberTextFieldState()
    val focus = remember { FocusRequester() }
    val close = remember { FocusRequester() }
    val short = view.short
    val gutter = if (short) 16.dp else 23.dp
    LaunchedEffect(c.panel, c.focusSearch) {
        if (c.panel == Panel.HISTORY) {
            if (c.focusSearch) focus.requestFocus() else close.requestFocus()
        }
    }
    Column(modifier.focusProperties { onExit = { cancelFocusChange() } }.focusGroup()
        .padding(start = view.side.dp, top = view.top.dp, bottom = view.bottom.dp)
        .padding(horizontal = gutter)) {
        Row(Modifier.fillMaxWidth().height(if (short) 54.dp else 62.dp), verticalAlignment = Alignment.CenterVertically) {
            WpText("Chats", 26f, ink, Modifier.weight(1f), FontWeight.SemiBold, book = true)
            Box(Modifier.focusRequester(close).size(44.dp).action("Close history") { c.panel = null }
                .phoneGlass(), Alignment.Center) { WpIconView(WpIcons.x, 19f, ink) }
        }
        Column(Modifier.weight(1f).fillMaxWidth().fadeEnd(chatPaper).verticalScroll(rememberScrollState())) {
            if (query.text.isEmpty()) {
                WpText("Sections", 18f, chatMuted, Modifier.padding(top = 11.dp, bottom = 12.dp), FontWeight.Medium)
                listOf(0 to "All chats", 2 to "Study sessions", 3 to "Archived").forEach { (id, name) ->
                    Row(Modifier.fillMaxWidth().height(54.dp).action(name, shape) {
                        j.choose("chatFilter", id)
                        if (id == 0) {
                            j.choose("accountFilter", 0)
                            if (j.enabled("With study cards")) j.toggle("With study cards")
                        }
                        c.phoneTab(CHATS)
                    }, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(17.dp)) {
                        WpIconView(folder, 24f, chatMuted)
                        ThreadTitle(name, 20)
                    }
                }
            }
            WpText(if (query.text.isEmpty()) "Recents" else "Search results", 18f, chatMuted,
                Modifier.padding(top = 26.dp, bottom = 11.dp), FontWeight.Medium)
            val matches = j.matchingChats(query.text)
            if (matches.isEmpty()) WpText("No matching chats", 17f, chatMuted, Modifier.padding(vertical = 10.dp))
            matches.forEach { i ->
                Row(Modifier.fillMaxWidth().height(48.dp).action(j.history[i], shape) { c.openSession(i) },
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    ThreadTitle(j.history[i], 20, modifier = Modifier.weight(1f))
                    if (j.enabled("unread$i")) Spacer(Modifier.size(10.dp).background(Color(0xff4794ef), pill))
                    else if (j.enabled("Pin $i")) WpIconView(WpIcons.star, 17f, chatMuted)
                }
            }
        }
        Row(Modifier.fillMaxWidth().height(58.dp), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(Modifier.size(46.dp).action("Settings") { c.visit(SETTINGS) }.phoneGlass(), Alignment.Center) {
                WpIconView(WpIcons.settings, 21f, ink)
            }
            BasicTextField(query, Modifier.weight(1f).focusRequester(focus).height(48.dp)
                .semantics { contentDescription = "Search chats" }.phoneGlass().padding(horizontal = 14.dp),
                lineLimits = TextFieldLineLimits.SingleLine,
                textStyle = TextStyle(ink, 18.sp, fontFamily = wp.ui), cursorBrush = SolidColor(gold),
                decorator = { field ->
                    Box(contentAlignment = Alignment.CenterStart) {
                        if (query.text.isEmpty()) WpText("Search", 19f, chatMuted)
                        field()
                    }
                })
            Button(writeChat, "New chat", solid = true, size = 47) { c.discuss() }
        }
    }
}
