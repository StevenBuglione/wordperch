package wordperch.ui.screens

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.NavTab
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.pullToDismiss
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpGlass
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.library.positionCaption
import wordperch.ui.screens.reader.PlayerGlyph
import wordperch.ui.screens.reader.slideSelection
import wordperch.ui.screens.settings.Appearance
import wordperch.ui.tokens.Motion
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.app_ask_about_book
import wordperch.ui.screens.resources.app_now_reading
import wordperch.ui.screens.resources.app_resume_book
import wordperch.ui.screens.resources.app_settings
import wordperch.ui.screens.resources.app_tab_ask
import wordperch.ui.screens.resources.app_tab_authors
import wordperch.ui.screens.resources.app_tab_home
import wordperch.ui.screens.resources.app_tab_library
import wordperch.ui.screens.resources.app_tab_notes
import wordperch.ui.screens.resources.app_tab_search
import wordperch.ui.screens.resources.app_tab_series
import wordperch.ui.screens.resources.app_tab_chats
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr

/**
 * The primary destinations, in one bar: Home, Library, Chats where the reader can ask (#211), and Notebook. Search is in
 * the Library's header, and lights Library while it's open.
 */
internal fun Appearance.destinations(phone: Boolean, chats: Boolean = false): List<NavTab> {
    // An order saved before Chats existed keeps Chats where it belongs, just before Notebook.
    val order = if (order.isEmpty() || "chats" in order) order else order.flatMap { if (it == "notebook") listOf("chats", it) else listOf(it) }
    return buildList {
        add(NavTab("home", tr(Res.string.app_tab_home), WpIcons.house))
        add(NavTab("library", tr(Res.string.app_tab_library), WpIcons.bookOpen))
        if (!phone && libraryTabs) {
            add(NavTab("series", tr(Res.string.app_tab_series), WpIcons.layoutGrid))
            add(NavTab("authors", tr(Res.string.app_tab_authors), WpIcons.users))
        }
        if (chats) add(NavTab("chats", tr(Res.string.app_tab_chats), WpIcons.messageCircle))
        add(NavTab("notebook", tr(Res.string.app_tab_notes), WpIcons.notebookPen))
    }.sortedBy { tab -> order.indexOf(tab.id).takeIf { it >= 0 } ?: Int.MAX_VALUE }
}

/** The bar's tab a screen lights: Search is part of the Library (#211). */
internal fun navTab(tab: String): String = if (tab == "search") "library" else tab

/** Whether the bar shows Chats: the reader can ask, and their server keeps conversations (#211). */
internal val AppModel.hasChats: Boolean get() = canAsk && aiChats != null

/** Preserve hidden destinations when reordering a narrower browser window. */
internal fun Appearance.moveTab(phone: Boolean, index: Int, direction: Int, chats: Boolean = false): Appearance {
    val visible = destinations(phone, chats)
    val target = index + direction
    if (direction == 0 || index !in visible.indices || target !in visible.indices) return this
    val ids = visible.map { it.id }.toMutableList()
    ids.add(target, ids.removeAt(index))
    val ordered = ids.iterator()
    return copy(order = copy(libraryTabs = true).destinations(false, chats = true).map {
        if (it.id in ids) ordered.next() else it.id
    })
}

