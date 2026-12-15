package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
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
        if (event.type != KeyEventType.KeyDown || n.panel != null || tv || page.draft.continuous != null) false
        else when {
            event.key == Key.Slash && editing && !n.search && !event.isShiftPressed &&
                page.draft.typing && page.draft.active.text.text.take(page.draft.active.text.selection.start).toString().substringAfterLast('\n').isBlank() -> { n.panel = INSERT; true }
            !event.isCtrlPressed && !event.isMetaPressed -> false
            page.draft.typing && event.key == Key.A && event.isShiftPressed && page.writing().isNotEmpty() -> {
                page.draft.continuous = ContinuousWriting(page).apply { field.edit { selection = androidx.compose.ui.text.TextRange(0,length) } }
                true
            }
            event.key == Key.Backslash && wide -> { desk.navigator = !list; desk.pinned = false; true }
            event.key == Key.F -> { desk.show(null); desk.navigator = true; n.search = true; true }
            event.key == Key.N -> { c.newNote(loose = n.book == null); true }
            page.draft.typing && event.key == Key.B -> { page.styleText("Bold"); true }
            page.draft.typing && event.key == Key.I -> { page.styleText("Italic"); true }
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
        val writing = page.draft.continuous
        if (writing != null && editing) {
            Box(Modifier.fillMaxSize(),contentAlignment=Alignment.TopCenter) {
                Box(Modifier.widthIn(max=804.dp)) { ContinuousEditor(page,writing) }
            }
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
                    .heightIn(max = (view.h * .46f).dp).pullToDismiss { desk.show(null) }.frost(shape), compact = true)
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
    val lib = n.shelves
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
            if (!topTabs) Button(WpIcons.penLine, "Write", solid = true, size = 40) { c.newNote(loose = n.book == null) }
        }
        if (!n.search && !short && !lib.selecting) {
            Row(Modifier.fillMaxWidth().action("Books & topics",shape) { n.panel=INDEX }
                .padding(vertical=10.dp,horizontal=5.dp),verticalAlignment=Alignment.CenterVertically) {
                val books=n.library.filterNot { it.loose }.map { it.book }.distinct()
                Box(Modifier.width(76.dp)) {
                    books.take(3).reversed().forEachIndexed { i,id ->
                        Box(Modifier.padding(start=(32-16*i).dp).graphicsLayer { rotationZ=(2-i)*4f }) { Jacket(id,35) }
                    }
                }
                Column(Modifier.weight(1f),verticalArrangement=Arrangement.spacedBy(2.dp)) {
                    ThreadTitle("Books & topics",17,FontWeight.Medium)
                    ThreadTitle(books.size.toString()+" journals",14,color=dim)
                }
                WpIconView(WpIcons.chevronRight,16f,dim)
            }
            Row(Modifier.fillMaxWidth().action("Inbox",shape) { n.browse("Inbox") }.height(44.dp)
                .padding(horizontal=8.dp),verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(12.dp)) {
                WpIconView(WpIcons.notebookPen,18f,wp.colors.text2)
                ThreadTitle("Inbox",16,modifier=Modifier.weight(1f))
                ThreadTitle(n.pages.count { it.loose }.toString(),14,color=dim)
            }
            if (wide) Row(Modifier.fillMaxWidth().height(44.dp).action("New page",shape) {
                c.newNote(loose=n.book==null)
            }.padding(horizontal=8.dp),verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(12.dp)) {
                WpIconView(WpIcons.plus,18f,gold)
                ThreadTitle(if(n.book==null) "New in Inbox" else "New journal page",16,color=gold)
            }
            Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
        }
        if (n.search) {
            val focus = remember { androidx.compose.ui.focus.FocusRequester() }
            Field(n.query,"Search notes and passages",searchFocus=focus)
            LaunchedEffect(Unit) { focus.requestFocus() }
        }
        if (n.filtered || n.group != "All notes") Link(WpIcons.chevronLeft, "All notes", false) { n.browse() }
        if (lib.tagged.isNotEmpty()) Link(WpIcons.rotateCcw,"Undo topic") { lib.undoTag() }
        if (lib.selecting) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Button(WpIcons.x,"Cancel selection",flat=true) { lib.clearSelection() }
                if (lib.selection.isNotEmpty()) Link(WpIcons.library,"Organize · " + lib.selection.size) { n.panel = COLLECTIONS }
                else Link(WpIcons.check,"Select all") { lib.selection.addAll(items) }
            }
        }
        val scope = listOf(n.query.text.toString(), n.collection, n.device, n.kind, n.color, n.group)
        SideEffect {
            if (lib.previousFilter != scope) {
                // Schedule for the next measure. A new list already starts at the first item.
                if (lib.previousFilter.isNotEmpty()) lib.position.requestScrollToItem(0)
                lib.previousFilter = scope
            }
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f).action("Browse notebook") { n.panel = INDEX }.height(44.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                ThreadTitle(n.collection, 17, FontWeight.Medium,
                    Modifier.weight(1f, fill = false), gold)
                WpIconView(WpIcons.chevronDown, 17f, gold)
            }
            ThreadTitle(items.size.toString(), 15, color = dim)
            if (n.search || n.filtered) Button(WpIcons.bookmark,"Save search",flat=true,glyph=17) { n.panel = SAVE_SEARCH }
            if (!lib.selecting) Button(WpIcons.circleCheck,"Select notes",flat=true,glyph=17) { lib.selecting = true }
            Button(adjust, "Filter notes", flat = !n.filtered, glyph = 18) { n.panel = FILTER }
        }
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), state=lib.position,contentPadding=PaddingValues(bottom=16.dp)) {
            if (items.isEmpty()) item {
                WpText(if(n.group=="Inbox") "Your inbox is empty" else "No matching notes", 22f, ink, Modifier.padding(top=24.dp),book=true)
                if(n.group=="Inbox") Link(WpIcons.plus,"Write a note") { c.newNote(loose=true) }
                Link(WpIcons.rotateCcw, "Show all notes") { n.reset() }
            }
            items(items, key = { it }) { entry ->
                val selected = if (lib.selecting) entry in lib.selection else wide && entry == n.current
                Row(Modifier.fillMaxWidth().padding(vertical = 3.dp)
                    .action(entry.name, shape) {
                        if (lib.selecting) {
                            if (!lib.selection.remove(entry)) lib.selection.add(entry)
                        } else c.openNote(entry)
                    }
                    .background(if (selected) ink.copy(.095f) else Color.Transparent, shape)
                    .padding(horizontal = if (wide) 10.dp else 4.dp, vertical = if (short) 8.dp else 13.dp),
                    horizontalArrangement = Arrangement.spacedBy(if (wide) 13.dp else 17.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    if (lib.selecting) WpIconView(if (selected) WpIcons.circleCheck else WpIcons.square,21f,if (selected) gold else dim)
                    else if (entry.loose) WpIconView(WpIcons.notebookPen,26f,dim)
                    else Jacket(entry.book, if (wide) 42 else if (view.portraitTablet) 68 else 52)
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
                            entry.location, if (wide) 13 else 14,
                            color = if (selected || entry.author == "Agent") gold else dim)
                    }
                }
            }
        }
        if (!n.search && (n.practice.cards.isNotEmpty() || !c.journey.enabled("Finished"))) {
            Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
            Row(Modifier.fillMaxWidth().height(if (short) 48.dp else 64.dp).action("Review cards") { n.openPractice(c) },
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                WpIconView(WpIcons.history, 20f, gold)
                ThreadTitle("Review cards", 16, modifier = Modifier.weight(1f))
                ThreadTitle(n.practice.dueLabel, 15, color = gold)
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
    n.desk.passage?.takeIf { it != page }?.let { cited ->
        if (cited.source.isNotEmpty()) Quote(cited.sourceLocation,cited.source)
        else Quote("Personal note · "+cited.name,cited.text.text.toString())
        Link(WpIcons.x,"Close passage",false) { n.desk.passage=null }
    }
    if (page.originBook == 0 && page.originChapter == 7 && page.source == PASSAGE) {
        ThreadTitle("The crossing", 20, FontWeight.Medium)
        WpText("Jory held the key up to the light.", 17f, wp.colors.text2, book = true)
        JournalSource(c)
        WpText("The ferry bell sounded twice. She folded the paper along its old crease and pressed it into his hand.",
            17f, wp.colors.text2, book = true, lineHeight = 1.45f)
        Spacer(Modifier.height(8.dp))
    } else JournalSource(c)
    if (page.thread >= 0) {
        for (other in page.links.filter { it.book != page.book && it.source.isNotBlank() }) {
            Quote(other.sourceLocation, other.source) {
                c.openNote(other, linked = true)
            }
        }
    }
    if (!page.loose && page.book == 0 && page.chapter >= 6 && page.source.isNotBlank()) {
        Link(WpIcons.users, "Mara and Jory", false) { n.panel = null; c.study.show(StudyPage.BOND) }
        Link(WpIcons.mapPin, "Check the location", false) { n.panel = null; c.visit(ANCHOR) }
    }
    val passage = n.desk.passage ?: page.practiceSource
    if (passage!=null && passage.source.isNotBlank()) {
        val pins = page.draft.pins
        if (passage !in pins && pins.size < 2) Link(WpIcons.bookmark,"Pin above my writing",false) { pins.add(passage) }
        Link(WpIcons.plus,"Insert at cursor",false) { page.insert(NoteBlock("Passage").apply { citation=passage }) }
    }
    val incoming = n.library.filter { page in it.links }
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
                        ThreadTitle(other.location,14,color=dim)
                        if (title=="Linked here") ThreadTitle(other.text.text.toString(),14,color=wp.colors.text2)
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
