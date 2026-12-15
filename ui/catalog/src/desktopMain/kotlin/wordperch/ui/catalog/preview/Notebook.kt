package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.key.*
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.JournalPanel.*
import wordperch.ui.catalog.preview.Place.*

/** Same page object across split view, focus mode, rotation and a trip back to its source. */
@Composable
internal fun Notebook(c: Conversation, place: Place) {
    val n = c.journey.journal
    val wide = view.split
    val tv = wp.isTv
    val root = place == BOOKS
    val editing = wide || !root
    val side = n.sources && wide && !n.focus
    val list = !n.focus && (!editing || wide && (!side || view.w >= 1260))
    val still = wp.reduceMotion
    val duration = if (still) 0 else 250
    val page = n.current
    LaunchedEffect(wide) {
        if (!tv && !wide && n.sources) {
            n.sources = false
            if (!root && !n.focus) n.panel = JournalPanel.SOURCES
        } else if (!tv && wide && n.panel == JournalPanel.SOURCES) {
            n.panel = null
            n.sources = true
        }
    }
    Box(Modifier.fillMaxSize().imePadding().background(canvas).onPreviewKeyEvent { event ->
        if (event.type != KeyEventType.KeyDown || n.panel != null || tv) false
        else when {
            event.key == Key.Slash && editing && !n.search && !event.isShiftPressed &&
                page.text.text.take(page.text.selection.start).toString().substringAfterLast('\n').isBlank() -> { n.panel = INSERT; true }
            !event.isCtrlPressed && !event.isMetaPressed -> false
            event.key == Key.N -> { c.newNote(); true }
            event.key == Key.S && editing -> { c.returnToJournal(); true }
            event.key == Key.K -> { n.panel = if (editing) LINK else INDEX; true }
            else -> false
        }
    }) {
        Crossfade(if (wp.isTv) 0 else page.book, animationSpec = tween(if (still) 0 else 500),
            modifier = Modifier.matchParentSize().graphicsLayer { alpha = if (tv) .87f else if (editing) .23f else .46f }) {
            CoverLight(it, false)
        }
        if (wp.isTv) {
            NotebookTV(c)
            return@Box
        }
        Column(Modifier.fillMaxSize().then(view.safe)
            .padding(horizontal = if (view.portraitTablet) 18.dp else if (wide) 32.dp else if (view.short) 8.dp else gutter)
            .then(if (n.panel != null) Modifier.clearAndSetSemantics {} else Modifier),
            horizontalAlignment = Alignment.CenterHorizontally) {
            if (!n.focus && topTabs && (root || wide)) AppHeader(c, BOOKS)
            Row(Modifier.fillMaxWidth().weight(1f).padding(bottom = if (wide) 18.dp else 0.dp),
                horizontalArrangement = Arrangement.Center) {
                if (list) {
                    val column = if (wide) Modifier.width(if (view.portraitTablet) 266.dp else if (view.w < 1130) 293.dp else 322.dp)
                        .clip(shape).background(ink.copy(.045f)).border(1.dp, hairline, shape).padding(horizontal = 15.dp)
                        else Modifier.widthIn(max = 770.dp).fillMaxWidth()
                    NotebookIndex(c, column.fillMaxHeight())
                }
                if (editing) {
                    Box(Modifier.weight(1f).fillMaxHeight(), Alignment.TopCenter) {
                        key(page) {
                            Document(c, Modifier.widthIn(max = 832.dp).fillMaxSize()
                                .padding(horizontal = if (view.portraitTablet) 18.dp else if (wide) 30.dp else 0.dp), side)
                        }
                    }
                }
                AnimatedVisibility(side, enter = expandHorizontally(tween(duration), Alignment.Start) + fadeIn(tween(duration)),
                    exit = shrinkHorizontally(tween(duration), Alignment.Start) + fadeOut(tween(duration))) {
                    Column(Modifier.width(if (view.w >= 1360) 350.dp else 310.dp).fillMaxHeight()
                        .clip(shape).background(ink.copy(.042f)).border(1.dp, hairline, shape).padding(20.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            ThreadTitle("Sources & links", 20, FontWeight.Medium, Modifier.weight(1f))
                            Button(WpIcons.x, "Close sources", flat = true) { n.sources = false }
                        }
                        Column(Modifier.verticalScroll(rememberScrollState())) { JournalSources(c) }
                    }
                }
            }
            if (!topTabs && root && !n.focus) PhoneTabs(c, BOOKS)
        }
        n.panel?.let { JournalSheet(c, it) }
    }
}

