package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.gestures.*
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.foundation.shape.RoundedCornerShape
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
    val desk = n.desk
    val margin = desk.margin.takeUnless { n.focus || !editing }
    val dock = margin != null && view.w >= 980
    var lastDock by remember { mutableStateOf(Margin.SOURCE) }
    if (dock) SideEffect { lastDock = checkNotNull(margin) }
    val stacked = view.portraitTablet && margin != null
    val still = wp.reduceMotion
    val duration = if (still) 0 else 240
    val page = n.current
    val outer = if (view.portraitTablet) 18 else if (wide) 28 else 0
    val available = view.w - 2 * outer
    val sideWidth = desk.marginWidth.coerceIn(310f, (available - 562).coerceIn(310, 490).toFloat())
    val space = available - if (dock) sideWidth.toInt() + 16 else 0
    val navWidth = desk.navWidth.coerceIn(252f, (space - 570).coerceIn(252, 360).toFloat())
    val wantNav = !n.focus && (desk.navigator ?: root) && (margin == null || desk.pinned || desk.navigator == true)
    val list = !editing || wide && wantNav && !stacked && (!dock || space >= 822)
    val drawer = editing && wide && wantNav && !list && desk.navigator == true && !desk.pinned
    val overlay = margin != null && !dock && !stacked
    Box(Modifier.fillMaxSize().imePadding().background(canvas).onPreviewKeyEvent { event ->
        if (event.type != KeyEventType.KeyDown || n.panel != null || tv) false
        else when {
            event.key == Key.Slash && editing && !n.search && !event.isShiftPressed &&
                page.text.text.take(page.text.selection.start).toString().substringAfterLast('\n').isBlank() -> { n.panel = INSERT; true }
            !event.isCtrlPressed && !event.isMetaPressed -> false
            event.key == Key.Backslash && wide -> { desk.navigator = !list; desk.pinned = false; true }
            event.key == Key.F -> { desk.show(null); desk.navigator = true; n.search = true; true }
            event.key == Key.N -> { c.newNote(); true }
            event.key == Key.S && editing -> { c.returnToJournal(); true }
            event.key == Key.K -> { n.panel = if (editing) LINK else INDEX; true }
            else -> false
        }
    }) {
        Crossfade(if (wp.isTv) 0 else page.book, animationSpec = tween(if (still) 0 else 500),
            modifier = Modifier.matchParentSize().graphicsLayer { alpha = if (tv) .87f else if (editing) .36f else .46f }) {
            CoverLight(it, false)
        }
        if (wp.isTv) {
            NotebookTV(c)
            return@Box
        }
        Column(Modifier.fillMaxSize().then(view.safe)
            .padding(horizontal = if (wide) outer.dp else if (view.short) 8.dp else gutter)
            .then(if (n.panel != null || drawer || overlay) Modifier.clearAndSetSemantics {} else Modifier),
            horizontalAlignment = Alignment.CenterHorizontally) {
            if (!n.focus && topTabs && (root || wide)) AppHeader(c, BOOKS)
            Row(Modifier.fillMaxWidth().weight(1f).padding(bottom = if (wide) 18.dp else 0.dp),
                horizontalArrangement = Arrangement.Center) {
                AnimatedVisibility(list, enter = expandHorizontally(tween(duration), Alignment.Start) + fadeIn(tween(duration)),
                    exit = shrinkHorizontally(tween(duration), Alignment.Start) + fadeOut(tween(duration))) {
                    Row {
                        val column = if (wide) Modifier.width(navWidth.dp).frost(shape).padding(horizontal = 10.dp)
                            else Modifier.widthIn(max = 770.dp).fillMaxWidth()
                        NotebookIndex(c, column.fillMaxHeight())
                        if (wide) ResizeEdge("Notebook width", navWidth) {
                            desk.navWidth = it.coerceIn(252f, (space - 570).coerceIn(252, 360).toFloat())
                        }
                    }
                }
                if (editing) {
                    Box(Modifier.weight(1f).fillMaxHeight(), Alignment.TopCenter) {
                        key(page) {
                            Document(c, Modifier.widthIn(max = 804.dp).fillMaxSize()
                                .padding(horizontal = if (view.portraitTablet) 12.dp else if (wide) 24.dp else 0.dp), list)
                        }
                    }
                }
                AnimatedVisibility(dock, enter = expandHorizontally(tween(duration), Alignment.End) + fadeIn(tween(duration)),
                    exit = shrinkHorizontally(tween(duration), Alignment.End) + fadeOut(tween(duration))) {
                    Row {
                        ResizeEdge("Margin width", sideWidth, reverse = true) {
                            desk.marginWidth = it.coerceIn(310f, (available - 562).coerceIn(310, 490).toFloat())
                        }
                        DeskPanel(c, margin ?: lastDock, Modifier.width(sideWidth.dp).fillMaxHeight().frost(shape))
                    }
                }
            }
            if (stacked) {
                DeskPanel(c, checkNotNull(margin), Modifier.padding(bottom = 12.dp).fillMaxWidth()
                    .heightIn(max = (view.h * .49f).dp).pullToDismiss { desk.show(null) }.frost(shape), compact = true)
            }
            if (!topTabs && root && !n.focus) PhoneTabs(c, BOOKS)
        }
        if (drawer || overlay) {
            val close = { if (drawer) { desk.navigator = false; desk.pinned = false } else desk.show(null) }
            Box(Modifier.fillMaxSize(), if (drawer) Alignment.CenterStart else if (view.short) Alignment.CenterEnd else Alignment.BottomCenter) {
                Spacer(Modifier.matchParentSize().background(Color.Black.copy(.34f)).clickable(interactionSource = null, indication = null) { close() })
                if (drawer) NotebookIndex(c, Modifier.width(325.dp).fillMaxHeight().background(sheet).then(view.safe).padding(horizontal = 17.dp))
                else {
                    val round = if (view.short) shape else RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)
                    val h = if (view.short) view.h else (view.h * .79f).toInt()
                    DeskPanel(c, checkNotNull(margin), Modifier.widthIn(max = if (view.short) 442.dp else 700.dp)
                        .fillMaxWidth().heightIn(max = h.dp).pullToDismiss { desk.show(null) }
                        .clip(round).background(sheet).padding(bottom = view.bottom.dp, end = view.side.dp), compact = true)
                }
            }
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
    val desk = n.desk
    Column(modifier) {
        Row(Modifier.fillMaxWidth().height(if (short) 54.dp else 72.dp), verticalAlignment = Alignment.CenterVertically) {
            WpText("Notebook", if (wide) 22f else if (short) 30f else 36f, ink, Modifier.weight(1f), book = true)
            if (wide) Button(if (desk.pinned) WpIcons.check else WpIcons.bookmark, if (desk.pinned) "Unpin sidebar" else "Pin sidebar",
                flat = !desk.pinned, size = 32, glyph = 17) { desk.pinned = !desk.pinned; desk.navigator = desk.pinned }
            Button(WpIcons.search, "Search notebook", flat = true) {
                n.search = !n.search
                if (!n.search) n.query.setTextAndPlaceCursorAtEnd("")
            }
            Button(WpIcons.ellipsis, "Notebook tools", flat = true) { n.panel = TOOLS }
            if (!topTabs) Button(WpIcons.penLine, "Write", solid = true, size = 40) { c.newNote() }
        }
        if (!n.search && !short) {
            Row(Modifier.fillMaxWidth().action("Choose a book", shape) { n.panel = INDEX }.padding(vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Jacket(n.current.book, 40)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    ThreadTitle("Reading journal", 13, color = gold)
                    ThreadTitle(titles[n.current.book], 17, FontWeight.Medium)
                }
                WpIconView(WpIcons.chevronDown, 16f, ink)
            }
            if (desk.collection.isNotEmpty() && n.group != "Collection") Link(WpIcons.library,
                desk.collectionName.text.toString().ifBlank { "Collection" }, false) { n.openCollection() }
        }
        if (n.search) Field(n.query, "Search notes and passages")
        if (n.book != null && !n.search) Link(WpIcons.chevronLeft, "All notes", false) { n.reset() }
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
                        val match = n.query.text.toString().trim()
                        ThreadTitle(if (match.isNotEmpty()) entry.searchable().drop(2).firstOrNull { it.contains(match, true) } ?: entry.name
                            else if (selected) entry.source.ifBlank { "Editing now" }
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
            Row(Modifier.fillMaxWidth().height(if (short) 48.dp else 64.dp).action("Review cards") { desk.card = null; c.visit(DUE) },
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
    if (page.book == 0 && page.chapter == 7 && page.source == PASSAGE) {
        ThreadTitle("The crossing", 20, FontWeight.Medium)
        WpText("Jory held the key up to the light.", 17f, wp.colors.text2, book = true)
        JournalSource(c)
        WpText("The ferry bell sounded twice. She folded the paper along its old crease and pressed it into his hand.",
            17f, wp.colors.text2, book = true, lineHeight = 1.45f)
        Spacer(Modifier.height(8.dp))
    } else JournalSource(c)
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


@Composable
private fun ResizeEdge(label: String, value: Float, reverse: Boolean = false, set: (Float) -> Unit) {
    val density = LocalDensity.current.density
    val current by rememberUpdatedState(value)
    Box(Modifier.width(16.dp).fillMaxHeight().semantics {
        contentDescription = label
        customActions = listOf(CustomAccessibilityAction("Wider") { set(value + 32); true },
            CustomAccessibilityAction("Narrower") { set(value - 32); true })
    }.draggable(rememberDraggableState { set(current + it / density) }, Orientation.Horizontal, reverseDirection = reverse),
        Alignment.Center) {
        Spacer(Modifier.width(3.dp).height(36.dp).background(ink.copy(.2f), pill))
    }
}
