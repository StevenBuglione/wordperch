package wordperch.ui.screens.ai

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import wordperch.study.AiThread
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Route
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.ai_chat_more
import wordperch.ui.screens.resources.ai_chats_empty_body
import wordperch.ui.screens.resources.ai_chats_empty_title
import wordperch.ui.screens.resources.ai_delete_chat
import wordperch.ui.screens.resources.ai_group_earlier
import wordperch.ui.screens.resources.ai_group_pinned
import wordperch.ui.screens.resources.ai_group_this_week
import wordperch.ui.screens.resources.ai_group_today
import wordperch.ui.screens.resources.ai_group_yesterday
import wordperch.ui.screens.resources.ai_new_chat
import wordperch.ui.screens.resources.ai_pin
import wordperch.ui.screens.resources.ai_unpin
import wordperch.ui.screens.resources.app_tab_chats

/**
 * Chats (#211): every conversation the reader has had, whichever feature started it, newest first with pinned ones on
 * top, as ChatGPT and Claude list theirs. A chat being written says so on its row.
 */
@Composable
internal fun ChatsScreen(model: AppModel) {
    val c = wp.colors
    val tv = wp.isTv
    val chats = model.aiChats
    val threads by remember(chats) { chats?.threads ?: MutableStateFlow(emptyList()) }.collectAsState()
    val tasks by remember(model.aiActivity) { model.aiActivity?.tasks ?: MutableStateFlow(emptyList()) }.collectAsState()
    val byId = remember(tasks) { tasks.associateBy { it.id } }
    var now by remember { mutableLongStateOf(epochMillis()) }
    val live = threads.any { it.liveTask != null }
    LaunchedEffect(live) { while (live) { now = epochMillis(); delay(1000) } }
    var menu by remember { mutableStateOf<AiThread?>(null) }
    val scope = rememberCoroutineScope()
    val groups = remember(threads, now / 3_600_000) { threads.ordered().grouped(now) }
    val pad = when { tv -> 90.dp; wp.isPhone -> 16.dp; else -> 40.dp }
    Column(Modifier.fillMaxSize().background(c.canvas), horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.widthIn(max = if (tv) 1740.dp else 760.dp).fillMaxWidth().padding(start = pad, end = pad, bottom = if (tv) 12.dp else 8.dp,
                // Below the navigation that tablets, the web and the TV keep at the top, as Notes sits.
                top = if (wp.isPhone) 18.dp else wordperch.ui.screens.library.pageTop() + if (tv) 6.dp else 16.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            WpText(stringResource(Res.string.app_tab_chats), if (tv) 58f else if (wp.isPhone) 34f else 40f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.Bold)
            // Elsewhere the navigation row already holds the indicator.
            if (wp.isPhone) AiIndicator(model)
            NewChat { model.open(Route.Chat()) }
        }
        if (groups.isEmpty()) {
            Column(Modifier.widthIn(max = 760.dp).fillMaxWidth().padding(horizontal = pad, vertical = 32.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WpText(stringResource(Res.string.ai_chats_empty_title), if (tv) 32f else 20f, c.text1, weight = FontWeight.SemiBold)
                WpText(stringResource(Res.string.ai_chats_empty_body),
                    if (tv) 24f else 15f, c.text2)
            }
            return
        }
        LazyColumn(Modifier.widthIn(max = if (tv) 1740.dp else 760.dp).fillMaxWidth().weight(1f),
            contentPadding = PaddingValues(start = pad, end = pad, bottom = 24.dp)) {
            for ((label, rows) in groups) {
                item("h-$label") {
                    WpText(label, if (tv) 22f else 13f, c.text3, Modifier.padding(top = if (tv) 24.dp else 16.dp, bottom = 6.dp, start = 4.dp)
                        .semantics { heading() }, weight = FontWeight.SemiBold)
                }
                for (t in rows) item(t.id) {
                    ThreadRow(t, t.liveTask?.let(byId::get), now, onOpen = { model.open(Route.Chat(t.id)) },
                        onMenu = if (tv) null else ({ menu = t }))
                }
            }
        }
    }
    menu?.let { t ->
        ThreadMenu(t, onClose = { menu = null },
            onPin = { menu = null; scope.launch { runCatching { chats?.pin(t.id, !t.pinned) } } },
            onDelete = { menu = null; scope.launch { runCatching { chats?.delete(t.id) } } })
    }
}

/** Pinned, then Today, Yesterday, This week and Earlier, by the last turn. */
internal fun List<AiThread>.grouped(now: Long): List<Pair<String, List<AiThread>>> {
    val day = 86_400_000L
    val startOfToday = now - now % day
    fun label(t: AiThread) = tr(when {
        t.pinned -> Res.string.ai_group_pinned
        t.updatedAt >= startOfToday -> Res.string.ai_group_today
        t.updatedAt >= startOfToday - day -> Res.string.ai_group_yesterday
        t.updatedAt >= startOfToday - 6 * day -> Res.string.ai_group_this_week
        else -> Res.string.ai_group_earlier
    })
    return groupBy(::label).toList()
}

@Composable
private fun ThreadRow(t: AiThread, live: wordperch.study.AiTask?, now: Long, onOpen: () -> Unit, onMenu: (() -> Unit)?) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val lit = tv && i.focused
    val (line, tone) = threadLine(t.mode, live, t.preview, now)
    val running = t.liveTask != null
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 24.dp else 14.dp)).wpTap(i, onOpen)
        .background(if (lit) c.primary else if (i.hovered || i.focused) c.fill2 else Color.Transparent)
        .padding(horizontal = if (tv) 28.dp else 12.dp, vertical = if (tv) 20.dp else 12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 12.dp)) {
        val ink = if (lit) c.textOnPrimary else c.text1
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (running) Spinner(if (tv) 22f else 14f, if (lit) ink else c.text2)
                WpText(t.title, if (tv) 30f else 17f, ink, Modifier.weight(1f, fill = false), weight = FontWeight.SemiBold, maxLines = 1)
            }
            WpText(line, if (tv) 24f else 14f, when {
                lit -> ink
                tone == Tone.WAITING -> c.accent("amber") ?: c.text2
                else -> c.text2
            }, maxLines = 1)
            // A phone has no room beside the title: the book goes under it.
            if (wp.isPhone) t.bookTitle?.let { WpText(it, 13f, c.text3, maxLines = 1) }
        }
        if (!wp.isPhone) t.bookTitle?.let { WpText(it, if (tv) 24f else 13f, if (lit) ink else c.text3, Modifier.widthIn(max = if (tv) 360.dp else 200.dp), maxLines = 1) }
        if (onMenu != null) {
            val m = rememberInteraction()
            val more = stringResource(Res.string.ai_chat_more, t.title)
            Box(Modifier.size(36.dp).clip(CircleShape).semantics { contentDescription = more }.wpTap(m, onMenu)
                .background(if (m.focused || m.hovered) c.selected else Color.Transparent), contentAlignment = Alignment.Center) {
                WpIconView(WpIcons.ellipsis, 18f, c.text2)
            }
        }
    }
}