/** The dock follows the thumb. An optional resume row shares the same glass as the destinations. */
@Composable
internal fun BoxScope.PhoneNavigation(model: AppModel, tab: String, safe: WindowInsets, focus: Modifier, show: Boolean, dismiss: () -> Unit) {
    val c = wp.colors
    val book = model.nowReading
    val detail = model.route !is Route.Home
    val style = model.style.value
    if (LocalShortPhone.current) {
        val tabs = style.destinations(true, model.hasChats)
        Column(Modifier.align(Alignment.CenterStart).windowInsetsPadding(safe).padding(start = 6.dp)
            .then(focus).wpGlass(RoundedCornerShape(32.dp)).padding(5.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(4.dp)) {
            for (item in tabs) {
                val active = item.id == navTab(tab)
                val interaction = rememberInteraction()
                Column(Modifier.width(60.dp).height(if (style.labels) 56.dp else 48.dp)
                    .semantics { selected = active; if (!style.labels) contentDescription = item.label }
                    .clip(RoundedCornerShape(26.dp)).wpTap(interaction, { model.tab(item.id) }, role = Role.Tab)
                    .background(if (active || interaction.focused) c.selected else Color.Transparent),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically)) {
                    WpIconView(item.icon, 21f, if (active) c.text1 else c.text2)
                    if (style.labels) WpText(item.label, 11f, if (active) c.text1 else c.text2, maxLines = 1)
                }
            }
        }
        return
    }
    val resume = style.resume && !detail && (model.homeScrolled && tab == "home" || tab == "library")
    LaunchedEffect(model.client, resume) {
        if (resume && book == null && model.session is Session.Reader) {
            val home = runCatching { model.client?.home() }.getOrNull() ?: return@LaunchedEffect
            model.nowReading = home.featured?.takeIf { it.progressPercent in 1..99 } ?: home.reading.firstOrNull()
            if (model.lastBook == null) model.nowReading?.let { model.lastBook = it.id to it.title }
        }
    }
    BoxWithConstraints(Modifier.align(Alignment.BottomCenter).fillMaxWidth()) {
        Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(if (show) 169.dp else 80.dp).background(
            Brush.verticalGradient(0f to c.canvas.copy(alpha = 0f), 0.64f to c.canvas.copy(alpha = 0.84f), 0.91f to c.canvas, 1f to c.canvas)))
        val frame = Modifier.align(Alignment.BottomCenter).windowInsetsPadding(safe).widthIn(max = 464.dp)
            .fillMaxWidth().padding(horizontal = 14.dp, vertical = 6.dp).then(focus)
            .wpGlass(RoundedCornerShape(if (style.labels) 34.dp else 29.dp))
            .background(c.canvas.copy(alpha = 0.12f), RoundedCornerShape(if (style.labels) 34.dp else 29.dp))
        val mini: @Composable (Modifier) -> Unit = { area ->
            if (book != null) {
                val open = { model.open(Route.Reader(book.id, book.title)) }
                Row(area.pullToDismiss(dismiss).padding(start = 17.dp, end = 10.dp, top = 9.dp, bottom = 7.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(Modifier.weight(1f).wpTap(rememberInteraction(), open),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        WpCover(book.title, dimensions = DpSize(32.dp, 48.dp), radius = 5.dp) { CoverArt(model, book.id) }
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            WpText(book.title, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                            WpText(positionCaption(book) ?: stringResource(Res.string.app_now_reading), 12f, c.text2, maxLines = 1)
                            Box(Modifier.fillMaxWidth().height(2.dp).background(c.fill2)) {
                                Box(Modifier.fillMaxWidth((book.progressPercent / 100f).coerceIn(0f, 1f)).height(2.dp).background(c.position))
                            }
                        }
                    }
                    DockButton(WpIcons.play, stringResource(Res.string.app_resume_book, book.title), open)
                    if (style.ask && model.canAsk) DockButton(if (model.platform.canListen) WpIcons.mic else WpIcons.sparkles, stringResource(Res.string.app_ask_about_book, book.title), { model.lastBook = book.id to book.title; model.voice() })
                }
            }
        }
        val navigation: @Composable (Modifier) -> Unit = { area ->
            PhoneTabBar(style, tab, model::tab, area, model.hasChats)
        }
        Column(frame) {
            val still = wp.reduceMotion
            androidx.compose.animation.AnimatedVisibility(show,
                enter = if (still) androidx.compose.animation.EnterTransition.None else androidx.compose.animation.expandVertically(expandFrom = Alignment.Bottom) + androidx.compose.animation.fadeIn(),
                exit = if (still) androidx.compose.animation.ExitTransition.None else androidx.compose.animation.shrinkVertically(shrinkTowards = Alignment.Bottom) + androidx.compose.animation.fadeOut()
            ) {
                Column {
                    mini(Modifier.fillMaxWidth())
                    Box(Modifier.padding(horizontal = 21.dp).fillMaxWidth().height(1.dp).background(c.hairline))
                }
            }
            navigation(Modifier.fillMaxWidth())
        }
    }
}

@Composable
internal fun ToolbarButton(icon: wordperch.ui.kit.WpIcon, label: String, primary: Boolean = false, action: () -> Unit) {
    val i = rememberInteraction()
    val c = wp.colors
    val bright = i.focused || primary && !wp.isTv
    Box(Modifier.size(if (wp.isTv) 72.dp else 46.dp).clip(CircleShape).semantics { contentDescription = label }
        .wpTap(i, action).background(when { bright -> c.primary; i.hovered -> c.selected; else -> c.control }),
        contentAlignment = Alignment.Center) {
        WpIconView(icon, if (wp.isTv) 31f else 21f, if (bright) c.textOnPrimary else c.text1)
    }
}

@Composable
private fun DockButton(icon: wordperch.ui.kit.WpIcon, name: String, action: () -> Unit, on: Boolean = false, size: Int = 48) {
    val i = rememberInteraction()
    val c = wp.colors
    Box(Modifier.size(size.dp).clip(CircleShape).semantics { contentDescription = name }
        .wpTap(i, action).background(if (on || i.focused) c.selected else Color.Transparent), contentAlignment = Alignment.Center) {
        PlayerGlyph(icon, 23f, c.text1)
    }
}