@Composable
private fun NotebookIndex(c: Conversation, modifier: Modifier) {
    val n = c.journey.journal
    val wide = view.split
    val short = view.h <= 620
    val items = n.results()
    Column(modifier) {
        Row(Modifier.fillMaxWidth().height(if (short) 54.dp else 72.dp), verticalAlignment = Alignment.CenterVertically) {
            WpText("Notebook", if (wide) 29f else if (short) 30f else 36f, ink, Modifier.weight(1f), book = true)
            Button(WpIcons.search, "Search notebook", flat = true) {
                n.search = !n.search
                if (!n.search) n.query.setTextAndPlaceCursorAtEnd("")
            }
            Button(WpIcons.ellipsis, "Notebook tools", flat = true) { n.panel = TOOLS }
            if (!topTabs) Button(WpIcons.penLine, "Write", solid = true, size = 40) { c.newNote() }
        }
        if (n.voicePage != null) Link(WpIcons.rotateCcw, "Undo voice note") { n.undoVoice() }
        if (n.search) Field(n.query, "Search notes and passages")
        LaunchedEffect(n.query.text.toString(), n.collection, n.device, n.kind, n.color) {
            if (n.search || n.filtered || n.group != "All notes") n.listScroll.scrollTo(0)
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f).action("Browse notebook") { n.panel = INDEX }.height(44.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                ThreadTitle(n.collection, 17, FontWeight.Medium,
                    Modifier.weight(1f, fill = false), gold)
                WpIconView(WpIcons.chevronDown, 17f, gold)
            }
            ThreadTitle(items.size.toString(), 15, color = dim)
            Button(adjust, "Filter notes", flat = !n.filtered, glyph = 18) { n.panel = FILTER }
        }
        Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(n.listScroll).padding(bottom = 18.dp)) {
            if (items.isEmpty()) {
                WpText("No matching notes", 24f, ink, Modifier.padding(top = 32.dp), book = true)
                Link(WpIcons.rotateCcw, "Show all notes") { n.reset() }
            }
            for (entry in items) key(entry) {
                val selected = wide && entry == n.current
                Row(Modifier.fillMaxWidth().padding(vertical = 3.dp)
                    .action(entry.name, shape) { c.openNote(entry) }
                    .background(if (selected) ink.copy(.095f) else Color.Transparent, shape)
                    .padding(horizontal = if (wide) 10.dp else 4.dp, vertical = if (short) 8.dp else 13.dp),
                    horizontalArrangement = Arrangement.spacedBy(if (wide) 13.dp else 17.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    Jacket(entry.book, if (wide) 42 else if (view.portraitTablet) 68 else 52)
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            if (entry.pinned) {
                                WpIconView(WpIcons.star, 14f, gold)
                                Spacer(Modifier.width(5.dp))
                            }
                            ThreadTitle(entry.name, if (wide) 17 else 19, FontWeight.Medium)
                        }
                        ThreadTitle(if (selected) entry.source.ifBlank { "Editing now" }
                            else entry.text.text.toString().ifBlank { entry.source.ifBlank { "New note" } },
                            if (wide) 14 else 16, color = wp.colors.text2)
                        ThreadTitle(if (entry.thread >= 0) "From Ask  ·  " + entry.author else
                            titles[entry.book] + "  ·  Ch. " + entry.chapter, if (wide) 13 else 14,
                            color = if (selected || entry.author == "Agent") gold else dim)
                    }
                }
            }
        }
        if (!n.search && !c.journey.enabled("Finished")) {
            Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
            Row(Modifier.fillMaxWidth().height(if (short) 48.dp else 64.dp).action("Review cards") { c.visit(DUE) },
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                WpIconView(WpIcons.history, 20f, gold)
                ThreadTitle("Review cards", 16, modifier = Modifier.weight(1f))
                ThreadTitle("2 due", 15, color = gold)
                WpIconView(WpIcons.chevronRight, 16f, dim)
            }
        }
    }
}

@Composable
internal fun JournalSources(c: Conversation) {
    val n = c.journey.journal
    val page = n.current
    Spacer(Modifier.height(14.dp))
    JournalSource(c)
    if (page.thread >= 0) {
        for (other in page.links.filter { it.book != page.book && it.source.isNotBlank() }) {
            Quote("Chapter " + other.chapter + "   ·   " + titles[other.book], other.source) {
                c.openNote(other, linked = true)
            }
        }
    }
    if (page.book == 0 && page.chapter >= 6) {
        Link(WpIcons.users, "Mara and Jory", false) { n.panel = null; c.study.show(StudyPage.BOND) }
        Link(WpIcons.mapPin, "Check the location", false) { n.panel = null; c.visit(ANCHOR) }
    }
    val incoming = n.pages.filter { page in it.links }
    for ((title, pages) in listOf("Linked notes" to page.links, "Linked here" to incoming)) {
        if (pages.isNotEmpty()) {
            Section(title)
            for (other in pages) {
                Row(Modifier.fillMaxWidth().action("Open " + other.name, shape) { c.openNote(other, linked = true) }
                    .padding(vertical = 10.dp), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(13.dp)) {
                    Jacket(other.book, 34)
                    Column(Modifier.weight(1f)) {
                        ThreadTitle(other.name, 16, FontWeight.Medium)
                        ThreadTitle(titles[other.book], 14, color = dim)
                    }
                }
            }
        }
    }
    Link(WpIcons.plus, "Link a note") { n.panel = LINK }
}
