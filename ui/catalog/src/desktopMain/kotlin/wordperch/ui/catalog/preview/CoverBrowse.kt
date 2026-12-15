package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

/** One stable reading position. Browsing a shelf never changes the hero. */
@Composable
internal fun CoverHero(c: Conversation, id: Int, up: FocusRequester, primary: FocusRequester, below: FocusRequester) {
    val j = c.journey
    val tv = wp.isTv
    val compact = view.short
    val size = when {
        tv -> 216
        compact -> 108
        view.wide -> (view.h * .222f).toInt().coerceIn(146, 255)
        view.split -> 266
        else -> (view.w * .46f).toInt().coerceAtMost(192)
    }
    val top = view.top.dp + headerSpace
    val space = when { tv -> 14.dp; compact -> 4.dp; view.wide -> 10.dp; else -> 13.dp }
    fun open(target: Place) {
        if (target == DETAIL) j.motion.open("home/hero", HOME, id)
        j.book = id
        c.visit(target)
    }
    val tiny = compact || view.h <= 640
    Box(Modifier.fillMaxWidth()) {
        Box(Modifier.matchParentSize()) { CoverLight(id, false) }
        Column(Modifier.fillMaxWidth().padding(top = top + space, bottom = space),
            horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.focusProperties { canFocus = false }
                .action("Open " + titles[id], RoundedCornerShape(10.dp)) { open(DETAIL) }) {
                Jacket(id, size, Modifier.coverStop("home/hero"))
            }
            Spacer(Modifier.height(space))
            val type = when { tv -> 64f; tiny -> 29f; view.split -> 45f; else -> 34f }
            WpText(titles[id], type, ink, Modifier.padding(horizontal = 14.dp), book = true,
                lineHeight = 1.09f, maxLines = 1, align = TextAlign.Center, letterSpacing = -.6f)
            if (!compact) {
                val chapter = j.chapterOf(id)
                val info = if (id == 0) "Chapter $chapter  ·  " + chapters[chapter - 1] else authors[id] + "  ·  Chapter $chapter"
                WpText(info, if (tv) 27f else meta, wp.colors.text2, Modifier.padding(top = space * .42f))
            }
            Spacer(Modifier.height(space))
            Row(if (tv) Modifier.focusProperties { this.up = up; down = below } else Modifier,
                horizontalArrangement = Arrangement.spacedBy(if (tv) 26.dp else 12.dp),
                verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.focusRequester(primary)) {
                    ChoicePill("Resume", j.motion.restore == null && !j.returnToSearchButton, true, WpIcons.bookOpen) { open(PAGE) }
                }
                ChoicePill("Details", first = j.motion.restore == "home/hero", icon = WpIcons.info) { open(DETAIL) }
            }
        }
    }
}

/** Text destinations, with only the current choice underlined. */
@Composable
internal fun BrowseTabs(items: List<String>, selected: Int, focusSelection: Boolean = false, select: (Int) -> Unit) {
    val tv = wp.isTv
    Row(Modifier.horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (tv) 34.dp else if (small) 8.dp else 20.dp)) {
        items.forEachIndexed { i, label ->
            val active = selected == i
            Box(Modifier.height(if (tv) 74.dp else 50.dp).semantics { this.selected = active; role = Role.Tab }
                .action(label, initial = focusSelection && active) { select(i) }.padding(horizontal = if (tv) 12.dp else 7.dp), Alignment.Center) {
                WpText(label, if (tv) 29f else if (small) 15f else 17f, if (active) ink else wp.colors.text2,
                    weight = if (active) FontWeight.SemiBold else FontWeight.Medium)
                if (active) Spacer(Modifier.align(Alignment.BottomCenter).width(if (tv) 42.dp else 26.dp)
                    .height(if (tv) 4.dp else 2.dp).background(gold, pill))
            }
        }
    }
}

@Composable
internal fun ShelfLink(text: String, icon: WpIcon, first: Boolean = false, click: () -> Unit) {
    val tv = wp.isTv
    Row(Modifier.heightIn(min = if (tv) 72.dp else 46.dp).action(text, initial = first, click = click)
        .padding(horizontal = if (tv) 15.dp else 7.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 8.dp)) {
        WpIconView(icon, if (tv) 30f else 19f, gold)
        WpText(text, if (tv) 27f else if (small) 15f else 17f, ink, weight = FontWeight.Medium)
    }
}