@Composable
internal fun PhoneTabBar(style: Appearance, selected: String, onSelect: (String) -> Unit, modifier: Modifier = Modifier, chats: Boolean = false) {
    val c = wp.colors
    var hover by remember { mutableStateOf<Int?>(null) }
    val phoneTabs = remember(style, chats) { style.destinations(true, chats) }
    val height = if (style.labels) 54 else 46
    val active = hover ?: phoneTabs.indexOfFirst { it.id == selected }
    BoxWithConstraints(modifier.height((height + 10).dp).padding(5.dp)
        .slideSelection(phoneTabs.size, { hover = it }) { onSelect(phoneTabs[it].id) }) {
        val cell = maxWidth / phoneTabs.size
        val x by animateDpAsState(cell * active.coerceAtLeast(0), if (wp.reduceMotion) snap() else spring(Motion.RESPONSIVE, Motion.SELECTION), label = "tab")
        if (active >= 0) Box(Modifier.offset(x = x).width(cell).height(height.dp).clip(CircleShape).background(c.selected))
        Row(Modifier.fillMaxWidth()) {
            for ((index, tab) in phoneTabs.withIndex()) {
                val i = rememberInteraction()
                val on = index == active
                Column(Modifier.weight(1f).height(height.dp).semantics { this.selected = tab.id == selected; if (!style.labels) contentDescription = tab.label }.clip(CircleShape)
                    .wpTap(i, { onSelect(tab.id) }, role = Role.Tab).background(if (i.focused) c.fill2 else Color.Transparent),
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically)) {
                    WpIconView(tab.icon, if (style.labels) 21f else 23f, if (on) c.text1 else c.text2)
                    if (style.labels) WpText(tab.label, if (cell < 76.dp) 11f else 12f, if (on) c.text1 else c.text2,
                        weight = if (on) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
                }
            }
        }
    }
}

/** Selection remembers the current screen. The brighter focus moves independently on a remote. */
@Composable
internal fun TopNav(model: AppModel, selected: String, modifier: Modifier = Modifier, compact: Boolean = false, tight: Boolean = false) {
    val style = model.style.value
    val c = wp.colors
    val tv = wp.isTv
    val h = if (tv) 64.dp else 46.dp
    val canAsk = model.canAsk
    val chats = model.hasChats
    val tabs = remember(style, model.platform.canListen, canAsk, chats) {
        style.destinations(false, chats) + if (style.ask && canAsk) listOf(NavTab("listen", tr(Res.string.app_tab_ask), if (model.platform.canListen) WpIcons.mic else WpIcons.sparkles)) else emptyList()
    }
    val sizes = tabs.map {
        when {
            it.id == "listen" || !style.labels || tight -> if (tv) 86.dp else 48.dp
            tv -> 148.dp
            compact -> 80.dp
            else -> 102.dp
        }
    }
    val active = tabs.indexOfFirst { it.id == selected }
    val x by animateDpAsState(sizes.take(active.coerceAtLeast(0)).fold(0.dp) { a, b -> a + b },
        if (wp.reduceMotion) snap() else spring(Motion.RESPONSIVE, Motion.SELECTION), label = "destination")
    val w by animateDpAsState(sizes.getOrNull(active) ?: h,
        if (wp.reduceMotion) snap() else spring(Motion.RESPONSIVE, Motion.SELECTION), label = "selection width") // i18n-ignore: animation label
    Box(modifier.wpGlass(CircleShape).padding(if (tv) 7.dp else 4.dp)) {
        if (active >= 0) Box(Modifier.offset(x = x).width(w).height(h).background(c.selected, CircleShape))
        Row {
            tabs.forEachIndexed { index, tab ->
                val i = rememberInteraction()
                val lit = i.focused
                val icon = sizes[index] <= (if (tv) 86.dp else 48.dp)
                Box(Modifier.width(sizes[index]).height(h).clip(CircleShape)
                    .semantics {
                        if (tab.id != "listen") this.selected = index == active
                        if (icon) contentDescription = tab.label
                    }
                    .wpTap(i, { if (tab.id == "listen") model.voice() else model.tab(tab.id) },
                        role = if (tab.id == "listen") Role.Button else Role.Tab)
                    .background(if (lit) c.primary else if (i.hovered || i.pressed) c.fill1 else Color.Transparent),
                    contentAlignment = Alignment.Center) {
                    val ink = if (lit) c.textOnPrimary else if (index == active || i.hovered) c.text1 else c.text2
                    if (icon) WpIconView(tab.icon, if (tv) 30f else 21f, ink)
                    else WpText(tab.label, if (tv) 27f else if (compact) 14f else 16f, ink,
                        weight = if (index == active || lit) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
                }
            }
        }
    }
}

/** The reader's initials; opens Settings. */
@Composable
internal fun AccountButton(name: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    val size = if (wp.isTv) 56 else 44
    val lit = wp.isTv && i.focused
    val initials = name.split(' ', '-', '.').filter { it.isNotBlank() }.take(2).joinToString("") { it.take(1).uppercase() }.ifEmpty { "?" }
    val label = stringResource(Res.string.app_settings)
    Box(
        modifier.semantics { contentDescription = label }.wpTap(i, onClick).size(size.dp).clip(CircleShape)
            .background(if (lit) c.primary else c.avatar),
        contentAlignment = Alignment.Center,
    ) {
        if (initials == "?") WpIconView(WpIcons.userRound, if (wp.isTv) 26f else 20f, if (lit) c.textOnPrimary else c.text1)
        else WpText(initials, if (wp.isTv) 22f else if (wp.isPhone) 13f else 14f, if (lit) c.textOnPrimary else c.text1,
            weight = if (wp.isTv) FontWeight.Bold else FontWeight.SemiBold)
    }
}