@Composable
private fun NewChat(onClick: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val lit = tv && i.focused
    val label = stringResource(Res.string.ai_new_chat)
    Row(Modifier.clip(CircleShape).semantics { contentDescription = label }.wpTap(i, onClick)
        .background(if (lit) c.primary else c.control).padding(horizontal = if (tv) 26.dp else 14.dp, vertical = if (tv) 14.dp else 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        val ink = if (lit) c.textOnPrimary else c.text1
        WpIconView(WpIcons.penLine, if (tv) 24f else 16f, ink)
        WpText(label, if (tv) 26f else 15f, ink, weight = FontWeight.SemiBold, maxLines = 1)
    }
}

@Composable
private fun ThreadMenu(t: AiThread, onClose: () -> Unit, onPin: () -> Unit, onDelete: () -> Unit) {
    WpModal(onClose) {
        Box(if (wp.isPhone) Modifier.fillMaxWidth() else Modifier.widthIn(max = 420.dp)) {
            WpSheet(t.title, Modifier.fillMaxWidth()) {
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    MenuRow(WpIcons.mapPin, stringResource(if (t.pinned) Res.string.ai_unpin else Res.string.ai_pin), wp.colors.text1, onPin)
                    MenuRow(WpIcons.x, stringResource(Res.string.ai_delete_chat), wp.colors.error, onDelete)
                }
            }
        }
    }
}

@Composable
private fun MenuRow(icon: WpIcon, label: String, ink: Color, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).wpTap(i, onClick)
        .background(if (i.hovered || i.focused) c.fill2 else Color.Transparent).padding(12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        WpIconView(icon, 18f, ink)
        WpText(label, 16f, ink, weight = FontWeight.Medium)
    }
}