@Composable
internal fun LibraryPage(c: Conversation, firstVisit: Boolean = false) {
    val j = c.journey
    val tv = wp.isTv
    val shelf = if (firstVisit) 0 else j.pick("library")
    val tab = if (firstVisit) HOME else LIBRARY
    val sort = j.pick("sort")
    val order = listOf("Recent", "Title", "Author")[sort]
    val options = !firstVisit && j.libraryTools
    val columns = when { tv -> 7; view.short -> 6; view.wide -> if (view.w >= 1300) 7 else 6; view.split -> 4; view.w >= 520 -> 4; else -> 3 }
    val spacing = if (tv) 33.dp else if (view.split) 24.dp else 14.dp
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().then(view.safe)
            .then(if (options) Modifier.clearAndSetSemantics {} else Modifier)) {
            Box(Modifier.padding(horizontal = gutter)) { AppHeader(c, tab) }
            Row(Modifier.fillMaxWidth().padding(horizontal = gutter, vertical = if (view.short) 0.dp else gap * .52f),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                WpText(when (shelf) { 1 -> "Audiobooks"; 2 -> "Podcasts"; else -> if (firstVisit) "Your books" else "Library" },
                    if (tv) 58f else if (view.short) 28f else 36f, ink, Modifier.weight(1f), book = true, maxLines = 1)
                if (!firstVisit) Row(Modifier.height(if (tv) 68.dp else 46.dp).action("Sort by " + order) {
                    j.cycle("sort", 3)
                }.padding(6.dp), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpIconView(WpIcons.list, if (tv) 27f else 18f, wp.colors.text2)
                    WpText(order, meta, wp.colors.text2)
                }
                if (!firstVisit) Button(WpIcons.ellipsis, "Library options", flat = true, size = if (tv) 66 else 44,
                    glyph = if (tv) 34 else 24) { j.libraryTools = true }
            }
            val ids = when (shelf) {
                1 -> (0..2).toList()
                2 -> (3..5).toList()
                else -> libraryBooks
            }.sortedBy { when (sort) {
                1 -> if (shelf == 0) titles[it] else names[it]
                2 -> if (shelf == 0) authors[it] else bylines[it]
                else -> ""
            } }
            key(shelf, sort) {
                BoxWithConstraints(Modifier.weight(1f).fillMaxWidth().padding(horizontal = gutter)) {
                    val width = ((maxWidth - spacing * (columns - 1)) / columns).value.toInt().coerceAtLeast(1)
                    Column(Modifier.fillMaxSize().verticalScroll(j.shelfScroll("library/$shelf/$sort")).padding(vertical = spacing * .65f),
                        verticalArrangement = Arrangement.spacedBy(spacing * 1.3f)) {
                        ids.chunked(columns).forEach { row ->
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(spacing)) {
                                row.forEach { id ->
                                    val label = if (shelf == 0) titles[id] else names[id]
                                    val key = "library/$shelf/$sort/$id"
                                    val restore = j.motion.restore?.takeIf { it.startsWith("library/$shelf/$sort/") }
                                    Box(Modifier.width(width.dp).action(label, RoundedCornerShape(9.dp),
                                        initial = (if (restore == null) id == ids.first() else key == restore) &&
                                            !options && !j.returnToSearchButton) {
                                        j.motion.open(key, tab, id, audio = shelf != 0)
                                        if (shelf == 0) { j.book = id; c.visit(DETAIL) }
                                        else { j.volume = id; j.episode = 0; c.visit(if (shelf == 1) AUDIO else PODCAST) }
                                    }) {
                                        Box(Modifier.coverStop(key)) {
                                            if (shelf == 0) Jacket(id, width) else Album(id, width)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if (!topTabs) PhoneTabs(c, tab)
        }
        if (options) LibraryMenu(c)
    }
}

@Composable
private fun LibraryMenu(c: Conversation) {
    val j = c.journey
    val tv = wp.isTv
    val panel = RoundedCornerShape(if (tv) 36.dp else 27.dp)
    Box(Modifier.fillMaxSize().background(Color.Black.copy(.45f))) {
        Spacer(Modifier.fillMaxSize().clickable(interactionSource = null, indication = null) { j.libraryTools = false })
        Column(Modifier.align(if (wp.isPhone && !view.short) Alignment.BottomCenter else Alignment.TopEnd)
            .then(view.safe).padding(horizontal = gutter, vertical = gap).widthIn(max = if (tv) 620.dp else 380.dp)
            .fillMaxWidth().focusProperties { onExit = { cancelFocusChange() } }.focusGroup()
            .pullToDismiss { j.libraryTools = false }.clip(panel).background(sheet).glass(panel)
            .verticalScroll(rememberScrollState()).padding(gap), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                WpText("Library", if (tv) 38f else 25f, ink, Modifier.weight(1f), book = true)
                Button(WpIcons.x, "Done", flat = true, size = if (tv) 68 else 44, initial = true) { j.libraryTools = false }
            }
            BrowseTabs(listOf("Books", "Audiobooks", "Podcasts"), j.pick("library")) {
                j.choose("library", it)
                j.libraryTools = false
            }
            Spacer(Modifier.height(8.dp))
            ShelfLink("Book explorer", WpIcons.bookOpen) { j.libraryTools = false; j.book = 0; c.study.browse() }
            ShelfLink("Series", WpIcons.library) { j.search(seriesOnly = true) }
            ShelfLink("Genres & tags", WpIcons.list) { c.visit(GENRE) }
            ShelfLink("Scan a passage", WpIcons.scanText) { c.visit(SCAN) }
            Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
            ShelfLink("Libraries", WpIcons.server) { c.visit(SOURCES) }
            ShelfLink("Import inbox", WpIcons.download) { c.visit(INBOX) }
        }
    }
}
